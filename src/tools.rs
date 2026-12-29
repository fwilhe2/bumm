//! For looking at the game without sitting at the window, and dice.
//!
//! - `BUMM_SHOT=out.png` saves a picture and quits; `BUMM_SHOT_AT=3,8.5`:
//!   when, in the game's own seconds (then out.png, out-2.png and so on).
//! - `BUMM_POSE=x,y,z,yaw,pitch` puts the camera there, away from the
//!   player; `BUMM_START=x,z,yaw,pitch` the player; `BUMM_LEVEL=1` starts
//!   in that level, 0 in the yard, `BUMM_LEVEL=my.ron` in that file's.
//! - `BUMM_WATCH=n,far,turn,up` keeps the camera on the nth opponent, so far
//!   from them, m, turned round them, rad, and so high, m; also when they
//!   have fallen. Several of these, with `;` between them, are for one
//!   picture each; n below 0 is whoever throws a grenade. No gun and no numbers are in the way then.
//! - `BUMM_HIT=2:20,4:500` hurts that opponent, or the first: when, how much.
//! - `BUMM_KEYS=1+2:KeyW,3:Mouse1,4:Digit3` presses keys by itself: from
//!   which second on, for how long, which.
//! - `BUMM_STEP=0.033`: with a picture ahead, every frame takes this long,
//!   however long it really took: for looking at movements.
//! - `BUMM_BENCH=10` prints frame times over that many seconds and quits.
//! - `BUMM_SIZE=1920x1080`, `BUMM_QUALITY=low|medium|high`,
//!   `BUMM_MOOD=afternoon|sunset|overcast|night`, `BUMM_SOUND=off`.
//!
//! - `BUMM_PEOPLE=clay` leaves the opponents without real bodies. With them,
//!   pictures and measuring wait until all are made.
//! - `BUMM_PICTURES=dir`: where the photo mode puts its pictures.
//!
//! Such runs drop what real hands do meanwhile, are silent, and
//! neither use nor change what is kept in `saves/`.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use bevy::{
    ecs::message::Messages,
    input::{InputSystems, keyboard::KeyboardInput, mouse::{MouseButtonInput, MouseMotion, MouseWheel}},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::{TimeSystems, TimeUpdateStrategy},
};

use crate::{
    foes::{Corpse, Foe},
    harm::{How, Hurt},
    viewmodel::Hands,
};

/// Chance, the same every run.
#[derive(Clone, Debug)]
pub struct Dice(u32);

impl Default for Dice {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(747_796_405) | 1)
    }

    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        // xorshift32
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    /// −1 to 1.
    pub fn pm(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// Anywhere in a disc of radius 1.
    pub fn disc(&mut self) -> Vec2 {
        let (sin, cos) = (self.unit() * std::f32::consts::TAU).sin_cos();
        Vec2::new(cos, sin) * self.unit().sqrt()
    }

    /// Anywhere in a ball of radius 1.
    pub fn ball(&mut self) -> Vec3 {
        loop {
            let p = Vec3::new(self.pm(), self.pm(), self.pm());
            if p.length_squared() <= 1.0 {
                return p;
            }
        }
    }
}

pub fn floats<const N: usize>(name: &str) -> Option<[f32; N]> {
    numbers(&std::env::var(name).ok()?)
}

fn numbers<const N: usize>(text: &str) -> Option<[f32; N]> {
    let numbers: Option<Vec<f32>> = text.split([',', 'x']).map(|n| n.trim().parse().ok()).collect();
    numbers?.try_into().ok()
}

/// A run that goes by itself.
pub fn scripted() -> bool {
    ["BUMM_SHOT", "BUMM_KEYS", "BUMM_BENCH"].into_iter().any(|v| std::env::var_os(v).is_some())
}

/// A run for pictures or for measuring.
pub fn watched() -> bool {
    ["BUMM_SHOT", "BUMM_BENCH"].into_iter().any(|v| std::env::var_os(v).is_some())
}

pub struct ToolsPlugin;

impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        if scripted() {
            app.add_systems(PreUpdate, hands_off.before(InputSystems));
        }
        if let Ok(script) = std::env::var("BUMM_KEYS") {
            app.insert_resource(Script(parse(&script))).add_systems(PreUpdate, press.after(InputSystems));
        }
        if let Ok(path) = std::env::var("BUMM_SHOT") {
            let at = std::env::var("BUMM_SHOT_AT").unwrap_or("3".into()).split(',').filter_map(|s| s.trim().parse().ok()).collect();
            app.insert_resource(Shots { path, at, taken: 0 }).add_systems(Update, shoot);
            if let Some([step]) = floats::<1>("BUMM_STEP") {
                app.add_systems(First, (move |time: Res<Time<Virtual>>, shots: Res<Shots>, mut how: ResMut<TimeUpdateStrategy>| {
                    // Until shortly before the first one it may hurry.
                    let soon = shots.at.first().is_none_or(|at| time.elapsed_secs() > at - 0.4);
                    *how = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(if soon { step } else { 0.24 }));
                }).before(TimeSystems));
            }
        }
        let views: Vec<[f32; 4]> = std::env::var("BUMM_WATCH").unwrap_or_default().split(';').filter_map(numbers).collect();
        let first = views.first().map_or(0, |v| v[0] as usize);
        if !views.is_empty() {
            let mut last: HashMap<usize, (Vec3, f32)> = HashMap::new();
            let mut who: Vec<Entity> = Vec::new();
            let (mut view, mut thrower) = (0, 0);
            app.add_systems(
                PostUpdate,
                (move |shots: Option<Res<Shots>>, foes: Query<(Entity, &Foe, &Transform), Without<Camera3d>>, corpses: Query<&Transform, (With<Corpse>, Without<Camera3d>)>, mut eyes: Query<&mut Transform, With<Camera3d>>, mut away: Query<&mut Visibility, Or<(With<Hands>, (With<Node>, Without<ChildOf>))>>| {
                    away.iter_mut().for_each(|mut a| *a = Visibility::Hidden);
                    if who.is_empty() {
                        who = foes.iter().map(|f| f.0).collect();
                        who.sort();
                    }
                    // A picture shows this frame: the next view is for after it.
                    let [which, far, turn, up] = views[view.min(views.len() - 1)];
                    view = shots.map_or(0, |s| s.taken);
                    if which < 0.0
                        && let Some(k) = who.iter().position(|w| foes.get(*w).is_ok_and(|f| f.1.toss > 0.0))
                    {
                        thrower = k;
                    }
                    let which = if which < 0.0 { thrower } else { which as usize };
                    if let Some((_, foe, at)) = who.get(which).and_then(|w| foes.get(*w).ok()) {
                        let yaw = last.get(&which).map_or(foe.yaw, |l| l.1);
                        // From one side while it films, but not behind each new picture.
                        let yaw = if views.len() > 1 { foe.yaw } else { yaw };
                        last.insert(which, (at.translation.with_y(at.translation.y - 0.9), yaw));
                    } else if let Some(l) = last.get_mut(&which)
                        && let Some(at) = corpses.iter().map(|c| c.translation.with_y(0.0)).min_by(|a, b| a.distance(l.0).total_cmp(&b.distance(l.0)))
                    {
                        l.0 += (at - l.0).with_y(0.0);
                    }
                    let (Some((at, yaw)), Ok(mut eye)) = (last.get(&which).copied(), eyes.single_mut()) else { return };
                    let from = at + Quat::from_rotation_y(yaw + turn) * Vec3::new(0.0, 0.0, -far) + Vec3::Y * up;
                    *eye = Transform::from_translation(from).looking_at(at + Vec3::Y * (0.95 + (up - 1.3).clamp(-0.2, 0.6) * (1.0 / far.max(0.5)).min(1.0)), Vec3::Y);
                })
                .after(crate::player::Following)
                .before(bevy::transform::TransformSystems::Propagate),
            );
        }
        if let Ok(hits) = std::env::var("BUMM_HIT") {
            let mut hits: Vec<(f32, f32)> = hits.split(',').filter_map(|h| h.split_once(':')).filter_map(|(at, much)| Some((at.trim().parse().ok()?, much.trim().parse().ok()?))).collect();
            let mut who: Option<Entity> = None;
            app.add_systems(Update, move |time: Res<Time<Virtual>>, foes: Query<(Entity, &Foe, &Transform)>, mut hurts: MessageWriter<Hurt>| {
                who = who.or_else(|| {
                    let mut all: Vec<Entity> = foes.iter().map(|f| f.0).collect();
                    all.sort();
                    all.get(first).copied()
                });
                let Some((body, foe, at)) = who.and_then(|w| foes.get(w).ok()) else { return };
                while hits.first().is_some_and(|h| time.elapsed_secs() >= h.0) {
                    let push = Quat::from_rotation_y(foe.yaw) * Vec3::new(1.0, 0.0, 3.0);
                    hurts.write(Hurt { body, part: body, amount: hits.remove(0).1, push, at: at.translation + Vec3::Y * 0.4, by: None, how: How::Bullet });
                }
            });
        }
        if let Some([seconds]) = floats::<1>("BUMM_BENCH") {
            app.insert_resource(Bench { seconds, frames: Vec::new(), busy: Vec::new(), began: Instant::now(), steps: 0, stepped: 0.0, step: Instant::now() })
                .add_systems(First, |mut b: ResMut<Bench>| b.began = Instant::now())
                .add_systems(FixedFirst, |mut b: ResMut<Bench>| {
                    b.steps += 1;
                    b.step = Instant::now();
                })
                .add_systems(FixedLast, |mut b: ResMut<Bench>| b.stepped += b.step.elapsed().as_secs_f32())
                .add_systems(Last, bench);
        }
    }
}

fn hands_off(mut keys: ResMut<Messages<KeyboardInput>>, mut buttons: ResMut<Messages<MouseButtonInput>>, mut motion: ResMut<Messages<MouseMotion>>, mut wheel: ResMut<Messages<MouseWheel>>) {
    keys.clear();
    buttons.clear();
    motion.clear();
    wheel.clear();
}

#[derive(Clone, Copy)]
enum Press {
    Key(KeyCode),
    Mouse(MouseButton),
}

/// When, for how long, what, and whether it is waiting, down or done.
#[derive(Resource)]
pub struct Script(Vec<(f32, f32, Press, u8)>);

fn parse(script: &str) -> Vec<(f32, f32, Press, u8)> {
    use KeyCode::*;
    let all = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyO, KeyQ, KeyR, KeyS, KeyT, KeyV, KeyW, KeyX, KeyZ, Digit1, Digit2, Digit3, Digit4, Digit5, F1, F3, F5, Space, Enter, Tab, ControlLeft, ShiftLeft, ShiftRight, ArrowUp,
        ArrowDown, ArrowLeft, ArrowRight,
    ];
    script
        .split(',')
        .filter_map(|item| {
            let (when, name) = item.trim().split_once(':')?;
            let (at, hold) = when.split_once('+').unwrap_or((when, "0.05"));
            let press = match name {
                "Mouse1" => Press::Mouse(MouseButton::Left),
                "Mouse2" => Press::Mouse(MouseButton::Right),
                _ => match all.iter().find(|k| format!("{k:?}") == name) {
                    Some(key) => Press::Key(*key),
                    None => {
                        eprintln!("BUMM_KEYS: no key {name}");
                        return None;
                    }
                },
            };
            Some((at.parse().ok()?, hold.parse().ok()?, press, 0))
        })
        .collect()
}

pub fn press(time: Res<Time<Virtual>>, script: Option<ResMut<Script>>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>) {
    let Some(mut script) = script else { return };
    let t = time.elapsed_secs();
    for (at, hold, press, state) in &mut script.0 {
        let down = match *state {
            0 if t >= *at => true,
            1 if t >= *at + *hold => false,
            _ => continue,
        };
        *state += 1;
        match (*press, down) {
            (Press::Key(k), true) => keys.press(k),
            (Press::Key(k), false) => keys.release(k),
            (Press::Mouse(b), true) => mouse.press(b),
            (Press::Mouse(b), false) => mouse.release(b),
        }
    }
}

#[derive(Resource)]
struct Shots {
    path: String,
    at: Vec<f32>,
    taken: usize,
}

impl Shots {
    fn file(&self, k: usize) -> String {
        if k == 0 { self.path.clone() } else { self.path.replace(".png", &format!("-{}.png", k + 1)) }
    }
}

fn shoot(mut commands: Commands, time: Res<Time<Virtual>>, mut shots: ResMut<Shots>, mut exit: MessageWriter<AppExit>, mut done: Local<u32>) {
    let t = time.elapsed_secs();
    if shots.at.get(shots.taken).is_some_and(|at| t >= *at) {
        let path = shots.file(shots.taken);
        shots.taken += 1;
        // An old one would look as if this one were done.
        let _ = std::fs::remove_file(&path);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    // They are written by threads that may have other things to do.
    if shots.taken == shots.at.len() {
        *done += 1;
        let written = (0..shots.taken).all(|k| std::fs::metadata(shots.file(k)).is_ok_and(|f| f.len() > 0));
        if written && *done > 30 {
            exit.write(AppExit::Success);
        } else if *done > 3000 {
            error!("BUMM_SHOT: the pictures were not written");
            exit.write(AppExit::error());
        }
    }
}

#[derive(Resource)]
struct Bench {
    seconds: f32,
    frames: Vec<f32>,
    busy: Vec<f32>,
    began: Instant,
    steps: u32,
    stepped: f32,
    step: Instant,
}

fn bench(time: Res<Time<Real>>, game: Res<Time<Virtual>>, mut bench: ResMut<Bench>, mut exit: MessageWriter<AppExit>) {
    if game.elapsed_secs() < 2.0 {
        (bench.steps, bench.stepped) = (0, 0.0);
        return;
    }
    let busy = bench.began.elapsed().as_secs_f32() * 1000.0;
    bench.busy.push(busy);
    bench.frames.push(time.delta_secs() * 1000.0);
    if bench.frames.iter().sum::<f32>() > bench.seconds * 1000.0 {
        let sorted = |v: &mut Vec<f32>| {
            v.sort_by(f32::total_cmp);
            let at = |q: f32| v[((v.len() - 1) as f32 * q) as usize];
            (at(0.5), at(0.95), at(1.0))
        };
        let frames = bench.frames.len();
        let (median, most, worst) = sorted(&mut bench.frames);
        let (busy, busy_most, _) = sorted(&mut bench.busy);
        println!(
            "bench: {frames} frames, median {median:.1} ms, 95 % {most:.1} ms, worst {worst:.1} ms; update median {busy:.1} ms, 95 % {busy_most:.1} ms; a physics step {:.2} ms",
            bench.stepped * 1000.0 / bench.steps.max(1) as f32
        );
        exit.write(AppExit::Success);
    }
}
