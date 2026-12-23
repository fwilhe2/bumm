//! What the opponents look like: clothes, a vest full of pouches, helmet and
//! goggles, sculpted once (see `sculpt`) and shared by all of them. `foes`
//! hangs the parts together and moves them. They face −z.

use std::sync::{Arc, LazyLock};

use bevy::prelude::*;

use crate::{
    armoury,
    guns::CARBINE,
    look::{Drawn, Faraway, Finish, Model},
    sculpt::Clay,
    shapes::srgb,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// The torso with both arms at a carbine; its middle is the chest's.
    Living,
    /// Without the arms, for those who have fallen.
    Torso,
    Head,
    /// Around its middle, the shoulder up.
    Arm,
    /// Around its middle, the hip up: all in one.
    Leg,
    /// From the hip, from the knee, from the ankle down: left and right.
    Thigh(bool),
    Shin,
    Boot,
}

/// m: the thigh, the shin, the ankle over the ground.
pub const THIGH: f32 = 0.42;
pub const SHIN: f32 = 0.38;
pub const ANKLE: f32 = 0.08;
/// Where the carbine is, from the chest.
pub const GUN: Vec3 = Vec3::new(0.085, 0.17, -0.27);

const PARTS: [Part; 9] = [Part::Living, Part::Torso, Part::Head, Part::Arm, Part::Leg, Part::Thigh(false), Part::Thigh(true), Part::Shin, Part::Boot];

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
    let (near, far) = &ALL[PARTS.iter().position(|p| *p == part).unwrap()];
    (Drawn(near.clone()), Faraway(far.clone()))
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
    match part {
        Part::Living | Part::Torso => {
            let mut c = torso(&dye);
            if part == Part::Living {
                arms(&mut c, &dye, &mut model, rough);
            }
            model.of(Finish::Cloth).append(&c.shape(CELL * rough), Transform::IDENTITY);
            // The radio's aerial, too thin for clay.
            model.of(Finish::Rubber).bar(Vec3::new(-0.150, 0.17, 0.12), Vec3::new(-0.165, 0.50, 0.15), 0.005, 0.003, 6, dye.black);
        }
        Part::Head => head(&dye, &mut model, rough),
        Part::Arm => {
            let mut c = Clay { folds: (0.004, 0.05), ..default() };
            limb(&mut c, &dye, Vec3::Y * 0.27, Vec3::new(0.0, -0.01, 0.035), Vec3::Y * -0.24);
            c.color = dye.black;
            c.egg(Vec3::new(0.0, -0.29, -0.005), Vec3::new(0.026, 0.055, 0.042), 0.02);
            c.cone(Vec3::new(0.0, -0.27, -0.035), Vec3::new(0.0, -0.33, -0.055), 0.013, 0.011, 0.008);
            c.egg(Vec3::new(0.0, -0.345, 0.0), Vec3::new(0.020, 0.035, 0.036), 0.012);
            *model.of(Finish::Cloth) = c.shape(0.012 * rough);
        }
        Part::Leg => {
            let mut c = Clay { folds: (0.005, 0.06), ..default() };
            let hip = Vec3::Y * 0.43;
            thigh(&mut c, &dye, hip, 1.0, false);
            shin(&mut c, &dye, hip - Vec3::Y * THIGH);
            *model.of(Finish::Cloth) = c.shape(CELL * rough);
            let mut b = Clay::default();
            boot(&mut b, hip - Vec3::Y * (THIGH + SHIN));
            *model.of(Finish::Rubber) = b.shape(0.011 * rough);
        }
        Part::Thigh(right) => {
            let mut c = Clay { folds: (0.005, 0.06), ..default() };
            thigh(&mut c, &dye, Vec3::ZERO, if right { 1.0 } else { -1.0 }, right);
            *model.of(Finish::Cloth) = c.shape(CELL * rough);
        }
        Part::Shin => {
            let mut c = Clay { folds: (0.005, 0.06), ..default() };
            shin(&mut c, &dye, Vec3::ZERO);
            *model.of(Finish::Cloth) = c.shape(CELL * rough);
        }
        Part::Boot => {
            let mut c = Clay::default();
            boot(&mut c, Vec3::ZERO);
            *model.of(Finish::Rubber) = c.shape(0.011 * rough);
        }
    }
    model
}

fn torso(dye: &Dyes) -> Clay {
    let v = Vec3::new;
    let mut c = Clay { folds: (0.004, 0.06), ..default() };
    // Pelvis, belly, ribs, shoulders, the collar.
    c.color = dye.trousers;
    c.egg(v(0.0, -0.29, 0.005), v(0.158, 0.105, 0.118), 0.0);
    c.color = dye.cloth;
    c.egg(v(0.0, -0.12, 0.0), v(0.148, 0.15, 0.108), 0.05);
    c.egg(v(0.0, 0.07, 0.005), v(0.172, 0.19, 0.122), 0.06);
    c.both = true;
    c.cone(v(0.0, 0.205, 0.01), v(0.165, 0.200, 0.01), 0.070, 0.060, 0.05);
    c.cone(v(0.03, 0.31, 0.015), v(0.13, 0.245, 0.015), 0.036, 0.030, 0.05);
    c.both = false;
    c.cone(v(0.0, 0.24, 0.012), v(0.0, 0.335, 0.004), 0.072, 0.064, 0.02);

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
    // The belt and what hangs on it.
    c.egg(v(0.0, -0.215, 0.002), v(0.170, 0.034, 0.130), 0.004);
    c.both = true;
    c.color = dye.vest * 0.8;
    c.slab(v(0.150, -0.225, 0.040), v(0.030, 0.055, 0.046), 0.012, 0.004);
    c.both = false;
    // A small pack.
    c.color = dye.vest * 0.9;
    c.slab(v(0.0, 0.055, 0.195), v(0.112, 0.145, 0.052), 0.034, 0.010);
    c.color = dye.strap;
    c.slab(v(0.0, -0.010, 0.245), v(0.080, 0.062, 0.020), 0.014, 0.004);
    c.color = dye.cloth * 0.8;
    c.cone(v(-0.105, 0.225, 0.190), v(0.105, 0.225, 0.190), 0.038, 0.038, 0.006);
    c
}

/// Shoulder, elbow, wrist: a sleeve with a pad on the elbow.
fn limb(c: &mut Clay, dye: &Dyes, shoulder: Vec3, elbow: Vec3, wrist: Vec3) {
    c.color = dye.cloth;
    c.egg(shoulder - (shoulder - elbow) * 0.08, Vec3::new(0.064, 0.066, 0.064), 0.04);
    c.cone(shoulder, elbow, 0.058, 0.046, 0.03);
    c.cone(elbow, elbow.lerp(wrist, 0.35), 0.046, 0.050, 0.02);
    c.cone(elbow.lerp(wrist, 0.35), elbow.lerp(wrist, 0.92), 0.050, 0.036, 0.02);
    c.color = dye.strap;
    c.cone(elbow.lerp(wrist, 0.90), wrist, 0.038, 0.037, 0.004);
    let out = (elbow - (shoulder + wrist) / 2.0).normalize_or(Vec3::Z);
    c.egg(elbow + out * 0.030, Vec3::splat(0.036), 0.010);
}

/// Where the elbow is, given how long the arm is and where it points.
fn elbow(shoulder: Vec3, wrist: Vec3, upper: f32, fore: f32, toward: Vec3) -> Vec3 {
    let way = wrist - shoulder;
    let far = way.length().min((upper + fore) * 0.999);
    let along = way.normalize();
    let a = (upper * upper - fore * fore + far * far) / (2.0 * far);
    let out = (toward - along * toward.dot(along)).normalize();
    shoulder + along * a + out * (upper * upper - a * a).max(0.0).sqrt()
}

/// Both arms, and the gloves on the carbine.
fn arms(c: &mut Clay, dye: &Dyes, model: &mut Model, rough: f32) {
    let gun = armoury::build(CARBINE);
    let place = Transform::from_translation(GUN);
    // The left hand holds the gun close, before the magazine.
    let mut fore = gun.fore;
    fore.translation.z = -0.215;
    for (right, hand, wrist, shoulder, toward) in [
        (true, gun.grip, armoury::wrist(true, armoury::GRIP), Vec3::new(0.200, 0.190, 0.010), Vec3::new(0.75, -1.0, 0.25)),
        (false, fore, armoury::cradle_wrist(), Vec3::new(-0.200, 0.190, 0.000), Vec3::new(-0.55, -1.0, -0.1)),
    ] {
        let hand = place * hand;
        let wrist = hand.transform_point(wrist);
        limb(c, dye, shoulder, elbow(shoulder, wrist, 0.30, 0.28, toward), wrist);
        let fine = 0.008 * rough;
        let glove = if right { armoury::glove(true, armoury::GRIP, Some(armoury::lean(CARBINE)), fine) } else { armoury::cradle(fine) };
        for (finish, shape) in glove.0 {
            model.of(finish).append(&shape, hand);
        }
    }
}

fn thigh(c: &mut Clay, dye: &Dyes, hip: Vec3, side: f32, holster: bool) {
    let v = |x: f32, y: f32, z: f32| hip + Vec3::new(x * side, y, z);
    c.color = dye.trousers;
    c.egg(v(0.0, -0.01, 0.018), Vec3::new(0.088, 0.095, 0.098), 0.0);
    c.cone(v(0.0, -0.02, 0.004), v(0.0, -THIGH, 0.0), 0.088, 0.060, 0.04);
    c.egg(v(0.0, -0.19, -0.022), Vec3::new(0.072, 0.15, 0.064), 0.03);
    // A pocket on the outside, or the pistol.
    if holster {
        c.color = dye.strap;
        c.slab(v(0.092, -0.17, -0.005), Vec3::new(0.018, 0.085, 0.040), 0.012, 0.004);
        c.egg(v(0.0, -0.17, 0.0), Vec3::new(0.092, 0.016, 0.092), 0.003);
        c.color = dye.black;
        c.slab(v(0.094, -0.075, 0.018), Vec3::new(0.014, 0.036, 0.024), 0.008, 0.003);
    } else {
        c.slab(v(0.074, -0.22, 0.0), Vec3::new(0.022, 0.075, 0.058), 0.014, 0.008);
    }
}

fn shin(c: &mut Clay, dye: &Dyes, knee: Vec3) {
    let v = |x: f32, y: f32, z: f32| knee + Vec3::new(x, y, z);
    c.color = dye.trousers;
    c.egg(v(0.0, 0.0, 0.0), Vec3::new(0.061, 0.066, 0.063), 0.0);
    c.cone(v(0.0, 0.0, 0.0), v(0.0, -0.27, 0.004), 0.058, 0.050, 0.03);
    c.egg(v(0.0, -0.12, 0.026), Vec3::new(0.052, 0.10, 0.050), 0.03);
    // Tucked into the boots, so it bags over them.
    c.egg(v(0.0, -0.265, 0.004), Vec3::new(0.064, 0.042, 0.064), 0.02);
    c.color = dye.black;
    c.cone(v(0.0, -0.29, 0.004), v(0.0, -SHIN, 0.0), 0.047, 0.043, 0.004);
    c.color = dye.strap;
    c.slab(v(0.0, -0.005, -0.056), Vec3::new(0.050, 0.070, 0.020), 0.018, 0.006);
    c.egg(v(0.0, -0.045, 0.0), Vec3::new(0.064, 0.010, 0.066), 0.003);
}

fn boot(c: &mut Clay, ankle: Vec3) {
    let v = |x: f32, y: f32, z: f32| ankle + Vec3::new(x, y, z);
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
    *model.of(Finish::Cloth) = std::mem::take(model.of(Finish::Cloth)).with(&shell.shape(0.0085 * rough), Transform::IDENTITY);

    let mut hard = Clay { color: dye.black, ..default() };
    // The frame of the goggles and their band, ear pieces, a microphone.
    hard.egg(v(0.0, 0.022, -0.046), v(0.079, 0.036, 0.062), 0.0);
    hard.both = true;
    hard.color = srgb(0.16, 0.16, 0.14);
    hard.egg(v(0.082, 0.002, 0.018), v(0.024, 0.042, 0.034), 0.004);
    hard.color = dye.black;
    hard.cone(v(0.066, 0.034, 0.030), v(0.052, -0.088, -0.012), 0.007, 0.007, 0.002);
    hard.cone(v(0.052, -0.088, -0.012), v(0.0, -0.106, -0.045), 0.007, 0.008, 0.004);
    hard.both = false;
    hard.cone(v(-0.085, -0.020, 0.0), v(-0.045, -0.055, -0.090), 0.0055, 0.0065, 0.002);
    *model.of(Finish::Polymer) = hard.shape(0.006 * rough);

    let mut lens = Clay { color: srgb(0.10, 0.075, 0.05), ..default() };
    lens.egg(v(0.0, 0.022, -0.053), v(0.072, 0.030, 0.064), 0.0);
    lens.cut(v(0.0, 0.0, 0.060), v(0.2, 0.2, 0.098), 0.0, 0.001);
    *model.of(Finish::Glossy) = lens.shape(0.0065 * rough);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soldier_is_whole_and_not_too_heavy_to_draw() {
        let mut faces = [0, 0];
        for p in PARTS {
            let (near, far) = part(p);
            for (k, model) in [near.0, far.0].into_iter().enumerate() {
                assert!(model.0.iter().any(|(_, s)| !s.is_empty()), "{p:?}");
                for (_, shape) in &model.0 {
                    assert!(shape.positions.iter().flatten().chain(shape.normals.iter().flatten()).all(|x| x.is_finite()), "{p:?}");
                    // Shins and boots are there twice; the last three only on the fallen.
                    faces[k] += shape.indices.len() / 3 * match p { Part::Torso | Part::Arm | Part::Leg => 0, Part::Shin | Part::Boot => 2, _ => 1 };
                }
            }
        }
        println!("a soldier has {} triangles, {} from afar", faces[0], faces[1]);
        assert!(faces[0] < 70_000 && faces[1] < 12_000, "{faces:?} triangles");
    }

    #[test]
    fn elbows_are_where_arms_allow() {
        let (s, w) = (Vec3::ZERO, Vec3::new(0.1, -0.1, -0.3));
        let e = elbow(s, w, 0.3, 0.28, Vec3::NEG_Y);
        assert!((e.distance(s) - 0.3).abs() < 1e-3 && (e.distance(w) - 0.28).abs() < 1e-3);
    }
}
