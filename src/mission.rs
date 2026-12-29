//! Being in a level: which one, what is to be done in it, and the things
//! that wait for it. Everything that can happen raises a *flag*, which is
//! just a name: a key is taken, a switch pressed, a zone entered, the last
//! of a group has fallen. Doors open, guards arrive and objectives are done
//! when their flag is up; none of them knows what raised it.

use std::collections::HashSet;

use bevy::prelude::*;

use crate::{
    ballistics::Bullets,
    controls::Intent,
    foes::{Foe, Post},
    guns::{Arsenal, Shooting},
    levels,
    lift::Lifter,
    plan,
    player::{Begin, Player},
    props::{Fades, Loose},
    sky::Mood,
    sound::{Play, Sound},
    tools,
    walker::{Walker, Walking},
    yard,
};

/// Raised when the level is over.
pub const EXIT: &str = "exit";

/// Where the game is: 0 is the yard, the levels come after it, and quite
/// apart is what the editor tries.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place(pub usize);

impl Place {
    pub const TRIAL: Self = Self(usize::MAX);

    pub fn count() -> usize {
        plan::count() + 1
    }

    pub fn level(self) -> Option<&'static plan::Level> {
        if self == Self::TRIAL { plan::trial() } else { plan::get(self.0.checked_sub(1)?) }
    }

    pub fn name(self) -> &'static str {
        self.level().map_or("The yard: nothing to do, everything to play with", |l| l.name)
    }

    /// Where to go from here; after the last level, back to the yard.
    pub fn next(self) -> Self {
        if self == Self::TRIAL { self } else { Self((self.0 + 1) % Self::count()) }
    }
}

/// Asks to go somewhere, or to start the same place afresh.
#[derive(Message, Clone, Copy, Debug)]
pub struct Travel(pub Place);

/// Stands or hangs where it is as long as one is in this place.
#[derive(Component)]
pub struct Scenery;

/// What raises a flag, on everything that does: the marker on the screen
/// points to the nearest one.
#[derive(Component, Clone, Copy, Debug)]
pub struct Raises(pub &'static str);

/// Raises its flag when the player is in it: half its size.
#[derive(Component, Clone, Copy, Debug)]
pub struct Zone(pub Vec3);

/// Dying, one starts again from the last of these.
#[derive(Component)]
pub struct Checkpoint {
    pub passed: bool,
}

/// Pressed by hand; says what it is.
#[derive(Component)]
pub struct Switch {
    pub label: &'static str,
    pub pressed: bool,
}

/// To be destroyed: its flag goes up with the last of them.
#[derive(Component)]
pub struct Target;

/// Slides aside, once, when somebody comes or when its flag goes up.
#[derive(Component)]
pub struct Door {
    pub needs: Option<&'static str>,
    pub shut: Vec3,
    pub open: Vec3,
    pub moved: f32,
    pub opens: bool,
}

/// What the player could do where they stand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Offer {
    Press(&'static str),
    Locked(&'static str),
}

/// How it goes in this level. In the yard there is nothing to do.
#[derive(Resource, Default, Debug)]
pub struct Mission {
    pub flags: HashSet<&'static str>,
    /// What to do, in this order, and the flag that says it is done.
    pub steps: &'static [(&'static str, &'static str)],
    pub over: bool,
    /// Seconds spent, opponents fallen of how many, own deaths.
    pub time: f32,
    pub fallen: usize,
    pub posted: usize,
    pub deaths: u32,
    /// Something to read for a moment, and for how long still.
    pub note: (String, f32),
    pub offer: Option<Offer>,
    /// Where the next thing to do is, and how many of it are left.
    pub marker: Option<Vec3>,
    pub left: usize,
}

impl Mission {
    pub fn raise(&mut self, flag: &'static str) {
        self.flags.insert(flag);
    }

    pub fn up(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.note = (text.into(), 3.0);
    }

    /// The first thing that is not done yet.
    pub fn step(&self) -> Option<(&'static str, &'static str)> {
        self.steps.iter().find(|(_, flag)| !self.up(flag)).copied()
    }
}

pub struct MissionPlugin;

impl Plugin for MissionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Place>()
            .init_resource::<Mission>()
            .add_message::<Travel>()
            .add_systems(Startup, |place: Res<Place>, mut travels: MessageWriter<Travel>| {
                travels.write(Travel(*place));
            })
            .add_systems(Update, travel)
            .add_systems(FixedUpdate, (enter, press, count, doors, watch).chain().after(Walking).before(Shooting).run_if(|m: Res<Mission>| !m.over));
    }
}

/// Takes one place away and puts another up, and the player into it.
fn travel(
    mut commands: Commands,
    mut travels: MessageReader<Travel>,
    old: Query<Entity, Or<(With<Loose>, With<Scenery>, With<Fades>)>>,
    mut players: Query<(Entity, &mut Player, &mut Walker, &mut Transform, &mut Arsenal, &mut Intent)>,
    mut place: ResMut<Place>,
    mut mission: ResMut<Mission>,
    mut begin: ResMut<Begin>,
    mut bullets: ResMut<Bullets>,
    mut time: ResMut<Time<Virtual>>,
    mood: Option<ResMut<Mood>>,
) {
    let Some(Travel(to)) = travels.read().last().copied() else { return };
    for entity in &old {
        commands.entity(entity).try_despawn();
    }
    bullets.0.clear();
    time.set_relative_speed(1.0);
    // What is no longer there is the yard.
    *place = if to.level().is_some() { to } else { Place(0) };
    *mission = Mission::default();
    let arms = match place.level() {
        None => {
            yard::raise(&mut commands);
            *begin = Begin::default();
            Arsenal::default()
        }
        Some(level) => {
            begin.at = levels::build(&mut commands, level);
            begin.yaw = 0.0;
            mission.steps = &level.steps;
            mission.say(level.name);
            if let Some(mut mood) = mood
                && std::env::var_os("BUMM_MOOD").is_none()
            {
                mood.set_if_neq(level.mood);
            }
            Arsenal::carrying(&level.arms)
        }
    };
    let mut pitch = 0.0;
    if let Some([x, z, yaw, up]) = tools::floats::<4>("BUMM_START") {
        (*begin, pitch) = (Begin { at: Vec3::new(x, 0.0, z), yaw }, up);
    }
    for (entity, mut player, mut walker, mut transform, mut arsenal, mut intent) in &mut players {
        *player = Player::fresh(begin.yaw, pitch, if place.0 == 0 { 100.0 } else { levels::MENDS });
        *walker = Walker::new(walker.tall.0, walker.tall.1, walker.radius);
        transform.translation = begin.at + Vec3::Y * (walker.height / 2.0 + 0.02);
        *arsenal = arms.afresh();
        intent.spend();
        commands.entity(entity).insert((Lifter::default(), walker.collider()));
    }
}

/// Zones and checkpoints.
fn enter(mut mission: ResMut<Mission>, mut begin: ResMut<Begin>, players: Query<(&Player, &Walker, &Transform)>, zones: Query<(&Transform, &Zone, Option<&Raises>)>, mut checks: Query<(&Transform, &mut Checkpoint)>, mut plays: MessageWriter<Play>) {
    let Ok((player, walker, at)) = players.single() else { return };
    if player.dead.is_some() {
        return;
    }
    let feet = walker.feet(at.translation);
    let inside = |middle: Vec3, half: Vec3| (feet + Vec3::Y * 0.1 - middle).abs().cmple(half).all();
    for (at, zone, raises) in &zones {
        if let Some(Raises(flag)) = raises
            && !mission.up(flag)
            && inside(at.translation, zone.0)
        {
            // One leaves when everything else is done, not before.
            if *flag == EXIT && mission.step().is_some_and(|(_, next)| next != EXIT) {
                continue;
            }
            mission.raise(flag);
        }
    }
    for (at, mut check) in &mut checks {
        if !check.passed && inside(at.translation, levels::zone()) {
            check.passed = true;
            *begin = Begin { at: at.translation.with_y(feet.y), yaw: player.yaw };
            mission.say("checkpoint");
            plays.write(Play::here(Sound::Take).gain(0.3).pitch(0.8));
        }
    }
}

fn press(mut commands: Commands, mut mission: ResMut<Mission>, mut players: Query<(&Player, &Walker, &Transform, &mut Intent, &Lifter)>, mut switches: Query<(Entity, &Transform, &mut Switch, &Raises)>, mut plays: MessageWriter<Play>) {
    mission.offer = None;
    let Ok((player, walker, at, mut intent, lifter)) = players.single_mut() else { return };
    if player.dead.is_some() || lifter.carries().is_some() {
        return;
    }
    let eye = player.eye(walker, at.translation);
    for (entity, at, mut switch, Raises(flag)) in &mut switches {
        let to = at.translation + Vec3::Y * 0.3 - eye;
        if switch.pressed || to.length() > 2.6 || (player.aim() * Vec3::NEG_Z).with_y(0.0).dot(to.with_y(0.0)) < 0.0 {
            continue;
        }
        mission.offer = Some(Offer::Press(switch.label));
        if intent.grab {
            // This was for the switch, not for the crate beside it.
            intent.grab = false;
            switch.pressed = true;
            mission.raise(flag);
            commands.entity(entity).with_child(levels::lit());
            plays.write(Play::at(Sound::Door, at.translation).gain(0.7).pitch(1.5));
        }
    }
}

/// Who has fallen, and whether the last of a group or of the targets has.
fn count(mut mission: ResMut<Mission>, posts: Query<(&Post, Option<&Raises>)>, targets: Query<&Raises, With<Target>>, mut had: Local<HashSet<&'static str>>, mut dead: Local<bool>, players: Query<&Player>) {
    mission.posted = posts.iter().len();
    mission.fallen = posts.iter().filter(|(p, _)| p.fallen).count();
    let mut left: HashSet<&'static str> = posts.iter().filter(|(p, _)| !p.fallen).filter_map(|(_, r)| Some(r?.0)).collect();
    left.extend(targets.iter().map(|r| r.0));
    // A fresh mission: what the last one had does not count.
    if mission.time == 0.0 {
        had.clear();
    }
    for flag in had.difference(&left) {
        mission.raise(flag);
    }
    *had = left;
    let now = players.iter().any(|p| p.dead.is_some());
    mission.deaths += (now && !*dead) as u32;
    *dead = now;
}

fn doors(time: Res<Time>, mut mission: ResMut<Mission>, players: Query<&Transform, (With<Player>, Without<Door>)>, foes: Query<&Transform, (With<Foe>, Without<Door>)>, mut doors: Query<(&mut Door, &mut Transform)>, mut plays: MessageWriter<Play>) {
    let Ok(player) = players.single() else { return };
    for (mut door, mut at) in &mut doors {
        if door.moved >= 1.0 {
            continue;
        }
        if !door.opens {
            let near = |p: &Transform, far: f32| (p.translation - door.shut).with_y(0.0).length() < far;
            let opens = match door.needs {
                None => near(player, 2.6) || foes.iter().any(|f| near(f, 1.4)),
                Some(flag) => {
                    if !mission.up(flag) && near(player, 2.6) {
                        mission.offer = mission.offer.or(Some(Offer::Locked(flag)));
                    }
                    mission.up(flag)
                }
            };
            if !opens {
                continue;
            }
            door.opens = true;
            plays.write(Play::at(Sound::Door, door.shut).gain(1.2));
        }
        door.moved = (door.moved + time.delta_secs() / 0.9).min(1.0);
        let t = door.moved * door.moved * (3.0 - 2.0 * door.moved);
        at.translation = door.shut.lerp(door.open, t);
    }
}

/// What is next, where, and whether that was all.
fn watch(time: Res<Time>, mut mission: ResMut<Mission>, players: Query<&Transform, With<Player>>, raisers: Query<(&GlobalTransform, &Raises, Option<&Post>)>, foes: Query<&Transform, With<Foe>>, mut said: Local<Option<&'static str>>, mut plays: MessageWriter<Play>) {
    let first = mission.time == 0.0;
    mission.time += time.delta_secs();
    mission.note.1 = (mission.note.1 - time.delta_secs()).max(0.0);
    let step = mission.step();
    if !first && *said != step.map(|s| s.1) && !mission.steps.is_empty() {
        plays.write(Play::here(Sound::Chime).gain(0.5));
    }
    *said = step.map(|s| s.1);
    if mission.up(EXIT) {
        mission.over = true;
    }
    let Ok(player) = players.single() else { return };
    // A guard's flag is where the guard is, not the post.
    let places: Vec<Vec3> = raisers
        .iter()
        .filter(|(_, r, post)| step.is_some_and(|s| s.1 == r.0) && !post.is_some_and(|p| p.fallen))
        .map(|(at, _, post)| post.and_then(|p| foes.get(p.guard?).ok()).map_or(at.translation(), |f| f.translation))
        .collect();
    mission.left = places.len();
    mission.marker = places.into_iter().min_by(|a, b| a.distance(player.translation).total_cmp(&b.distance(player.translation)));
}
