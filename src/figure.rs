//! What the opponents look like and how they hold themselves: clothes, a
//! vest full of pouches, helmet and goggles, sculpted once (see `sculpt`)
//! and shared by all of them; and [`pose`], which says where each part is
//! while they walk, aim, reload or flinch. `foes` decides what they do.
//! Where there are real bodies (see `people`), of all this they only wear
//! the [`gear`], and hold the gun as [`arms`] says.
//! They face −z.

use std::{
    f32::consts::{PI, TAU},
    sync::{Arc, LazyLock},
};

use bevy::prelude::*;

use crate::{
    armoury,
    guns::CARBINE,
    look::{Drawn, Faraway, Finish, Model},
    sculpt::Clay,
    shapes::{Shape, srgb},
};

/// All parts hang down from the joint they turn in, elbows behind and knees
/// before.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// Its middle is between the hips.
    Pelvis,
    Chest,
    Head,
    Upper,
    Fore,
    /// In the frames of [`armoury::glove`] and [`armoury::cradle`].
    RightHand,
    LeftHand,
    /// Left and right are not the same: one has a holster.
    Thigh(bool),
    Shin,
    Boot,
    Gun,
    Magazine,
}

/// A soldier, part by part, in the order of a [`Pose`]: right side first.
pub const BODY: [Part; 17] = [
    Part::Pelvis,
    Part::Chest,
    Part::Head,
    Part::Upper,
    Part::Fore,
    Part::RightHand,
    Part::Upper,
    Part::Fore,
    Part::LeftHand,
    Part::Thigh(true),
    Part::Shin,
    Part::Boot,
    Part::Thigh(false),
    Part::Shin,
    Part::Boot,
    Part::Gun,
    Part::Magazine,
];
pub const PELVIS: usize = 0;
pub const CHEST: usize = 1;
pub const HEAD: usize = 2;
/// The first of three: upper arm, forearm, hand; thigh, shin, boot.
pub const ARMS: [usize; 2] = [3, 6];
pub const LEGS: [usize; 2] = [9, 12];
pub const GUN: usize = 15;
pub const MAGAZINE: usize = 16;

/// Where every part is, seen from between the feet: y is up from the
/// ground.
pub type Pose = [Transform; BODY.len()];

/// m: the thigh, the shin, the ankle over the ground, the arm's halves.
pub const THIGH: f32 = 0.42;
pub const SHIN: f32 = 0.38;
const ANKLE: f32 = 0.08;
pub const UPPER: f32 = 0.30;
pub const FORE: f32 = 0.28;
/// Half as far as the hips are apart; the chest over them, the head over
/// the chest; the shoulders.
const HIPS: f32 = 0.092;
const WAIST: f32 = 0.31;
const NECK: Vec3 = Vec3::new(0.0, 0.32, 0.0);
pub const SHOULDER: Vec3 = Vec3::new(0.200, 0.190, 0.010);
/// How high the hips are, standing and with a knee on the ground.
const STANDING: f32 = 0.862;
const KNEELING: f32 = 0.47;

/// What somebody is doing, for [`pose`]. Angles are in rad.
#[derive(Clone, Copy, Debug, Default)]
pub struct Act {
    /// The way they go, as the body sees it: right and ahead, m/s.
    pub way: Vec2,
    /// Where in a stride they are, in strides.
    pub phase: f32,
    /// 0 standing still, 1 walking.
    pub go: f32,
    /// 0 upright, 1 down on a knee.
    pub low: f32,
    /// Where the hips point, away from where the chest does; left is
    /// positive.
    pub hips: f32,
    /// How far up they aim.
    pub pitch: f32,
    /// 0 with the gun held low, 1 with it at the shoulder.
    pub raised: f32,
    /// Where the head is turned: left, up.
    pub look: Vec2,
    /// From 0 to 1 through a change of magazines.
    pub reload: Option<f32>,
    /// The same through the throw of a grenade.
    pub toss: Option<f32>,
    /// Thrown back by a shot, 0 to 1.
    pub kick: f32,
    /// Thrown about by a hit: forward, and over to the left.
    pub flinch: Vec2,
    /// For breathing, s.
    pub time: f32,
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Up and down again.
fn bump(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1.0 - smooth(c, d, t))
}

/// How far one gets with two steps, m, and for how much of that time each
/// foot is on the ground.
pub fn stride(speed: f32, low: f32) -> (f32, f32) {
    let long = (0.62 + 0.42 * speed).min(2.6) * (1.0 - 0.25 * low);
    (long, 0.64 - 0.27 * smooth(1.4, 3.4, speed))
}

/// Where an ankle is over a stride, along the way gone and up, and how far
/// the toes point down. While a foot is on the ground it goes back exactly
/// as fast as the body goes on: it stays where it is.
fn gait(at: f32, speed: f32, ahead: f32, low: f32) -> (f32, f32, f32) {
    /// The ball of the foot from the ankle, forward and down.
    const BALL: Vec2 = Vec2::new(0.12, 0.07);
    let (long, down) = stride(speed, low);
    let travel = long * down;
    let front = travel * 0.44;
    let ahead = ahead.max(0.0);
    // Rolling off over the ball, the ankle rises and comes along.
    let roll = |r: f32| {
        let (sin, cos) = r.sin_cos();
        Vec2::new(BALL.x * (1.0 - cos) + BALL.y * sin, BALL.x * sin - BALL.y * (1.0 - cos))
    };
    let last = (0.35 + 0.22 * speed).min(1.0) * ahead * (1.0 - 0.5 * low);
    let heel = -0.26 * ahead;
    if at < down {
        let t = at / down;
        let r = last * smooth(0.55, 1.0, t);
        let off = roll(r);
        (front - travel * t + off.x, ANKLE + off.y, r + heel * (1.0 - smooth(0.0, 0.2, t)))
    } else {
        let t = (at - down) / (1.0 - down);
        let off = roll(last);
        let along = (front - travel + off.x).lerp(front, smooth(0.0, 1.0, t));
        let lift = (0.05 + 0.055 * speed).min(0.24) * (PI * t.powf(0.75)).sin();
        (along, ANKLE + lift + off.y * (1.0 - t).powi(2), last.lerp(heel, smooth(0.1, 0.8, t)))
    }
}

/// The joint between two bones that go from one point to another, bent
/// toward `out`.
pub fn joint(from: Vec3, to: Vec3, upper: f32, lower: f32, out: Vec3) -> Vec3 {
    let way = to - from;
    let far = way.length().clamp((upper - lower).abs() + 0.01, (upper + lower) * 0.999);
    let along = way.normalize_or(Vec3::NEG_Y);
    let a = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let out = (out - along * out.dot(along)).normalize_or(along.any_orthonormal_vector());
    from + along * a + out * (upper * upper - a * a).max(0.0).sqrt()
}

/// A part that hangs from one point toward another, its front that way.
pub fn hung(from: Vec3, to: Vec3, front: Vec3) -> Transform {
    let y = (from - to).normalize_or(Vec3::Y);
    let z = -(front - y * front.dot(y)).normalize_or(y.any_orthonormal_vector());
    Transform::from_translation(from).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
}

fn blend(a: Transform, b: Transform, t: f32) -> Transform {
    Transform::from_translation(a.translation.lerp(b.translation, t)).with_rotation(a.rotation.slerp(b.rotation, t))
}

/// The left hand under the carbine's fore-end, close before the magazine.
fn fore() -> Transform {
    let mut at = armoury::build(CARBINE).fore;
    at.translation.z = -0.215;
    at
}

/// Where the carbine is while they aim: its butt at the shoulder.
fn shouldered(chest: Transform, pitch: f32, kick: f32) -> Transform {
    let pocket = chest.transform_point(Vec3::new(0.105, 0.235, -0.050));
    let turn = Quat::from_rotation_x(pitch + 0.035 * kick);
    Transform::from_translation(pocket - turn * Vec3::new(0.0, 0.015, 0.250 - 0.022 * kick)).with_rotation(turn)
}

/// Where bullets leave the gun, from between the feet, for somebody who
/// aims this far up.
pub fn muzzle(low: f32, pitch: f32) -> Vec3 {
    let act = Act { low, pitch, raised: 1.0, ..default() };
    let (_, chest) = trunk(&act, hips(&act));
    shouldered(chest, pitch, 0.0).transform_point(armoury::build(CARBINE).muzzle)
}

/// How high the hips are, before legs that do not reach pull them down.
fn hips(act: &Act) -> f32 {
    let (_, down) = stride(act.way.length(), act.low);
    let runs = smooth(1.8, 3.0, act.way.length());
    // Walking one is highest over the foot, running between the steps.
    let bob = (2.0 * TAU * (act.phase - down / 2.0)).cos() * 0.014f32.lerp(-0.030, runs) * act.go;
    let low = KNEELING.lerp(0.62, act.go);
    // Knees give a little in walking, and behind the gun.
    let soft = 0.027 * act.go.max(0.7 * act.raised) + 0.03 * runs * act.go;
    STANDING.lerp(low, act.low) + bob - soft * (1.0 - act.low)
}

/// The pelvis, and the chest over it.
fn trunk(act: &Act, high: f32) -> (Transform, Transform) {
    let swing = (TAU * (act.phase - 0.3)).cos() * act.go;
    let pelvis = Transform::from_xyz(0.016 * swing, high, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, act.hips - 0.09 * (TAU * act.phase).cos() * act.go, -0.04 * act.go - 0.10 * act.low, 0.025 * swing));
    // Into the way gone, more so in a hurry; and behind the gun.
    let lean = -0.05 - 0.045 * act.way.y.clamp(-1.0, 4.0) * act.go - 0.09 * act.low - 0.05 * act.raised + 0.30 * act.pitch - act.flinch.x + 0.02 * act.kick;
    let aside = -0.02 * act.way.x * act.go + act.flinch.y;
    // The shoulders go against the hips; aiming, they are held still.
    let twist = 0.10 * (TAU * act.phase).cos() * act.go * (1.0 - 0.8 * act.raised) + 0.35 * act.hips * (1.0 - act.raised);
    let turn = Quat::from_euler(EulerRot::YXZ, twist, lean, aside);
    let breath = (act.time * 1.9).sin() * 0.0035;
    (pelvis, Transform::from_translation(pelvis.translation + turn * Vec3::Y * (WAIST + breath)).with_rotation(turn))
}

/// Everything in its place.
pub fn pose(act: &Act) -> Pose {
    let speed = act.way.length();
    let side = [1.0f32, -1.0];

    // The feet first: they say how high the hips can be.
    let around = Quat::from_rotation_y(act.hips);
    let way = act.way.normalize_or(Vec2::Y);
    // The way gone as the hips see it.
    let way3 = around.inverse() * Vec3::new(way.x, 0.0, -way.y);
    let mut high = hips(act);
    let feet = side.map(|s| {
        let at = (act.phase + if s > 0.0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        let (along, up, toes) = gait(at, speed, -way3.z, act.low);
        // Hardly moving, they step where they stand: to turn.
        let walks = way3 * along * smooth(0.0, 0.3, speed) + Vec3::new(HIPS * s * 0.85, up, 0.0);
        // Still, the left foot is before the other, or the right knee on
        // the ground.
        let stands = Vec3::new(0.140 * s, ANKLE, (0.05 + 0.06 * act.raised) * s);
        let kneels = if s > 0.0 { Vec3::new(0.11, 0.125, 0.36) } else { Vec3::new(-0.13, ANKLE, -0.24) };
        let rest = stands.lerp(kneels, act.low);
        let (toes, out) = ((1.15 * act.low * (s > 0.0) as i32 as f32).lerp(toes, act.go), (-0.22 * s).lerp(-0.07 * s, act.go));
        (around * rest.lerp(walks, act.go), toes, out)
    });
    for (s, (foot, ..)) in side.iter().zip(&feet) {
        let hip = around * Vec3::X * HIPS * s;
        let flat = (*foot - hip).with_y(0.0).length();
        high = high.min(foot.y + ((THIGH + SHIN - 0.006).powi(2) - flat * flat).max(0.04).sqrt());
    }

    let (pelvis, chest) = trunk(act, high);
    let mut pose = [Transform::IDENTITY; BODY.len()];
    pose[PELVIS] = pelvis;
    pose[CHEST] = chest;
    for (k, s) in side.into_iter().enumerate() {
        let (foot, toes, out) = feet[k];
        let hip = pelvis.transform_point(Vec3::X * HIPS * s);
        // The knee goes where the toes point; kneeling, down and forward.
        let front = around * Quat::from_rotation_y(out * 1.3) * Vec3::new(0.0, -0.4 * act.low, -1.0);
        let knee = joint(hip, foot, THIGH, SHIN, front);
        let leg = LEGS[k];
        pose[leg] = hung(hip, knee, front);
        pose[leg + 1] = hung(knee, foot, front);
        pose[leg + 2] = Transform::from_translation(foot).with_rotation(around * Quat::from_rotation_y(out) * Quat::from_rotation_x(-toes));
    }

    let arms = arms(act, chest);
    pose[GUN] = arms.gun;
    pose[MAGAZINE] = arms.magazine;
    for k in 0..2 {
        let shoulder = chest.transform_point(SHOULDER * Vec3::new(side[k], 1.0, 1.0));
        let (wrist, out) = (arms.wrists[k], arms.out[k]);
        let elbow = joint(shoulder, wrist, UPPER, FORE, out);
        let arm = ARMS[k];
        pose[arm] = hung(shoulder, elbow, -out);
        pose[arm + 1] = hung(elbow, wrist, -out);
        pose[arm + 2] = arms.hands[k];
    }

    // The head stays level, and goes down to the sight.
    let neck = chest.transform_point(NECK + Vec3::new(0.018, -0.020, -0.030) * arms.cheek);
    let turn = gaze(act, arms.cheek);
    pose[HEAD] = Transform::from_translation(neck + turn * Vec3::Y * 0.11).with_rotation(turn);
    pose
}

/// How the head is turned: where they look, over to the stock when that is at
/// the cheek.
pub fn gaze(act: &Act, cheek: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, act.look.x, act.look.y - 0.5 * act.flinch.x, -0.13 * cheek + 0.6 * act.flinch.y)
}

/// The gun and what holds it, right hand first.
pub struct Arms {
    pub gun: Transform,
    pub magazine: Transform,
    /// In the frames of [`armoury::glove`] and [`armoury::cradle`].
    pub hands: [Transform; 2],
    /// Where the forearms end, and which way the elbows go.
    pub wrists: [Vec3; 2],
    pub out: [Vec3; 2],
    /// How far the cheek is down on the stock, 0 to 1.
    pub cheek: f32,
}

/// What the arms do before this chest.
pub fn arms(act: &Act, chest: Transform) -> Arms {
    let gun_of = armoury::build(CARBINE);
    // At the shoulder, or before the belly, muzzle down.
    let step = (TAU * act.phase).sin() * act.go * (0.03 + 0.02 * act.way.length());
    let low = {
        let turn = chest.rotation * Quat::from_euler(EulerRot::YXZ, 0.62 + step, -0.62, 0.30);
        Transform::from_translation(chest.transform_point(Vec3::new(0.135, 0.060 + 0.2 * step.abs(), -0.215))).with_rotation(turn)
    };
    let mut raised = smooth(0.0, 1.0, act.raised);
    let reload = act.reload.unwrap_or(0.0);
    let tilt = bump(reload, 0.0, 0.14, 0.82, 1.0);
    // Throwing, the right hand keeps the gun and lets it sink.
    let toss = act.toss.unwrap_or(0.0);
    let throws = bump(toss, 0.0, 0.18, 0.80, 1.0);
    raised *= 1.0 - 0.45 * tilt - 0.65 * throws;
    let mut gun = blend(low, shouldered(chest, act.pitch, act.kick), raised);
    gun.rotation *= Quat::from_euler(EulerRot::YXZ, 0.15 * tilt, 0.42 * tilt, -0.35 * tilt);

    let right = gun * gun_of.grip;
    // The left hand lets go for a new magazine, from a pouch on the chest.
    let pivot = Transform::from_translation(gun_of.bones.iter().find(|b| b.0 == armoury::Bone::Magazine).map_or(Vec3::ZERO, |b| b.1));
    let grasp = armoury::grasp(CARBINE);
    let pouch = chest * Transform::from_xyz(-0.03, -0.10, -0.26).with_rotation(Quat::from_rotation_x(-0.5) * grasp.rotation);
    let mut left = gun * fore();
    let mut magazine = gun * pivot;
    if act.reload.is_some() {
        let away = bump(reload, 0.20, 0.38, 0.44, 0.64);
        let hand = blend(gun * grasp, pouch, away);
        left = blend(left, hand, bump(reload, 0.02, 0.16, 0.74, 0.92));
        if (0.18..0.66).contains(&reload) {
            magazine = hand * Transform::from_matrix(grasp.to_matrix().inverse() * pivot.to_matrix());
        }
    }
    if act.toss.is_some() {
        // From the belt, back past the ear, and over the top.
        let hand = |x: f32, y: f32, z: f32, up: f32| chest * Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_x(up) * grasp.rotation);
        let (belt, back, over) = (hand(-0.14, -0.06, -0.24, -0.4), hand(-0.33, 0.36, 0.06, 1.5), hand(-0.12, 0.40, -0.50, 0.2));
        let mut hand = blend(belt, back, smooth(0.18, 0.44, toss));
        hand = blend(hand, over, smooth(0.46, 0.60, toss));
        hand.translation += chest.rotation * Vec3::new(0.0, -0.45, 0.10) * smooth(0.62, 0.85, toss);
        left = blend(left, hand, throws);
    }
    Arms {
        gun,
        magazine,
        hands: [right, left],
        wrists: [right.transform_point(armoury::wrist(true, armoury::GRIP)), left.transform_point(armoury::cradle_wrist())],
        out: [chest.rotation * Vec3::new(0.75, -1.0, 0.25), chest.rotation * Vec3::new(-0.55, -1.0, -0.1)],
        cheek: raised * (1.0 - tilt),
    }
}

/// Every part that is sculpted, once.
const PARTS: [Part; 11] = [Part::Pelvis, Part::Chest, Part::Head, Part::Upper, Part::Fore, Part::RightHand, Part::LeftHand, Part::Thigh(false), Part::Thigh(true), Part::Shin, Part::Boot];

/// All at once, each on its own thread: they take a moment.
static ALL: LazyLock<Vec<(Arc<Model>, Arc<Model>)>> = LazyLock::new(|| {
    std::thread::scope(|scope| {
        let jobs = PARTS.map(|p| scope.spawn(move || (Arc::new(make(p, 1.0)), Arc::new(make(p, COARSE)))));
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    })
});

/// How much coarser they are from far away.
const COARSE: f32 = 2.6;

/// To be drawn: the part, and the same for the distance.
pub fn part(part: Part) -> (Drawn, Faraway) {
    let (near, far) = match held(part) {
        Some(held) => held,
        None => ALL[PARTS.iter().position(|p| *p == part).unwrap()].clone(),
    };
    (Drawn(near), Faraway(far))
}

/// What a real body wears and holds in this place, if anything.
pub fn gear(part: Part) -> Option<(Drawn, Faraway)> {
    const WORN: [Part; 5] = [Part::Pelvis, Part::Chest, Part::Head, Part::Thigh(true), Part::Shin];
    static ALL: LazyLock<Vec<(Arc<Model>, Arc<Model>)>> = LazyLock::new(|| {
        std::thread::scope(|scope| {
            let jobs = WORN.map(|p| scope.spawn(move || (Arc::new(worn(p, 1.0)), Arc::new(worn(p, COARSE)))));
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        })
    });
    if matches!(part, Part::RightHand | Part::LeftHand | Part::Gun | Part::Magazine) {
        return Some(self::part(part));
    }
    let (near, far) = ALL[WORN.iter().position(|p| *p == part)?].clone();
    Some((Drawn(near), Faraway(far)))
}

/// The gun and its magazine, near and far.
fn held(part: Part) -> Option<(Arc<Model>, Arc<Model>)> {
    /// The carbine's outline: from further away nobody counts its screws.
    static OUTLINE: LazyLock<Arc<Model>> = LazyLock::new(|| {
        let mut shape = Shape::default();
        let mut block = |f: (f32, f32), y: (f32, f32), wide: f32, color: f32| {
            shape.cuboid(Transform::from_xyz(0.0, (y.0 + y.1) / 2.0, -(f.0 + f.1) / 2.0), Vec3::new(wide, y.1 - y.0, f.1 - f.0), Vec3::splat(color));
        };
        block((-0.245, -0.09), (-0.03, 0.075), 0.034, 0.02);
        block((-0.09, -0.03), (0.04, 0.07), 0.030, 0.06);
        block((-0.03, 0.178), (0.0, 0.082), 0.030, 0.06);
        block((-0.03, 0.02), (-0.10, 0.0), 0.027, 0.02);
        block((0.178, 0.402), (0.028, 0.082), 0.050, 0.02);
        block((0.402, 0.545), (0.045, 0.065), 0.020, 0.06);
        block((0.05, 0.10), (0.082, 0.135), 0.034, 0.03);
        Arc::new(Model::one(Finish::Polymer, shape))
    });
    let [gun, magazine] = armoury::parted(CARBINE);
    match part {
        Part::Gun => Some((gun, OUTLINE.clone())),
        Part::Magazine => Some((magazine.clone(), magazine)),
        _ => None,
    }
}

struct Dyes {
    cloth: Vec3,
    trousers: Vec3,
    vest: Vec3,
    strap: Vec3,
    black: Vec3,
}

fn dyes() -> Dyes {
    Dyes { cloth: srgb(0.36, 0.38, 0.28), trousers: srgb(0.33, 0.34, 0.27), vest: srgb(0.38, 0.33, 0.24), strap: srgb(0.26, 0.23, 0.18), black: srgb(0.09, 0.09, 0.09) }
}

const CELL: f32 = 0.014;

/// `rough`: how many times larger the cells are than up close.
fn make(part: Part, rough: f32) -> Model {
    let mut model = Model::default();
    let dye = dyes();
    let trousers = || Clay { folds: (0.005, 0.06), ..default() };
    let hand = 0.008 * rough;
    match part {
        Part::Pelvis => return Model::one(Finish::Cloth, pelvis(&dye).shape(CELL * rough)),
        Part::Chest => {
            *model.of(Finish::Cloth) = chest(&dye).shape(CELL * rough);
            aerial(&mut model, &dye);
        }
        Part::Head => head(&dye, &mut model, rough),
        Part::Upper => {
            let mut c = Clay { folds: (0.004, 0.05), ..default() };
            c.color = dye.cloth;
            c.egg(Vec3::new(0.0, -0.012, 0.0), Vec3::new(0.066, 0.070, 0.066), 0.0);
            c.cone(Vec3::ZERO, Vec3::Y * -UPPER, 0.060, 0.046, 0.03);
            return Model::one(Finish::Cloth, c.shape(0.012 * rough));
        }
        Part::Fore => {
            let mut c = Clay { folds: (0.004, 0.05), ..default() };
            c.color = dye.cloth;
            c.egg(Vec3::ZERO, Vec3::splat(0.048), 0.0);
            c.cone(Vec3::ZERO, Vec3::Y * -0.10, 0.046, 0.050, 0.02);
            c.cone(Vec3::Y * -0.10, Vec3::Y * (0.02 - FORE), 0.050, 0.036, 0.02);
            c.color = dye.strap;
            c.cone(Vec3::Y * (0.028 - FORE), Vec3::Y * -FORE, 0.038, 0.037, 0.004);
            // A pad on the elbow.
            c.egg(Vec3::new(0.0, 0.004, 0.030), Vec3::new(0.037, 0.046, 0.030), 0.010);
            return Model::one(Finish::Cloth, c.shape(0.012 * rough));
        }
        Part::RightHand => return armoury::glove(true, armoury::GRIP, Some(armoury::lean(CARBINE)), hand),
        Part::LeftHand => return armoury::cradle(hand),
        Part::Thigh(right) => {
            let mut c = trousers();
            thigh(&mut c, &dye, if right { 1.0 } else { -1.0 }, right);
            *model.of(Finish::Cloth) = c.shape(CELL * rough);
        }
        Part::Shin => {
            let mut c = trousers();
            shin(&mut c, &dye);
            *model.of(Finish::Cloth) = c.shape(CELL * rough);
        }
        Part::Boot => {
            let mut c = Clay::default();
            boot(&mut c);
            *model.of(Finish::Rubber) = c.shape(0.011 * rough);
        }
        Part::Gun | Part::Magazine => unreachable!("the armoury makes these"),
    }
    model
}

/// The radio's aerial, too thin for clay.
fn aerial(model: &mut Model, dye: &Dyes) {
    model.of(Finish::Rubber).bar(Vec3::new(-0.150, 0.17, 0.12), Vec3::new(-0.165, 0.50, 0.15), 0.005, 0.003, 6, dye.black);
}

/// Of a part, what a real body wears over its clothes.
fn worn(part: Part, rough: f32) -> Model {
    let mut model = Model::default();
    let dye = dyes();
    let v = Vec3::new;
    let mut c = Clay { folds: (0.002, 0.06), ..default() };
    match part {
        Part::Pelvis => {
            c.color = dye.strap;
            c.egg(v(0.0, 0.095, 0.002), v(0.176, 0.030, 0.136), 0.0);
            c.both = true;
            c.color = dye.vest * 0.8;
            c.slab(v(0.162, 0.080, 0.040), v(0.030, 0.055, 0.046), 0.012, 0.004);
        }
        Part::Chest => {
            vest(&mut c, &dye);
            scarf(&mut c);
            aerial(&mut model, &dye);
        }
        Part::Head => {
            helmet(&dye, &mut model, rough);
            return model;
        }
        Part::Thigh(right) => holster(&mut c, &dye, if right { 1.0 } else { -1.0 }),
        Part::Shin => {
            c.color = dye.strap;
            pad(&mut c);
        }
        _ => {}
    }
    model.of(Finish::Cloth).append(&c.shape(0.012 * rough), Transform::IDENTITY);
    model
}

/// The hips, the belt and what hangs on it.
fn pelvis(dye: &Dyes) -> Clay {
    // As the chest sees it, whose middle is so much higher.
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y + WAIST, z);
    let half = Vec3::new;
    let mut c = Clay { folds: (0.004, 0.06), ..default() };
    c.color = dye.trousers;
    c.egg(v(0.0, -0.29, 0.005), half(0.158, 0.108, 0.120), 0.0);
    c.color = dye.strap;
    c.egg(v(0.0, -0.215, 0.002), half(0.170, 0.034, 0.130), 0.004);
    c.both = true;
    c.color = dye.vest * 0.8;
    c.slab(v(0.150, -0.225, 0.040), half(0.030, 0.055, 0.046), 0.012, 0.004);
    c.both = false;
    c
}

fn chest(dye: &Dyes) -> Clay {
    let v = Vec3::new;
    let mut c = Clay { folds: (0.004, 0.06), ..default() };
    // Belly, ribs, shoulders, the collar.
    c.color = dye.cloth;
    c.egg(v(0.0, -0.13, 0.0), v(0.148, 0.16, 0.110), 0.0);
    c.egg(v(0.0, 0.07, 0.005), v(0.172, 0.19, 0.122), 0.06);
    c.both = true;
    c.cone(v(0.0, 0.205, 0.01), v(0.165, 0.200, 0.01), 0.070, 0.060, 0.05);
    c.cone(v(0.03, 0.31, 0.015), v(0.13, 0.245, 0.015), 0.036, 0.030, 0.05);
    c.both = false;
    c.cone(v(0.0, 0.24, 0.012), v(0.0, 0.335, 0.004), 0.072, 0.064, 0.02);
    vest(&mut c, dye);
    c
}

/// All that is worn over the shirt.
fn vest(c: &mut Clay, dye: &Dyes) {
    let v = Vec3::new;
    // The vest: plates before and behind, straps over the shoulders.
    c.color = dye.vest;
    c.slab(v(0.0, 0.065, -0.118), v(0.138, 0.155, 0.030), 0.022, 0.008);
    c.slab(v(0.0, 0.070, 0.122), v(0.145, 0.170, 0.030), 0.022, 0.008);
    c.both = true;
    c.slab(v(0.160, -0.030, 0.0), v(0.022, 0.070, 0.110), 0.015, 0.012);
    c.cone(v(0.098, 0.195, -0.115), v(0.104, 0.268, 0.0), 0.021, 0.024, 0.006);
    c.cone(v(0.104, 0.268, 0.0), v(0.100, 0.210, 0.120), 0.024, 0.021, 0.006);
    // Three magazines, each under its flap.
    for x in [0.0, 0.086] {
        c.both = x > 0.0;
        c.color = dye.vest * 0.85;
        c.slab(v(x, -0.045, -0.168), v(0.036, 0.072, 0.022), 0.009, 0.003);
        c.color = dye.strap;
        c.slab(v(x, 0.018, -0.172), v(0.039, 0.020, 0.025), 0.007, 0.002);
    }
    c.both = false;
    // The radio high on one side, a first aid pouch on the other.
    c.color = dye.black;
    c.slab(v(-0.155, 0.13, 0.115), v(0.026, 0.065, 0.020), 0.008, 0.003);
    c.color = dye.strap;
    c.slab(v(0.075, 0.135, -0.158), v(0.044, 0.032, 0.014), 0.007, 0.003);
    // A small pack.
    c.color = dye.vest * 0.9;
    c.slab(v(0.0, 0.055, 0.195), v(0.112, 0.145, 0.052), 0.034, 0.010);
    c.color = dye.strap;
    c.slab(v(0.0, -0.010, 0.245), v(0.080, 0.062, 0.020), 0.014, 0.004);
    c.color = dye.cloth * 0.8;
    c.cone(v(-0.105, 0.225, 0.190), v(0.105, 0.225, 0.190), 0.038, 0.038, 0.006);
}

/// Wound round the neck twice and hanging down in front, into the vest:
/// the shirts of the real bodies are cut low there.
fn scarf(c: &mut Clay) {
    for (k, (high, wide, drop, thick)) in [(0.262, 0.094, 0.052, 0.027), (0.300, 0.080, 0.034, 0.022)].into_iter().enumerate() {
        c.color = srgb(0.46, 0.41, 0.30) * (1.0 - 0.12 * k as f32);
        let spot = |i: usize| {
            let (sin, cos) = (i as f32 / 12.0 * std::f32::consts::TAU + 0.3 * k as f32).sin_cos();
            // Lower in front, and never quite even.
            Vec3::new(sin * wide, high - drop * cos.max(-0.3) + 0.006 * (3.0 * sin + 2.0 * k as f32).sin(), 0.004 - cos * wide * 0.96)
        };
        for i in 0..12 {
            c.cone(spot(i), spot(i + 1), thick, thick, 0.008);
        }
    }
    c.color = srgb(0.46, 0.41, 0.30);
    c.egg(Vec3::new(0.010, 0.200, -0.100), Vec3::new(0.088, 0.074, 0.034), 0.016);
}

fn thigh(c: &mut Clay, dye: &Dyes, side: f32, holster: bool) {
    let v = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
    c.color = dye.trousers;
    c.egg(v(0.0, -0.01, 0.018), Vec3::new(0.088, 0.095, 0.098), 0.0);
    c.cone(v(0.0, -0.02, 0.004), v(0.0, -THIGH, 0.0), 0.088, 0.060, 0.04);
    c.egg(v(0.0, -0.19, -0.022), Vec3::new(0.072, 0.15, 0.064), 0.03);
    // A pocket on the outside, or the pistol.
    if holster {
        self::holster(c, dye, side);
    } else {
        c.slab(v(0.074, -0.22, 0.0), Vec3::new(0.022, 0.075, 0.058), 0.014, 0.008);
    }
}

fn holster(c: &mut Clay, dye: &Dyes, side: f32) {
    let v = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
    c.color = dye.strap;
    c.slab(v(0.092, -0.17, -0.005), Vec3::new(0.018, 0.085, 0.040), 0.012, 0.004);
    c.egg(v(0.0, -0.17, 0.0), Vec3::new(0.092, 0.016, 0.092), 0.003);
    c.color = dye.black;
    c.slab(v(0.094, -0.075, 0.018), Vec3::new(0.014, 0.036, 0.024), 0.008, 0.003);
}

/// Before the knee.
fn pad(c: &mut Clay) {
    c.slab(Vec3::new(0.0, -0.005, -0.056), Vec3::new(0.050, 0.070, 0.020), 0.018, 0.006);
    c.egg(Vec3::new(0.0, -0.045, 0.0), Vec3::new(0.064, 0.010, 0.066), 0.003);
}

fn shin(c: &mut Clay, dye: &Dyes) {
    let v = Vec3::new;
    c.color = dye.trousers;
    c.egg(v(0.0, 0.0, 0.0), Vec3::new(0.061, 0.066, 0.063), 0.0);
    c.cone(v(0.0, 0.0, 0.0), v(0.0, -0.27, 0.004), 0.058, 0.050, 0.03);
    c.egg(v(0.0, -0.12, 0.026), Vec3::new(0.052, 0.10, 0.050), 0.03);
    // Tucked into the boots, so it bags over them.
    c.egg(v(0.0, -0.265, 0.004), Vec3::new(0.064, 0.042, 0.064), 0.02);
    c.color = dye.black;
    c.cone(v(0.0, -0.29, 0.004), v(0.0, -SHIN, 0.0), 0.047, 0.043, 0.004);
    c.color = dye.strap;
    pad(c);
}

fn boot(c: &mut Clay) {
    let v = Vec3::new;
    c.color = srgb(0.13, 0.11, 0.09);
    c.cone(v(0.0, 0.035, 0.0), v(0.0, -0.030, 0.010), 0.043, 0.042, 0.0);
    c.cone(v(0.0, -0.028, 0.012), v(0.0, -0.048, -0.105), 0.041, 0.034, 0.03);
    c.egg(v(0.0, -0.048, -0.125), Vec3::new(0.045, 0.030, 0.052), 0.02);
    c.color = srgb(0.05, 0.05, 0.05);
    c.slab(v(0.0, -0.069, -0.055), Vec3::new(0.047, 0.011, 0.128), 0.010, 0.003);
}

/// Its middle is the head's; a mask, so there is no face to get wrong.
fn head(dye: &Dyes, model: &mut Model, rough: f32) {
    let v = Vec3::new;
    let mut mask = Clay { color: srgb(0.25, 0.235, 0.20), folds: (0.0012, 0.02), ..default() };
    mask.egg(v(0.0, 0.025, 0.010), v(0.077, 0.100, 0.094), 0.0);
    mask.egg(v(0.0, -0.055, -0.022), v(0.056, 0.050, 0.068), 0.045);
    mask.egg(v(0.0, -0.082, -0.070), v(0.022, 0.018, 0.018), 0.025);
    mask.cone(v(0.0, 0.010, -0.088), v(0.0, -0.022, -0.103), 0.010, 0.014, 0.016);
    mask.egg(v(0.0, -0.052, -0.086), v(0.026, 0.010, 0.012), 0.014);
    mask.cone(v(0.0, -0.19, 0.020), v(0.0, -0.05, 0.014), 0.066, 0.054, 0.03);
    *model.of(Finish::Cloth) = mask.shape(0.0075 * rough);
    helmet(dye, model, rough);

    let mut hard = Clay { color: dye.black, ..default() };
    // The frame of the goggles and their band.
    hard.egg(v(0.0, 0.022, -0.046), v(0.079, 0.036, 0.062), 0.0);
    model.of(Finish::Polymer).append(&hard.shape(0.006 * rough), Transform::IDENTITY);

    let mut lens = Clay { color: srgb(0.10, 0.075, 0.05), ..default() };
    lens.egg(v(0.0, 0.022, -0.053), v(0.072, 0.030, 0.064), 0.0);
    lens.cut(v(0.0, 0.0, 0.060), v(0.2, 0.2, 0.098), 0.0, 0.001);
    *model.of(Finish::Glossy) = lens.shape(0.0065 * rough);
}

/// The helmet, ear pieces and a microphone.
fn helmet(dye: &Dyes, model: &mut Model, rough: f32) {
    let v = Vec3::new;
    let mut shell = Clay { color: dye.cloth * 0.85, folds: (0.0008, 0.03), ..default() };
    shell.egg(v(0.0, 0.050, 0.014), v(0.113, 0.112, 0.134), 0.0);
    // Open before the face and over the ears, deep at the neck.
    shell.cut(v(0.0, -0.060, -0.080), v(0.20, 0.100, 0.130), 0.03, 0.012);
    shell.cut(v(0.0, -0.130, 0.080), v(0.20, 0.100, 0.200), 0.02, 0.010);
    shell.color = dye.strap;
    shell.both = true;
    shell.slab(v(0.110, 0.062, 0.010), v(0.008, 0.012, 0.050), 0.004, 0.003);
    shell.both = false;
    shell.slab(v(0.0, 0.118, -0.108), v(0.021, 0.024, 0.014), 0.006, 0.004);
    shell.slab(v(0.0, 0.085, 0.145), v(0.034, 0.024, 0.012), 0.006, 0.004);
    model.of(Finish::Cloth).append(&shell.shape(0.0085 * rough), Transform::IDENTITY);

    let mut hard = Clay { color: dye.black, ..default() };
    hard.both = true;
    hard.color = srgb(0.16, 0.16, 0.14);
    hard.egg(v(0.082, 0.002, 0.018), v(0.024, 0.042, 0.034), 0.004);
    hard.color = dye.black;
    hard.cone(v(0.066, 0.034, 0.030), v(0.052, -0.088, -0.012), 0.007, 0.007, 0.002);
    hard.cone(v(0.052, -0.088, -0.012), v(0.0, -0.106, -0.045), 0.007, 0.008, 0.004);
    hard.both = false;
    hard.cone(v(-0.085, -0.020, 0.0), v(-0.045, -0.055, -0.090), 0.0055, 0.0065, 0.002);
    model.of(Finish::Polymer).append(&hard.shape(0.006 * rough), Transform::IDENTITY);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soldier_is_whole_and_not_too_heavy_to_draw() {
        let mut faces = [0, 0];
        for p in BODY {
            let (near, far) = part(p);
            for (k, model) in [near.0, far.0].into_iter().enumerate() {
                assert!(model.0.iter().any(|(_, s)| !s.is_empty()), "{p:?}");
                for (_, shape) in &model.0 {
                    assert!(shape.positions.iter().flatten().chain(shape.normals.iter().flatten()).all(|x| x.is_finite()), "{p:?}");
                    faces[k] += shape.indices.len() / 3;
                }
            }
        }
        println!("a soldier has {} triangles, {} from afar", faces[0], faces[1]);
        assert!(faces[0] < 88_000 && faces[1] < 13_000, "{faces:?} triangles");
    }

    /// In many ways of moving, no joint comes apart.
    #[test]
    fn limbs_stay_joined() {
        for (i, (way, low, hips)) in [(Vec2::ZERO, 0.0, 0.0), (Vec2::Y * 1.5, 0.0, 0.0), (Vec2::Y * 3.2, 0.0, 0.3), (Vec2::X * 1.5, 0.0, -0.9), (Vec2::NEG_Y, 0.5, 0.0), (Vec2::ZERO, 1.0, 0.2), (Vec2::Y * 1.2, 1.0, 0.0)].into_iter().enumerate() {
            for k in 0..40 {
                let t = k as f32 / 40.0;
                for (raised, reload) in [(0.0, None), (1.0, None), (1.0, Some(t))] {
                    let act = Act { way, low, hips, raised, reload, phase: t, go: (way != Vec2::ZERO) as i32 as f32, pitch: 0.3 * (t - 0.5), ..default() };
                    let pose = pose(&act);
                    let end = |i: usize, long: f32| pose[i].transform_point(Vec3::Y * -long);
                    for leg in LEGS {
                        assert!(end(leg, THIGH).distance(pose[leg + 1].translation) < 0.002, "knee, {i} at {t}");
                        assert!(end(leg + 1, SHIN).distance(pose[leg + 2].translation) < 0.012, "ankle, {i} at {t}: {}", end(leg + 1, SHIN).distance(pose[leg + 2].translation));
                        assert!(pose[leg + 2].translation.y > 0.06, "a foot in the ground");
                    }
                    for (arm, wrist) in ARMS.into_iter().zip([armoury::wrist(true, armoury::GRIP), armoury::cradle_wrist()]) {
                        assert!(end(arm, UPPER).distance(pose[arm + 1].translation) < 0.002, "elbow, {i} at {t}");
                        let gap = end(arm + 1, FORE).distance(pose[arm + 2].transform_point(wrist));
                        assert!(gap < 0.03, "wrist of {arm}, {i} at {t}, raised {raised}, reload {reload:?}: {gap}");
                    }
                }
            }
        }
    }

    /// While a foot is on the ground it does not slide.
    #[test]
    fn feet_stay_where_they_are_put() {
        for speed in [0.8, 1.5, 2.4, 3.2] {
            let (long, down) = stride(speed, 0.0);
            let ball = |phase: f32| {
                let act = Act { way: Vec2::Y * speed, phase, go: 1.0, ..default() };
                let foot = pose(&act)[LEGS[0] + 2];
                // Where the ball is in the world, the body having come this far.
                foot.transform_point(Vec3::new(0.0, -0.07, -0.12)).z - phase * long
            };
            // From the sole being flat until it leaves the ground.
            let (a, b) = (ball(down * 0.25), ball(down * 0.95));
            assert!((a - b).abs() < 0.03, "at {speed} m/s it slides {} m", a - b);
        }
    }
}
