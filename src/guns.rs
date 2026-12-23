//! The guns, as numbers and as something to handle: triggers, magazines,
//! recoil. The numbers are the real ones where there are any (muzzle
//! velocity, bullet weight, rate of fire, magazine), and damage follows
//! from the bullet's energy where it hits, so distance and whatever it went
//! through on the way count by themselves.

use avian3d::prelude::Gravity;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    ballistics::{Bullet, Bullets},
    controls::Intent,
    harm::Noise,
    lift::Lifter,
    player::Player,
    props,
    sound::{Play, Sound},
    tools::Dice,
    tuning::Tuning,
    walker::{Walker, Walking},
};

pub const PISTOL: usize = 0;
pub const CARBINE: usize = 1;
pub const SHOTGUN: usize = 2;
pub const RIFLE: usize = 3;
/// Not a gun: it picks things up and throws them. See `lift`.
pub const LIFTER: usize = 4;
pub const SLOTS: usize = 5;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct GunSpec {
    pub name: String,
    /// Muzzle velocity, m/s, and a bullet's weight, g.
    pub speed: f32,
    pub grams: f32,
    /// What the air takes: the share of its speed a bullet loses, per m.
    pub drag: f32,
    /// How many leave at once: a shotgun's shot.
    pub pellets: u32,
    /// The distance the sights are set for, m.
    pub zero: f32,

    /// Rounds a minute at most; for a pump or a bolt, how fast a hand is.
    pub rpm: f32,
    pub automatic: bool,
    pub magazine: u32,
    /// Seconds for a new magazine with a round still in the chamber, and
    /// without one. For a tube magazine: per shell.
    pub reload: f32,
    pub reload_empty: f32,
    pub by_shell: bool,

    /// Half the angle shots scatter in, degrees: from the hip, aimed, and
    /// what each shot in a burst adds.
    pub hip: f32,
    pub aimed: f32,
    pub bloom: f32,
    /// How far a shot throws the aim up and sideways, degrees, and how
    /// fast it comes back, 1/s.
    pub climb: f32,
    pub sway: f32,
    pub settle: f32,
    /// How far it jumps back in the hands, cm.
    pub jolt: f32,

    /// Seconds to bring the sights to the eye, and how much larger the
    /// world is through them.
    pub aim_time: f32,
    pub zoom: f32,
    pub scope: bool,
}

impl Default for GunSpec {
    fn default() -> Self {
        Self {
            name: "gun".into(),
            speed: 400.0,
            grams: 8.0,
            drag: 0.002,
            pellets: 1,
            zero: 25.0,
            rpm: 400.0,
            automatic: false,
            magazine: 15,
            reload: 1.7,
            reload_empty: 2.1,
            by_shell: false,
            hip: 1.2,
            aimed: 0.15,
            bloom: 0.3,
            climb: 1.2,
            sway: 0.4,
            settle: 7.0,
            jolt: 3.0,
            aim_time: 0.18,
            zoom: 1.2,
            scope: false,
        }
    }
}

impl GunSpec {
    pub fn all() -> [GunSpec; 4] {
        [
            // 9 × 19 mm, a service pistol.
            GunSpec {
                name: "9 mm pistol".into(),
                speed: 375.0,
                grams: 7.5,
                drag: 0.0026,
                zero: 25.0,
                rpm: 450.0,
                magazine: 17,
                reload: 1.5,
                reload_empty: 1.9,
                hip: 0.9,
                aimed: 0.14,
                bloom: 0.45,
                climb: 1.5,
                sway: 0.45,
                settle: 8.0,
                jolt: 3.2,
                aim_time: 0.14,
                zoom: 1.2,
                ..default()
            },
            // 5.56 × 45 mm from a 37 cm barrel.
            GunSpec {
                name: "5.56 carbine".into(),
                speed: 880.0,
                grams: 4.0,
                drag: 0.0015,
                zero: 100.0,
                rpm: 780.0,
                automatic: true,
                magazine: 30,
                reload: 2.1,
                reload_empty: 2.7,
                hip: 1.4,
                aimed: 0.05,
                bloom: 0.16,
                climb: 0.62,
                sway: 0.30,
                settle: 6.0,
                jolt: 2.2,
                aim_time: 0.20,
                zoom: 1.4,
                ..default()
            },
            // 12 gauge, eight balls of 00 buckshot.
            GunSpec {
                name: "12 gauge pump".into(),
                speed: 400.0,
                grams: 3.5,
                drag: 0.0055,
                pellets: 8,
                zero: 25.0,
                rpm: 78.0,
                magazine: 7,
                reload: 0.50,
                reload_empty: 0.50,
                by_shell: true,
                hip: 2.3,
                aimed: 1.6,
                bloom: 0.0,
                climb: 4.8,
                sway: 1.0,
                settle: 5.0,
                jolt: 7.5,
                aim_time: 0.22,
                zoom: 1.2,
                ..default()
            },
            // 7.62 × 51 mm, a bolt and a scope.
            GunSpec {
                name: "7.62 bolt-action".into(),
                speed: 830.0,
                grams: 9.5,
                drag: 0.00075,
                zero: 100.0,
                rpm: 46.0,
                magazine: 5,
                reload: 2.5,
                reload_empty: 3.3,
                hip: 3.2,
                aimed: 0.008,
                bloom: 0.0,
                climb: 4.4,
                sway: 0.7,
                settle: 4.5,
                jolt: 6.5,
                aim_time: 0.30,
                zoom: 6.0,
                scope: true,
                ..default()
            },
        ]
    }

    /// Seconds from one shot to the next.
    pub fn interval(&self) -> f32 {
        60.0 / self.rpm.max(1.0)
    }

    /// Worked by hand between shots: pump or bolt.
    pub fn manual(&self) -> bool {
        self.rpm < 120.0
    }

    pub fn energy(&self) -> f32 {
        0.5 * self.grams / 1000.0 * self.speed * self.speed
    }

    /// Lets one shot go, along `aim` (whose −z is where the sights point).
    pub fn shoot(&self, bullets: &mut Bullets, dice: &mut Dice, by: Entity, from: Vec3, aim: Quat, scatter: f32, gravity: f32, tracer: bool) {
        // Up a little, so the bullet falls back into the line of sight
        // where the sights are set for.
        let up = 0.5 * gravity * self.zero / (self.speed * self.speed);
        for _ in 0..self.pellets.max(1) {
            // More often near the middle than at the edge.
            let off = dice.disc() * dice.unit().sqrt() * scatter.to_radians();
            let dir = aim * Vec3::new(off.x, off.y + up, -1.0).normalize();
            bullets.0.push(Bullet::new(by, from, dir * self.speed, self.grams / 1000.0, self.drag, tracer));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Doing {
    Ready,
    /// Coming up into the hands: seconds so far.
    Draw(f32),
    /// Going away, for another.
    Stow(f32, usize),
    /// Seconds so far, and seconds it takes.
    Reload(f32, f32),
}

pub const DRAW: f32 = 0.38;
pub const STOW: f32 = 0.22;

/// What the player carries.
#[derive(Component, Debug)]
pub struct Arsenal {
    /// Rounds in each gun, the one in the chamber among them.
    pub loaded: [u32; 4],
    /// Rounds beside those; None: they never run out.
    pub reserve: [Option<u32>; 4],
    /// Which slots there is something in.
    pub has: [bool; SLOTS],
    pub grenades: Option<u32>,
    pub held: usize,
    pub doing: Doing,
    /// 0 at the hip, 1 with the sights at the eye.
    pub aimed: f32,
    /// Seconds until it can fire again.
    pub cool: f32,
    /// What the last shots add to the scatter, degrees.
    pub heat: f32,
    /// How much shots scatter right now, degrees.
    pub scatter: f32,
    /// Seconds until the next grenade.
    pub arm: f32,
    /// Shots fired so far, for whoever draws them.
    pub shots: u32,
    dry: bool,
}

impl Default for Arsenal {
    fn default() -> Self {
        Self { loaded: GunSpec::all().map(|g| g.magazine), reserve: [None; 4], has: [true; SLOTS], grenades: None, held: CARBINE, doing: Doing::Draw(0.0), aimed: 0.0, cool: 0.0, heat: 0.0, scatter: 1.0, arm: 0.0, shots: 0, dry: false }
    }
}

impl Arsenal {
    /// Only these guns, loaded, with so many rounds beside; the last one in
    /// hand. The pistol never runs out, so nobody is ever left with nothing.
    pub fn carrying(arms: &[(usize, u32)]) -> Self {
        let mut all = Self { loaded: [0; 4], reserve: [None, Some(0), Some(0), Some(0)], has: [false; SLOTS], grenades: Some(0), ..Self::default() };
        for &(slot, rounds) in arms {
            all.has[slot] = true;
            all.held = slot;
            if let Some(gun) = GunSpec::all().get(slot) {
                all.loaded[slot] = gun.magazine;
                all.reserve[slot] = all.reserve[slot].map(|_| rounds);
            }
        }
        all
    }

    /// The same guns and rounds, but in hands that do nothing yet.
    pub fn afresh(&self) -> Self {
        Self { loaded: self.loaded, reserve: self.reserve, has: self.has, grenades: self.grenades, held: self.held, ..Self::default() }
    }

    /// More rounds, up to a limit; false if there is no use for them.
    pub fn stock(&mut self, slot: usize, rounds: u32) -> bool {
        const MOST: [u32; 4] = [0, 180, 42, 30];
        match &mut self.reserve[slot] {
            Some(there) if *there < MOST[slot] => {
                *there = (*there + rounds).min(MOST[slot]);
                true
            }
            _ => false,
        }
    }

    /// Changes to what is in this slot.
    pub fn take_up(&mut self, slot: usize) {
        self.doing = Doing::Stow(0.0, slot);
    }

    pub fn spec<'a>(&self, tuning: &'a Tuning) -> Option<&'a GunSpec> {
        tuning.guns.get(self.held)
    }

    /// How much smaller the piece of the world is that one sees: 1, or
    /// less through the sights.
    pub fn zoom(&self, tuning: &Tuning) -> f32 {
        let Some(spec) = self.spec(tuning) else { return 1.0 };
        let t = self.aimed;
        // A scope is either before the eye or not.
        let t = if spec.scope { if t > 0.92 { 1.0 } else { t * 0.12 } } else { t * t * (3.0 - 2.0 * t) };
        1.0 / (1.0 + (spec.zoom - 1.0) * t)
    }

    /// Looking through a scope.
    pub fn scoped(&self, tuning: &Tuning) -> bool {
        self.aimed > 0.92 && self.spec(tuning).is_some_and(|s| s.scope)
    }

    pub fn busy(&self) -> bool {
        self.doing != Doing::Ready
    }
}

/// Somebody fired: for light, smoke, sound and the gun's jolt.
#[derive(Message, Clone, Debug)]
pub struct Fired {
    pub by: Entity,
    pub gun: usize,
    pub from: Vec3,
    pub dir: Vec3,
}

/// Triggers are pulled in here.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shooting;

pub struct GunsPlugin;

impl Plugin for GunsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Fired>().add_systems(FixedUpdate, (handle, throw).chain().after(Walking).in_set(Shooting)).add_systems(Update, recoil);
    }
}

fn handle(
    time: Res<Time>,
    tuning: Res<Tuning>,
    gravity: Res<Gravity>,
    mut players: Query<(Entity, &mut Player, &Intent, &Walker, &Transform, &mut Arsenal, &Lifter)>,
    mut bullets: ResMut<Bullets>,
    mut fired: MessageWriter<Fired>,
    mut noises: MessageWriter<Noise>,
    mut plays: MessageWriter<Play>,
    mut dice: Local<Dice>,
) {
    let dt = time.delta_secs();
    for (entity, mut player, intent, walker, transform, mut arsenal, lifter) in &mut players {
        let arsenal = &mut *arsenal;
        arsenal.cool = (arsenal.cool - dt).max(-dt);
        arsenal.heat *= (-6.0 * dt).exp();
        if player.dead.is_some() {
            arsenal.aimed = 0.0;
            continue;
        }

        // Another gun.
        let next = intent.choose.filter(|slot| arsenal.has[*slot]).or_else(|| {
            // On to the next slot that is not empty.
            let on = |k: i32| (arsenal.held as i32 + intent.cycle + k * intent.cycle.signum()).rem_euclid(SLOTS as i32) as usize;
            (intent.cycle != 0).then(|| (0..SLOTS as i32).map(on).find(|slot| arsenal.has[*slot])).flatten()
        });
        if let Some(next) = next {
            let already = match arsenal.doing {
                Doing::Stow(_, to) => to,
                _ => arsenal.held,
            };
            if next != already {
                // Halfway up it goes down from halfway.
                let t = match arsenal.doing {
                    Doing::Draw(t) => STOW * (1.0 - t / DRAW),
                    Doing::Stow(t, _) => t,
                    _ => 0.0,
                };
                arsenal.doing = Doing::Stow(t, next);
            }
        }

        let Some(spec) = tuning.guns.get(arsenal.held) else {
            // The lifter has no magazine; what it does is in `lift`.
            arsenal.aimed = 0.0;
            arsenal.scatter = 0.0;
            step(arsenal, dt, &mut plays);
            continue;
        };
        let held = arsenal.held;
        let full = spec.magazine + (!spec.by_shell) as u32;

        // Runners and people with a crate in their arms don't aim.
        let speed = walker.velocity.with_y(0.0).length();
        let running = intent.run && speed > tuning.walk.pace * 1.15;
        let free = lifter.carries().is_none();
        let aims = intent.aim && free && !running && matches!(arsenal.doing, Doing::Ready | Doing::Reload(..)) && !(spec.scope && (arsenal.cool > 0.25 || arsenal.busy()));
        arsenal.aimed = (arsenal.aimed + if aims { dt } else { -1.3 * dt } / spec.aim_time.max(0.01)).clamp(0.0, 1.0);

        let steady = arsenal.aimed;
        arsenal.scatter = spec.hip + (spec.aimed - spec.hip) * steady + arsenal.heat * (1.0 - 0.55 * steady) + (1.0 - 0.75 * steady) * (0.28 * speed + if walker.grounded { 0.0 } else { 2.5 }) - if walker.crouched() > 0.5 { 0.25 * (spec.hip - spec.aimed) * (1.0 - steady) } else { 0.0 };

        // The trigger.
        let wants = free && !running && if spec.automatic { intent.trigger || intent.pulled } else { intent.pulled };
        // One shell more can wait when somebody comes round the corner.
        if wants && spec.by_shell && arsenal.loaded[held] > 0 && matches!(arsenal.doing, Doing::Reload(..)) {
            arsenal.doing = Doing::Ready;
            arsenal.cool = arsenal.cool.max(0.12);
        }
        if wants && arsenal.doing == Doing::Ready && arsenal.cool <= 0.0 {
            if arsenal.loaded[held] == 0 {
                if intent.pulled || !arsenal.dry {
                    plays.write(Play::here(Sound::Click).gain(0.5));
                }
                arsenal.dry = true;
            } else {
                arsenal.dry = false;
                arsenal.loaded[held] -= 1;
                arsenal.shots += 1;
                // What was left of the step counts, so the rate is right on
                // average.
                arsenal.cool += spec.interval();
                let from = player.eye(walker, transform.translation);
                let aim = player.aim();
                let tracer = spec.pellets > 1 || spec.manual() || arsenal.shots.is_multiple_of(3);
                spec.shoot(&mut bullets, &mut dice, entity, from, aim, arsenal.scatter, -gravity.0.y, tracer);
                arsenal.heat = (arsenal.heat + spec.bloom).min(6.0 * spec.bloom);
                let braced = (1.0 - 0.25 * steady) * (1.0 - 0.2 * walker.crouched());
                // Most of it up, some of it to whichever side.
                player.climb += Vec2::new(dice.pm() * spec.sway, spec.climb * (0.85 + 0.3 * dice.unit())) * braced * CLIMB.to_radians();
                fired.write(Fired { by: entity, gun: held, from, dir: aim * Vec3::NEG_Z });
                plays.write(Play::here(Sound::Shot(held)));
                noises.write(Noise { at: from, reach: 90.0 });
                if spec.manual() {
                    plays.write(Play::here(Sound::Rack(held)).gain(0.55).after(0.28));
                }
            }
        }

        // A new magazine: when asked for, or when there is nothing left.
        let empty = arsenal.loaded[held] == 0;
        let asked = intent.reload || (empty && (intent.pulled || intent.trigger));
        if asked && arsenal.doing == Doing::Ready && arsenal.loaded[held] < full && arsenal.reserve[held] != Some(0) && arsenal.cool <= 0.15 {
            arsenal.doing = Doing::Reload(0.0, if empty { spec.reload_empty } else { spec.reload });
        }
        step(arsenal, dt, &mut plays);
        if let Doing::Reload(t, total) = arsenal.doing
            && t >= total
        {
            // One in the chamber stays there.
            let to = if spec.by_shell { arsenal.loaded[held] + 1 } else { spec.magazine + (arsenal.loaded[held] > 0) as u32 };
            let more = to.saturating_sub(arsenal.loaded[held]).min(arsenal.reserve[held].unwrap_or(u32::MAX));
            arsenal.loaded[held] += more;
            arsenal.reserve[held] = arsenal.reserve[held].map(|r| r - more);
            if spec.by_shell {
                arsenal.doing = if arsenal.loaded[held] < full && arsenal.reserve[held] != Some(0) { Doing::Reload(0.0, spec.reload) } else { Doing::Ready };
            } else {
                arsenal.doing = Doing::Ready;
            }
        }
    }
}

/// How fast a shot throws the aim up, 1/s: all of it within a few frames.
const CLIMB: f32 = 34.0;

/// Goes on with whatever the hands are doing, and what one hears of it.
fn step(arsenal: &mut Arsenal, dt: f32, plays: &mut MessageWriter<Play>) {
    let passes = |t: f32, at: f32| t < at && t + dt >= at;
    match &mut arsenal.doing {
        Doing::Ready => {}
        Doing::Draw(t) => {
            if passes(*t, 0.08) || *t == 0.0 {
                plays.write(Play::here(Sound::Rustle).gain(0.35));
            }
            *t += dt;
            if *t >= DRAW {
                arsenal.doing = Doing::Ready;
            }
        }
        Doing::Stow(t, next) => {
            *t += dt;
            if *t >= STOW {
                arsenal.held = *next;
                arsenal.cool = 0.0;
                arsenal.heat = 0.0;
                arsenal.aimed = 0.0;
                arsenal.doing = Doing::Draw(0.0);
            }
        }
        Doing::Reload(t, total) => {
            let share = *t / *total;
            let ahead = (*t + dt) / *total;
            let passes = |at: f32| share < at && ahead >= at;
            if arsenal.held == SHOTGUN {
                if passes(0.62) {
                    plays.write(Play::here(Sound::Shell).gain(0.5));
                }
            } else {
                if passes(0.16) {
                    plays.write(Play::here(Sound::MagazineOut).gain(0.5));
                }
                if passes(0.60) {
                    plays.write(Play::here(Sound::MagazineIn).gain(0.6));
                }
                if arsenal.loaded[arsenal.held] == 0 && passes(0.84) {
                    plays.write(Play::here(Sound::Rack(arsenal.held)).gain(0.6));
                }
            }
            *t += dt;
        }
    }
}

/// A hand grenade, thrown the way one looks and a little up.
fn throw(mut commands: Commands, time: Res<Time>, mut players: Query<(Entity, &Player, &Intent, &Walker, &Transform, &mut Arsenal)>, mut plays: MessageWriter<Play>) {
    for (entity, player, intent, walker, transform, mut arsenal) in &mut players {
        arsenal.arm = (arsenal.arm - time.delta_secs()).max(0.0);
        if intent.grenade && arsenal.arm <= 0.0 && player.dead.is_none() && arsenal.grenades != Some(0) {
            arsenal.grenades = arsenal.grenades.map(|g| g - 1);
            arsenal.arm = 0.9;
            let aim = player.aim();
            let from = player.eye(walker, transform.translation) + aim * Vec3::new(-0.22, -0.12, -0.45);
            let velocity = aim * Vec3::new(0.0, 3.2, -14.5) + walker.velocity;
            props::throw_grenade(&mut commands, from, velocity, entity);
            plays.write(Play::here(Sound::Rustle).gain(0.6));
        }
    }
}

/// The aim climbs with each shot and comes back by itself.
fn recoil(time: Res<Time>, tuning: Res<Tuning>, mut players: Query<(&mut Player, &Arsenal)>) {
    let dt = time.delta_secs();
    for (mut player, arsenal) in &mut players {
        let climb = player.climb;
        // The exact way for however long the frame was.
        player.kick += climb * (1.0 - (-CLIMB * dt).exp()) / CLIMB;
        player.climb = climb * (-CLIMB * dt).exp();
        let settle = arsenal.spec(&tuning).map_or(6.0, |s| s.settle) * if arsenal.cool > 0.0 { 0.35 } else { 1.0 };
        player.kick *= (-settle * dt).exp();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guns_are_as_strong_as_the_tables_say() {
        let [pistol, carbine, shotgun, rifle] = GunSpec::all().map(|g| g.energy() * g.pellets as f32);
        assert!((480.0..600.0).contains(&pistol), "{pistol} J");
        assert!((1400.0..1800.0).contains(&carbine), "{carbine} J");
        assert!((2000.0..2600.0).contains(&shotgun), "{shotgun} J");
        assert!((3000.0..3600.0).contains(&rifle), "{rifle} J");
    }
}
