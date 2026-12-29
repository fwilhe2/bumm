//! What the opponents make up their minds to do. `foes::see` tells them
//! where the player is; here they choose where to go: to cover from which
//! they rise to shoot, round the player's flank, away from a grenade, or
//! after somebody they have lost. `foes::act` then does it.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    ballistics::Bullets,
    foes::Foe,
    harm::Layer,
    player::Player,
    props::{self, Fuse},
    sound::{Play, Sound},
    tuning::Tuning,
    walker::Walker,
    ways::Ways,
};

/// s: how long they go on fighting without seeing anybody; how long a throw
/// takes, and when in it the hand lets go.
pub const FIGHTS: f32 = 8.0;
pub const TOSS: f32 = 1.0;
const LETS_GO: f32 = 0.55;

/// How high somebody's eyes are over cover, and what of them is behind it.
const OVER: f32 = 1.5;
const BEHIND: f32 = 0.75;

/// What they do together.
#[derive(Resource, Default)]
pub struct Squad {
    /// s until somebody may throw a grenade again.
    grenade: f32,
    /// Where the player has been sitting, and for how long.
    sat: (Vec3, f32),
}

/// Behind something, and how that goes on.
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub at: Vec3,
    /// Up to shoot, or down; and for how long still.
    pub up: bool,
    pub left: f32,
}

pub fn think(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    ways: Res<Ways>,
    space: SpatialQuery,
    bullets: Res<Bullets>,
    mut squad: ResMut<Squad>,
    players: Query<(Entity, &Player, &Transform), Without<Foe>>,
    fuses: Query<(&Fuse, &Transform), Without<Foe>>,
    mut foes: Query<(Entity, &mut Foe, &mut Walker, &Transform)>,
    mut plays: MessageWriter<Play>,
) {
    let dt = time.delta_secs();
    let spec = &tuning.foes;
    let Ok((hunted, player, player_at)) = players.single() else { return };
    squad.grenade = (squad.grenade - dt).max(0.0);
    if squad.sat.0.distance(player_at.translation) > 3.0 || player.dead.is_some() {
        squad.sat = (player_at.translation, 0.0);
    }
    squad.sat.1 += dt;
    // Who else is at it, and where they are or will be.
    let mates: Vec<(Entity, Vec3)> = foes.iter().filter(|f| f.1.engaged > 0.0).map(|(e, f, _, at)| (e, f.cover.map_or(at.translation, |c| c.at))).collect();

    for (me, mut foe, mut walker, at) in &mut foes {
        let foe = &mut *foe;
        let here = at.translation;
        let feet = walker.feet(here);
        // Up on something they stay, and see everything.
        let free = foe.post.y < 0.5 && foe.leash > 2.0;
        foe.think -= dt;
        foe.stun = (foe.stun - dt).max(0.0);
        foe.flees = (foe.flees - dt).max(0.0);
        foe.engaged = if foe.last.is_none() { 0.0 } else if foe.notice >= 1.0 { FIGHTS } else { (foe.engaged - dt).max(0.0) };
        let fights = foe.engaged > 0.0;
        if !fights {
            foe.cover = None;
        }

        // A grenade: away from it, whatever else there was to do.
        let near = fuses.iter().filter(|(f, at)| !f.burns && at.translation.distance(here) < 5.0).map(|f| f.1.translation).next();
        if let Some(danger) = near
            && free
            && foe.flees <= 0.0
        {
            let away = ways.about(feet, 8.0).into_iter().max_by(|a, b| (a.0.distance(danger) - 0.4 * a.1).total_cmp(&(b.0.distance(danger) - 0.4 * b.1)));
            if let Some((to, ..)) = away {
                (foe.goal, foe.flees, foe.think, foe.cover, foe.toss) = (to, 1.8, 1.8, None, 0.0);
                walker.crouch = false;
                plays.write(Play::at(Sound::Radio, here).gain(1.0).pitch(1.25));
            }
        }
        if foe.flees > 0.0 {
            continue;
        }

        // Bullets close by keep heads down.
        let passed = |b: &crate::ballistics::Bullet| {
            let (a, along) = (b.before, b.at - b.before);
            let head = here + Vec3::Y * 0.5;
            let t = ((head - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + along * t).distance(head) < 1.1
        };
        let pressed = foe.stun > 0.0 || bullets.0.iter().any(|b| b.by == hunted && passed(b));
        if pressed {
            foe.error = (foe.error + 12.0 * dt).min(10.0);
        }

        // Up and down behind cover.
        let behind = foe.cover.is_some_and(|c| c.at.with_y(0.0).distance(here.with_y(0.0)) < 0.6);
        if let Some(cover) = foe.cover.as_mut().filter(|_| behind) {
            cover.left -= dt;
            if cover.up && (pressed || foe.reload > 0.0 || foe.toss > 0.0) {
                (cover.up, cover.left) = (false, 0.8 + 0.9 * foe.dice.unit());
            } else if cover.left <= 0.0 && foe.reload <= 0.0 && foe.toss <= 0.0 {
                cover.up = !cover.up;
                cover.left = if cover.up { 1.6 + 1.6 * foe.dice.unit() } else { (0.7 + 1.4 * foe.dice.unit()) * (0.5 + spec.care) };
                // Whoever rises does not shoot before the gun is up.
                if cover.up {
                    foe.cool = foe.cool.max(0.45);
                }
            }
            walker.crouch = !cover.up;
        } else if foe.cover.is_some() {
            walker.crouch = false;
        }

        // The hand with a grenade in it.
        if foe.toss > 0.0 {
            let before = foe.toss;
            foe.toss = (foe.toss - dt).max(0.0);
            let lets_go = TOSS * (1.0 - LETS_GO);
            if before > lets_go && foe.toss <= lets_go
                && let Some((velocity, from)) = foe.throws
            {
                props::throw_grenade(&mut commands, from, velocity, me);
                plays.write(Play::at(Sound::Rustle, from));
            }
        } else if let Some((seen, age)) = foe.last
            && fights
            && foe.nades > 0
            && spec.grenades
            && squad.grenade <= 0.0
            && squad.sat.1 > 5.0
            && age < 6.0
            && walker.grounded
            && !mates.iter().any(|m| m.0 != me && m.1.distance(seen) < 6.0)
        {
            let from = here + Vec3::Y * 0.75 + (seen - here).with_y(0.0).normalize_or_zero() * 0.45;
            let to = seen.with_y(seen.y - 1.5) + foe.dice.ball().with_y(0.0) * 1.2;
            if let Some(velocity) = lob(&space, from, to, tuning.world.gravity) {
                foe.nades -= 1;
                foe.toss = TOSS;
                foe.throws = Some((velocity, from));
                squad.grenade = 14.0;
                plays.write(Play::at(Sound::Radio, here).gain(1.0).pitch(0.8));
            } else {
                // Not from here; no need to try again in every step.
                squad.grenade = 1.0;
            }
        }

        if foe.think > 0.0 {
            continue;
        }
        foe.side = if foe.dice.unit() < 0.5 { -1.0 } else { 1.0 };
        let leash = spec.leash.min(foe.leash);
        // Fighting they go further than on their round.
        let reach = if fights && free { leash + 8.0 } else { leash };
        let mut goal;
        foe.think = 1.0 + 1.6 * foe.dice.unit();
        match foe.last {
            Some((seen, age)) if fights => {
                let others: Vec<Vec3> = mates.iter().filter(|m| m.0 != me).map(|m| m.1).collect();
                let nearest = others.iter().all(|o| o.distance(seen) > here.distance(seen));
                if free && age > 3.5 && nearest {
                    // One goes to look, the others keep their guns on it.
                    (goal, foe.cover) = (seen, None);
                    walker.crouch = false;
                } else if let Some(at) = free.then(|| shelter(&ways, &space, feet, seen, foe.post, reach, &others)).flatten() {
                    if foe.cover.is_none_or(|c| c.at.distance(at) > 0.6) {
                        foe.cover = Some(Cover { at, up: false, left: 0.4 + 0.5 * foe.dice.unit() });
                    }
                    goal = at;
                    // There for a while, then perhaps another one.
                    foe.think = 5.0 + 6.0 * foe.dice.unit();
                } else {
                    // Not closer than ten metres, and never still for long.
                    foe.cover = None;
                    let toward = (seen - here).with_y(0.0).normalize_or_zero();
                    let step = if seen.distance(here) > 24.0 { 5.0 } else if seen.distance(here) < 9.0 { -4.0 } else { 0.0 };
                    goal = here + toward * step + Vec3::new(-toward.z, 0.0, toward.x) * foe.side * (2.0 + 4.0 * foe.dice.unit());
                    walker.crouch = foe.dice.unit() < spec.care * 0.6;
                }
            }
            Some((seen, _)) => {
                walker.crouch = false;
                goal = seen;
                foe.think = 3.0 + 3.0 * foe.dice.unit();
                // There, and nobody: they look about.
                if free && seen.with_y(0.0).distance(here.with_y(0.0)) < 2.5 {
                    goal = any(&ways, feet, 7.0, foe).unwrap_or(here);
                }
            }
            None if foe.faces.is_some() => {
                walker.crouch = false;
                foe.think = 1.0;
                goal = foe.post;
            }
            None if !foe.round.is_empty() => {
                walker.crouch = false;
                // Their post goes with them: wherever they are is where a
                // fight finds them.
                foe.post = foe.round[foe.turn % foe.round.len()];
                goal = foe.post;
                foe.think = 0.4;
                if goal.with_y(0.0).distance(here.with_y(0.0)) < 1.1 {
                    foe.turn += 1;
                    foe.think = 1.2 + 2.2 * foe.dice.unit();
                }
            }
            None => {
                walker.crouch = false;
                foe.think = 3.0 + 5.0 * foe.dice.unit();
                goal = free.then(|| any(&ways, foe.post, leash.min(7.0), foe)).flatten().unwrap_or_else(|| {
                    let off = foe.dice.disc() * 7.0;
                    foe.post + Vec3::new(off.x, 0.0, off.y)
                });
            }
        }
        foe.goal = foe.post + (goal - foe.post).with_y(0.0).clamp_length_max(reach);
    }
}

/// Somewhere one gets to from there.
fn any(ways: &Ways, from: Vec3, far: f32, foe: &mut Foe) -> Option<Vec3> {
    let all = ways.about(from, far);
    all.get((foe.dice.unit() * all.len() as f32) as usize).map(|a| a.0)
}

/// Behind something that hides whoever crouches, and over which one can
/// shoot who stands; not where the others are already, but round the side.
fn shelter(ways: &Ways, space: &SpatialQuery, from: Vec3, threat: Vec3, post: Vec3, reach: f32, others: &[Vec3]) -> Option<Vec3> {
    let bearing = |p: Vec3| (p.x - threat.x).atan2(p.z - threat.z);
    let mut spots: Vec<(f32, Vec3)> = ways
        .about(from, 14.0)
        .into_iter()
        .filter(|(at, _, low)| *low && at.distance(post.with_y(0.0)) < reach)
        .filter_map(|(at, walk, _)| {
            let far = at.distance(threat.with_y(0.0));
            if !(5.5..32.0).contains(&far) || others.iter().any(|o| o.with_y(0.0).distance(at) < 1.6) {
                return None;
            }
            // The further round from the others, the harder for the player.
            let aside = others.iter().map(|o| ((bearing(*o) - bearing(at) + PI).rem_euclid(2.0 * PI) - PI).abs()).fold(1.3, f32::min);
            Some((0.7 * walk + 0.3 * (far - 13.0).abs() - 5.0 * aside, at))
        })
        .collect();
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let still = SpatialQueryFilter::from_mask(Layer::Static);
    let hidden = |at: Vec3| {
        let to = at - threat;
        Dir3::new(to).is_ok_and(|dir| space.cast_ray(threat, dir, to.length(), true, &still).is_some())
    };
    let mut tried: Vec<Vec3> = Vec::new();
    for (_, at) in spots {
        if tried.iter().any(|t| t.distance(at) < 0.8) {
            continue;
        }
        if hidden(at + Vec3::Y * BEHIND) && !hidden(at + Vec3::Y * OVER) {
            return Some(at);
        }
        tried.push(at);
        if tried.len() > 14 {
            break;
        }
    }
    None
}

/// How to throw something there: high if there is room, else flat.
fn lob(space: &SpatialQuery, from: Vec3, to: Vec3, gravity: f32) -> Option<Vec3> {
    let flat = (to - from).with_y(0.0).length();
    if !(7.0..24.0).contains(&flat) {
        return None;
    }
    let still = SpatialQueryFilter::from_mask(Layer::Static);
    [0.9 + 0.05 * flat, 0.6 + 0.035 * flat].into_iter().find_map(|long| {
        let velocity = (to - from) / long + Vec3::Y * 0.5 * gravity * long;
        let place = |t: f32| from + velocity * t - Vec3::Y * 0.5 * gravity * t * t;
        let clear = (0..10).all(|i| {
            let (a, b) = (place(long * i as f32 / 10.5), place(long * (i + 1) as f32 / 10.5));
            Dir3::new(b - a).is_ok_and(|dir| space.cast_ray(a, dir, a.distance(b) + 0.05, true, &still).is_none())
        });
        clear.then_some(velocity)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Guard, Thing};
    use crate::{
        foes::Post,
        guns::Fired,
        mission::Place,
        tests::{game, run},
    };

    /// Moves the player, inside a step of the simulation.
    #[derive(Resource, Default)]
    struct Put(Option<Vec3>);

    #[derive(Resource, Default)]
    struct Shots(usize);

    /// The player stands in the open and does nothing: they take cover, rise
    /// from it and shoot, throw something in the end, and get stuck nowhere.
    fn fight(level: usize) {
        let mut app = game(Place(level));
        app.init_resource::<Put>().add_systems(FixedUpdate, |mut put: ResMut<Put>, mut players: Query<&mut Transform, With<Player>>| {
            if let (Some(to), Ok(mut at)) = (put.0.take(), players.single_mut()) {
                at.translation = to;
            }
        });
        app.init_resource::<Shots>().add_systems(Update, |mut shots: ResMut<Shots>, mut fired: MessageReader<Fired>| shots.0 += fired.read().count());
        app.world_mut().resource_mut::<Tuning>().world.unhurt = true;
        run(&mut app, 1.0);
        // In the open, some way off, where most of them see it.
        let world = app.world_mut();
        let posts: Vec<Vec3> = world.query_filtered::<&Transform, With<Post>>().iter(world).map(|t| t.translation).filter(|p| p.y < 0.5).collect();
        let plan = &Place(level).level().unwrap().plan;
        let crowd = |p: Vec3| posts.iter().filter(|q| (7.0..20.0).contains(&q.distance(p))).map(|q| plan.square(*q)).filter(|s| !matches!(plan.at(s.0, s.1), Thing::Guard(Guard { waits: Some(_), .. })) && crate::check::watches(plan, *s, plan.at(s.0, s.1), plan.square(p))).count();
        let ways = world.resource::<Ways>();
        let place = posts.iter().flat_map(|p| ways.about(*p, 12.0)).filter(|a| !a.2).max_by_key(|a| crowd(a.0)).unwrap().0;
        world.resource_mut::<Put>().0 = Some(place + Vec3::Y * 0.95);

        let (mut fighting, mut covered, mut ducked, mut up, mut shots, mut thrown) = (0, 0, 0, 0, 0, 0);
        let mut before: Vec<Entity> = Vec::new();
        let mut still: std::collections::HashMap<Entity, (Vec3, u32)> = Default::default();
        let mut longest = 0;
        for _ in 0..60 * 45 {
            app.update();
            let world = app.world_mut();
            shots += std::mem::take(&mut world.resource_mut::<Shots>().0);
            let fuses: Vec<Entity> = world.query_filtered::<Entity, With<Fuse>>().iter(world).collect();
            thrown += fuses.iter().filter(|f| !before.contains(f)).count();
            before = fuses;
            for (e, foe, walker, at) in world.query::<(Entity, &Foe, &Walker, &Transform)>().iter(world) {
                assert!(at.translation.is_finite() && at.translation.y > 0.0, "level {level}: one at {}", at.translation);
                if foe.engaged <= 0.0 {
                    continue;
                }
                fighting += 1;
                covered += foe.cover.is_some() as u32;
                ducked += (foe.cover.is_some() && walker.crouch) as u32;
                up += foe.cover.is_some_and(|c| c.up) as u32;
                // On the way somewhere, but not getting on.
                let going = foe.goal.with_y(0.0).distance(at.translation.with_y(0.0)) > 1.5 && foe.post.y < 0.5;
                let s = still.entry(e).or_insert((at.translation, 0));
                if !going || s.0.distance(at.translation) > 0.3 {
                    *s = (at.translation, 0);
                }
                s.1 += 1;
                longest = longest.max(s.1);
            }
        }
        println!("level {level}: {:.1} fighting, {:.0} % with cover, {:.0} % ducked, {:.0} % up; {shots} shots, {thrown} grenades, stuck for {:.1} s at most", fighting as f32 / 2700.0, 100.0 * covered as f32 / fighting as f32, 100.0 * ducked as f32 / fighting as f32, 100.0 * up as f32 / fighting as f32, longest as f32 / 60.0);
        assert!(fighting > 2700, "level {level}: hardly anybody fights");
        assert!(covered * 4 > fighting && up > 0 && ducked > 0, "level {level}: {covered} of {fighting} in cover, {ducked} down, {up} up");
        assert!(shots > 30, "level {level}: {shots} shots");
        assert!(longest < 60 * 8, "level {level}: one got nowhere for {longest} steps");
    }

    #[test]
    fn a_squad_fights_from_cover_in_the_depot() {
        fight(1);
    }

    #[test]
    fn a_squad_fights_from_cover_in_the_fuel_store() {
        fight(2);
    }

    #[test]
    fn a_squad_fights_from_cover_in_the_relay_station() {
        fight(3);
    }

    #[test]
    fn at_the_harbour_they_fight_from_cover() {
        fight(4);
    }

    #[test]
    fn in_the_barracks_they_fight_from_cover() {
        fight(5);
    }

    #[test]
    fn in_the_fortress_they_fight_from_cover() {
        fight(6);
    }
}
