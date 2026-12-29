//! Plays a level by itself, without a window, to see how hard it is: it goes
//! where the marker leads, shoots with the real guns about as well as somebody
//! who has played before, goes back round the corner when it is hurt, and
//! picks up what it needs. `bumm bot levels/1-depot.ron`, or in the editor.
//!
//! It never uses cover cleverly, nor grenades: whoever does has it easier.

use std::collections::{HashMap, HashSet};

use avian3d::prelude::*;
use bevy::{ecs::system::SystemState, prelude::*};

use crate::{
    check::ways,
    controls::Intent,
    foes::Foe,
    guns::{Arsenal, CARBINE, PISTOL, RIFLE, SHOTGUN},
    harm::Layer,
    items::Item,
    mission::{Mission, Place, Target},
    plan::{Level, Square, Thing},
    player::Player,
    tools::Dice,
    tuning::Tuning,
    walker::Walker,
};

#[derive(Default, Debug, Clone)]
pub struct Outcome {
    pub done: bool,
    /// Game seconds.
    pub time: f32,
    pub fallen: usize,
    pub posted: usize,
    /// Where it died.
    pub deaths: Vec<Square>,
    /// Where it was hit, and how much of its health that cost.
    pub hurts: Vec<(Square, f32)>,
    /// What it was at when it gave up.
    pub stuck: Option<(String, Square)>,
    pub rounds: u32,
}

impl Outcome {
    pub fn words(&self) -> String {
        let lost: f32 = self.hurts.iter().map(|h| h.1).sum();
        let end = match &self.stuck {
            Some((what, at)) => format!("gave up at {}, {} with \"{what}\"", at.0, at.1),
            None => "got through".into(),
        };
        format!("{end} in {}, died {} times, lost {lost:.0} health to {} of {} guards", crate::settings::clock(self.time), self.deaths.len(), self.fallen, self.posted)
    }
}

/// s from seeing somebody to the first shot, and how badly it aims, rad.
const REACTION: f32 = 0.5;
const ERROR: f32 = 0.036;
/// s without getting anywhere until it gives up.
const PATIENCE: f32 = 40.0;
/// Below this it goes back, and until it has this again. By itself health
/// does not come back further.
const HURT: f32 = 26.0;
const WELL: f32 = 34.0;

/// Goes on until the level is finished, for so many seconds of it at most, or
/// as long as it is told to.
pub fn play(place: Place, seed: u32, most: f32, mut goes_on: impl FnMut() -> bool) -> Outcome {
    let mut out = Outcome::default();
    let Some(level) = place.level() else { return out };
    let mut app = crate::game(place);
    let mut bot = Bot { dice: Dice::new(seed), ..Bot::new(level) };
    let mut since = ((0, 0, 0, 0), 0);
    for i in 0..(most * 60.0) as usize {
        if i % 60 == 0 && !goes_on() {
            break;
        }
        let news = (bot.furthest, out.fallen, app.world().resource::<Mission>().flags.len(), out.deaths.len());
        if news != since.0 {
            since = (news, i);
        } else if (i - since.1) as f32 > PATIENCE * 60.0 {
            break;
        }
        bot.act(app.world_mut(), &mut out);
        app.update();
        let mission = app.world().resource::<Mission>();
        (out.time, out.fallen, out.posted) = (mission.time, mission.fallen, mission.posted);
        if mission.over {
            out.done = true;
            break;
        }
    }
    if !out.done {
        let step = app.world().resource::<Mission>().step().map_or("", |s| s.0);
        out.stuck = Some((step.into(), bot.here));
    }
    out
}

struct Bot {
    level: &'static Level,
    dice: Dice,
    here: Square,
    health: f32,
    dead: bool,
    /// Whom it sees, and for how long.
    sees: HashMap<Entity, f32>,
    /// How it aims off now, and until when.
    off: (Vec2, f32),
    /// Going back to mend.
    back: bool,
    /// Where it has been, for the way back.
    trail: Vec<Square>,
    /// Where it goes, worked out now and then.
    path: Vec<Square>,
    /// Something lying there, to be stepped on.
    item: Option<Vec3>,
    /// The one it goes for, how near it has come, how often it has not come
    /// nearer; and those it has given up.
    wants: (Vec3, usize, u32),
    vain: Vec<Vec3>,
    due: u32,
    shots: u32,
    /// How many squares it has seen the inside of.
    been: HashSet<Square>,
    furthest: usize,
    /// Where it was a while ago and for how long it has not got away from
    /// there; from two seconds on it tries something else.
    still: (Vec3, f32),
    eyes: Option<SystemState<SpatialQuery<'static, 'static>>>,
}

impl Bot {
    fn new(level: &'static Level) -> Self {
        Self { level, dice: Dice::new(1), here: (0, 0), health: 100.0, dead: false, sees: HashMap::new(), off: (Vec2::ZERO, 0.0), back: false, trail: Vec::new(), path: Vec::new(), item: None, wants: (Vec3::ZERO, 0, 0), vain: Vec::new(), due: 0, shots: 0, been: HashSet::new(), furthest: 0, still: (Vec3::ZERO, 0.0), eyes: None }
    }

    fn act(&mut self, world: &mut World, out: &mut Outcome) {
        const DT: f32 = 1.0 / 60.0;
        let plan = &self.level.plan;
        let Ok((me, player, walker, at, arsenal)) = world.query::<(Entity, &Player, &Walker, &Transform, &Arsenal)>().single(world) else { return };
        let (health, armour, dead, eye, feet) = (player.health, player.armour, player.dead.is_some(), player.eye(walker, at.translation), walker.feet(at.translation));
        let (held, loaded, has, spare) = (arsenal.held, arsenal.loaded, arsenal.has, arsenal.reserve);
        self.here = plan.square(feet);
        if health < self.health - 0.01 {
            out.hurts.push((self.here, self.health - health));
        }
        self.health = health;
        if dead {
            if !self.dead {
                out.deaths.push(self.here);
                self.trail.clear();
                self.back = false;
            }
            self.dead = true;
            self.path.clear();
            self.due = 0;
            return;
        }
        self.dead = false;
        if self.trail.last() != Some(&self.here) {
            self.trail.push(self.here);
            self.been.insert(self.here);
            self.furthest = self.been.len();
        }

        // Whom it sees, and has seen for long enough.
        let foes: Vec<(Entity, Vec3)> = world.query::<(Entity, &Foe, &Walker, &Transform)>().iter(world).map(|(e, _, w, t)| (e, t.translation + Vec3::Y * (w.height * 0.5 - 0.42))).collect();
        let mut seen: Vec<(Entity, Vec3, f32)> = Vec::new();
        if foes.iter().any(|f| f.1.distance(eye) < 30.0) {
            let state = self.eyes.get_or_insert_with(|| SystemState::new(world));
            if let Ok(space) = state.get(world) {
                for (e, at) in &foes {
                    let to = *at - eye;
                    let clear = to.length() < 30.0 && Dir3::new(to).is_ok_and(|dir| space.cast_ray(eye, dir, to.length(), true, &Layer::opaque()).is_none());
                    if clear {
                        seen.push((*e, *at, to.length()));
                    }
                }
            }
        }
        self.sees.retain(|e, _| seen.iter().any(|s| s.0 == *e));
        for s in &seen {
            *self.sees.entry(s.0).or_default() += DT;
        }
        seen.sort_by(|a, b| a.2.total_cmp(&b.2));
        let foe = seen.iter().find(|s| self.sees[&s.0] > REACTION + 0.02 * s.2).copied();

        // Drums that have to go are shot from a distance.
        let marker = world.resource::<Mission>().marker;
        let mut drums: Vec<Vec3> = world.query_filtered::<&Transform, With<Target>>().iter(world).map(|t| t.translation).collect();
        drums.retain(|d| marker.is_some_and(|m| m.distance(*d) < 1.0) && d.distance(eye) < 13.0 && crate::check::sees(plan, self.here, plan.square(*d)));
        let shoot = foe.map(|f| f.1).or(drums.first().copied().filter(|d| d.distance(eye) > 6.0 || self.path.is_empty()));

        self.back = if self.back { health < WELL } else { health < HURT && !seen.is_empty() };

        // Where to: back out of sight, to something it needs, or on.
        self.due = self.due.saturating_sub(1);
        if self.due == 0 {
            self.due = 12;
            let flags: HashSet<&str> = world.resource::<Mission>().flags.iter().copied().collect();
            let ways = ways(plan, &flags, self.here);
            let to = |s: Square| {
                let mut at = [(0, 0), (0, 1), (1, 0), (0, -1), (-1, 0)].iter().map(|d| (s.0 + d.0, s.1 + d.1)).find(|s| ways.contains_key(s))?;
                let mut path = Vec::new();
                while ways[&at] != at {
                    path.push(at);
                    at = ways[&at];
                }
                path.reverse();
                Some(path)
            };
            let threats: Vec<Square> = seen.iter().map(|s| plan.square(s.1)).collect();
            self.path = if self.back {
                self.item = None;
                let hidden = |s: &Square| threats.iter().all(|t| !crate::check::sees(plan, *t, *s));
                if threats.is_empty() { Vec::new() } else { self.trail.iter().rev().take(40).find(|s| hidden(s)).and_then(|s| to(*s)).unwrap_or_default() }
            } else {
                let low = |g: usize| has[g] && spare[g].is_some_and(|r| r < if g == CARBINE { 60 } else { 10 });
                let wanted = |i: &Item| match i {
                    Item::Health(_) => health < 72.0,
                    Item::Rounds(g, _) => low(*g),
                    Item::Gun(g) => *g < 4 && !has[*g],
                    Item::Armour(_) => armour < 60.0,
                    _ => false,
                };
                let things: Vec<Vec3> = world.query::<(&Item, &GlobalTransform)>().iter(world).filter(|(i, _)| wanted(i)).map(|(_, t)| t.translation()).filter(|t| ways.contains_key(&plan.square(*t)) && !self.vain.contains(t)).collect();
                let near = things.into_iter().filter_map(|t| Some((to(plan.square(t))?, t))).filter(|p| p.0.len() < if Some(p.1) == self.item { 24 } else { 12 }).min_by_key(|p| p.0.len()).filter(|_| seen.is_empty());
                self.item = near.as_ref().map(|n| n.1);
                if let Some((path, item)) = &near {
                    // Nearer than ever, or once more in vain.
                    let (last, best, tries) = self.wants;
                    self.wants = if last != *item { (*item, path.len(), 0) } else if path.len() < best { (last, path.len(), tries) } else { (last, best, tries + 1) };
                    if self.wants.2 > 25 {
                        self.vain.push(*item);
                    }
                }
                near.map(|n| n.0).or_else(|| to(plan.square(marker?))).unwrap_or_default()
            };
        }
        while self.path.first() == Some(&self.here) && self.path.len() > 1 && (plan.spot(self.here.0, self.here.1) - feet).with_y(0.0).length() < 0.6 {
            self.path.remove(0);
        }

        // Another gun if this one has nothing, the best for how far it is.
        let use_of = |g: usize| has[g] && (loaded[g] > 0 || spare[g].is_none_or(|r| r > 0));
        let far = shoot.map_or(15.0, |s| s.distance(eye));
        let order = if far < 9.0 { [SHOTGUN, CARBINE, RIFLE, PISTOL] } else { [CARBINE, RIFLE, SHOTGUN, PISTOL] };
        let best = order.into_iter().find(|g| use_of(*g)).unwrap_or(PISTOL);

        self.off.1 -= DT;
        if self.off.1 <= 0.0 {
            self.off = (self.dice.disc() * ERROR, 0.25);
        }
        self.shots += 1;
        let automatic = world.resource::<Tuning>().guns.get(held).is_some_and(|g| g.automatic);
        let Ok((mut player, mut intent)) = world.query::<(&mut Player, &mut Intent)>().get_mut(world, me) else { return };
        let mut look = None;
        let mut go = self.path.first().map(|s| plan.spot(s.0, s.1)).or(self.item).map_or(Vec3::ZERO, |to| (to - feet).with_y(0.0));
        if let Some(m) = marker.filter(|_| go == Vec3::ZERO && !self.back && drums.is_empty()) {
            // The last step, up to a switch.
            let to = (m - feet).with_y(0.0);
            go = if (1.9..4.0).contains(&to.length()) { to } else { go };
        }
        intent.trigger = false;
        intent.aim = false;
        if let Some(target) = shoot {
            look = Some(target - eye);
            intent.aim = far > 7.0;
            // Bursts, or one by one.
            let pull = if automatic { self.shots % 34 < 17 } else { self.shots % 21 == 0 };
            let ready = loaded.get(held).is_some_and(|l| *l > 0);
            intent.trigger = pull && ready;
            intent.pulled = pull && ready && !automatic || self.shots % 34 == 0;
            out.rounds += (intent.trigger && !automatic) as u32;
            // Stands to shoot, but not in the open for long.
            if !self.back {
                go *= if foe.is_some() { 0.0 } else { 1.0 };
            }
        } else if go != Vec3::ZERO {
            look = Some(go.normalize() * 4.0);
        }
        if foe.is_none()
            && let Some(m) = marker.filter(|m| m.distance(eye) < 3.0)
        {
            // What is to be pressed has to be looked at.
            look = Some(m - eye);
        }
        if let Some(to) = look {
            let (yaw, pitch) = ((-to.x).atan2(-to.z) + self.off.0.x, to.y.atan2(to.with_y(0.0).length()) + self.off.0.y);
            // As fast as a hand turns it; and against most of the recoil.
            let kick = player.kick * 0.8;
            let turn = (yaw - kick.x - player.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            player.yaw += turn.clamp(-6.5 * DT, 6.5 * DT);
            player.pitch += (pitch - kick.y - player.pitch).clamp(-5.0 * DT, 5.0 * DT);
        }
        if go.length() < 0.12 || feet.distance(self.still.0) > 0.5 || self.still.1 > 2.8 {
            self.still = (feet, 0.0);
        }
        self.still.1 += DT;
        let caught = self.still.1 > 2.0;
        if caught {
            // Hangs on some corner: back and to one side.
            go = Quat::from_rotation_y(if self.shots / 200 % 2 == 0 { 2.0 } else { -2.0 }) * go;
        }
        let local = Quat::from_rotation_y(-player.yaw) * go;
        intent.go = if go.length() > 0.12 { Vec2::new(local.x, -local.z).normalize() } else { Vec2::ZERO };
        intent.run = self.back;
        intent.grab = foe.is_none() && marker.is_some_and(|m| m.distance(eye) < 3.2);
        intent.reload = loaded.get(held).is_some_and(|l| *l == 0) || (seen.is_empty() && loaded.get(held).is_some_and(|l| *l < 9) && best == held && best != RIFLE);
        if std::env::var_os("BUMM_BOT").is_some() && self.shots.is_multiple_of(120) {
            println!("{:?} health {health:.0} {feet:.1} marker {marker:.1?} item {:.1?} path {:?} shoot {shoot:.1?} held {held} {:?} back {} pitch {:.2}", self.here, self.item, self.path.iter().take(3).collect::<Vec<_>>(), loaded, self.back, player.pitch);
        }
        intent.choose = (best != held).then_some(best);
        // A step up is no obstacle, chest high is: it goes round.
        intent.jump = caught || matches!(plan.at(self.here.0, self.here.1), Thing::Raised) && go.length() > 1.8 && self.path.is_empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first levels, as somebody would play them: they can be won, and
    /// not without a scratch for ever. The long ones take too long here:
    /// `bumm bot levels/*.ron` plays them all.
    fn wins(number: usize, most_deaths: usize) {
        let out = play(Place(number), 1, 600.0, || true);
        println!("level {number}: the bot {}", out.words());
        assert!(out.done && out.deaths.len() <= most_deaths, "level {number}: {}, died at {:?}", out.words(), out.deaths);
    }

    #[test]
    fn a_bot_gets_through_the_depot() {
        wins(1, 2);
    }

    #[test]
    fn a_bot_gets_through_the_fuel_store() {
        wins(2, 5);
    }

    #[test]
    fn a_bot_gets_through_the_relay_station() {
        wins(3, 5);
    }

    #[test]
    fn a_bot_stops_when_it_is_told_to() {
        let out = play(Place(1), 1, 600.0, || false);
        assert!(!out.done && out.time < 1.0);
    }
}
