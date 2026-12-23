//! What the guns look like, built in metres from plates and turned parts,
//! and the gloves that hold them. Each is a handful of [`Bone`]s, so slides
//! slide and magazines come out; `viewmodel` moves them in the player's
//! hands, `foes` just carries them.
//!
//! The origin is where the web of the right hand sits, −z is forward. The
//! plates' outlines are side views: forward, up.

use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    sync::{Arc, LazyLock},
};

use bevy::prelude::*;

use crate::{
    guns::{CARBINE, LIFTER, PISTOL, RIFLE, SHOTGUN, SLOTS},
    look::{Finish, Model},
    sculpt::Clay,
    shapes::{Shape, between, srgb},
};

#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bone {
    Body,
    /// What the shot throws back: slide, bolt carrier.
    Slide,
    /// What a hand works between shots: a pump, a bolt.
    Action,
    Magazine,
    Trigger,
    /// The lifter's prongs: three, a third of a turn apart.
    Prong(u8),
    Core,
}

/// A gun: its parts, and the places on it that matter.
pub struct Build {
    /// Each with the point it turns round.
    pub bones: Vec<(Bone, Vec3, Arc<Model>)>,
    pub muzzle: Vec3,
    /// On the line of sight, at the rear sight or the eyepiece, and how far
    /// from the eye that is when aiming.
    pub sight: Vec3,
    pub relief: f32,
    /// Where the empty case comes out.
    pub port: Vec3,
    /// The hands: right on the grip, left on the fore-end.
    pub grip: Transform,
    pub fore: Transform,
    /// Where a fresh magazine goes in: the left hand's way in a reload.
    pub well: Vec3,
}

pub fn build(slot: usize) -> &'static Build {
    static ALL: LazyLock<Vec<Build>> = LazyLock::new(|| (0..SLOTS).map(make).collect());
    &ALL[slot]
}

fn make(slot: usize) -> Build {
    match slot {
        PISTOL => pistol(),
        CARBINE => carbine(),
        SHOTGUN => shotgun(),
        RIFLE => rifle(),
        LIFTER => lifter(),
        _ => unreachable!("no gun in slot {slot}"),
    }
}

/// The whole gun as one model: for lying on the ground, and in others'
/// hands.
pub fn whole(slot: usize) -> Arc<Model> {
    static ALL: LazyLock<Vec<Arc<Model>>> = LazyLock::new(|| {
        (0..SLOTS)
            .map(|slot| {
                let mut model = Model::default();
                for (_, pivot, part) in &build(slot).bones {
                    for (finish, shape) in &part.0 {
                        model.of(*finish).append(shape, Transform::from_translation(*pivot));
                    }
                }
                Arc::new(model)
            })
            .collect()
    });
    ALL[slot].clone()
}

/// The gun without its magazine, and that, from its own pivot: for those
/// whose magazines one sees changed.
pub fn parted(slot: usize) -> [Arc<Model>; 2] {
    static ALL: LazyLock<Vec<[Arc<Model>; 2]>> = LazyLock::new(|| {
        (0..SLOTS)
            .map(|slot| {
                let (mut model, mut magazine) = (Model::default(), Arc::default());
                for (bone, pivot, part) in &build(slot).bones {
                    if *bone == Bone::Magazine {
                        magazine = part.clone();
                        continue;
                    }
                    for (finish, shape) in &part.0 {
                        model.of(*finish).append(shape, Transform::from_translation(*pivot));
                    }
                }
                [Arc::new(model), magazine]
            })
            .collect()
    });
    ALL[slot].clone()
}

/// Forward and up on the gun to a place in space.
fn at(f: f32, y: f32) -> Vec3 {
    Vec3::new(0.0, y, -f)
}

fn line(points: &[(f32, f32)]) -> Vec<Vec2> {
    points.iter().map(|p| Vec2::new(p.0, p.1)).collect()
}

const BLACK: Vec3 = Vec3::splat(0.020);

fn dark() -> Vec3 {
    srgb(0.30, 0.31, 0.33)
}

/// A round bar along the gun, from one place forward to another.
fn rod(shape: &mut Shape, f: (f32, f32), y: f32, r: (f32, f32), sides: u32, color: Vec3) {
    shape.round(between(at(f.0, y), at(f.1, y)), r.0, r.1, f.1 - f.0, sides, color);
}

/// A bore: a ring of steel and a black hole in it.
fn bore(model: &mut Model, f: f32, y: f32, outer: f32, inner: f32) {
    let tilt = between(at(f, y), at(f + 1.0, y));
    model.of(Finish::Gunmetal).lathe(tilt, &[(outer, -0.012), (outer * 0.96, 0.0), (inner, 0.0), (inner, -0.02)], 20, dark());
    model.of(Finish::Polymer).lathe(tilt, &[(inner, -0.018), (0.0, -0.018)], 16, Vec3::splat(0.001));
}

fn trigger(color: Vec3) -> Arc<Model> {
    let mut shape = Shape::default();
    shape.plate(Transform::default(), &line(&[(-0.003, 0.002), (0.0, -0.010), (0.004, -0.022), (0.007, -0.021), (0.005, -0.010), (0.006, 0.002)]), 0.007, 0.0015, color);
    Arc::new(Model::one(Finish::Gunmetal, shape))
}

/// The bow under the trigger, between two points under the receiver.
fn guard(shape: &mut Shape, back: (f32, f32), front: (f32, f32), deep: f32, color: Vec3) {
    let points = [back, (back.0 + 0.004, back.1 - deep * 0.8), (back.0 + 0.016, back.1 - deep), (front.0 - 0.012, front.1 - deep), (front.0 - 0.001, front.1 - deep * 0.75), front];
    for pair in points.windows(2) {
        let (a, b) = (at(pair[0].0, pair[0].1), at(pair[1].0, pair[1].1));
        let mid = Transform::from_translation((a + b) / 2.0).looking_at(b, Vec3::Y);
        shape.block(mid, Vec3::new(0.011, 0.0035, a.distance(b) + 0.003), 0.001, color);
    }
}

fn pistol() -> Build {
    let frame = srgb(0.17, 0.17, 0.18);
    let mut body = Model::default();
    let p = body.of(Finish::Polymer);
    // Frame and grip in one.
    p.plate(
        Transform::default(),
        &line(&[(-0.018, 0.004), (-0.020, -0.004), (-0.012, -0.018), (-0.022, -0.045), (-0.034, -0.080), (-0.041, -0.104), (0.008, -0.108), (0.013, -0.085), (0.021, -0.055), (0.026, -0.030), (0.032, -0.014), (0.070, -0.012), (0.148, -0.012), (0.152, -0.006), (0.152, 0.006), (0.0, 0.008)]),
        0.0265,
        0.005,
        frame,
    );
    // Finger grooves and a stippled panel stand a hair proud.
    for side in [-1.0, 1.0] {
        p.plate(Transform::from_xyz(side * 0.0122, 0.0, 0.0), &line(&[(-0.013, -0.028), (-0.031, -0.092), (0.003, -0.096), (0.018, -0.040)]), 0.0045, 0.0015, frame * 0.7);
    }
    guard(p, (0.027, -0.020), (0.082, -0.012), 0.026, frame);
    // The rail under the barrel.
    for k in 0..3 {
        p.block(Transform::from_translation(at(0.112 + 0.013 * k as f32, -0.014)), Vec3::new(0.021, 0.004, 0.007), 0.001, frame * 0.8);
    }
    let g = body.of(Finish::Gunmetal);
    rod(g, (0.06, 0.158), 0.0235, (0.0072, 0.0072), 16, srgb(0.42, 0.43, 0.45));
    g.block(Transform::from_translation(at(0.055, 0.004)).with_rotation(Quat::from_rotation_z(0.0)), Vec3::new(0.030, 0.005, 0.022), 0.001, dark());
    bore(&mut body, 0.1595, 0.0235, 0.0072, 0.0046);

    let mut slide = Model::default();
    let s = slide.of(Finish::Gunmetal);
    s.plate(Transform::default(), &line(&[(-0.021, 0.009), (0.157, 0.009), (0.157, 0.030), (0.151, 0.037), (-0.016, 0.037), (-0.021, 0.032)]), 0.0255, 0.0042, dark());
    // Grooves to pull it back by, cut as thin dark ribs.
    for k in 0..7 {
        for (from, many) in [(-0.013, 7), (0.128, 4)] {
            if k < many {
                for side in [-1.0, 1.0] {
                    s.block(Transform::from_xyz(side * 0.0128, 0.0215, -(from + 0.0052 * k as f32)).with_rotation(Quat::from_rotation_x(-0.12)), Vec3::new(0.0012, 0.020, 0.0022), 0.0004, dark() * 0.55);
                }
            }
        }
    }
    // The port, and the barrel's shine in it.
    s.block(Transform::from_xyz(0.0095, 0.0325, -0.077), Vec3::new(0.0082, 0.0102, 0.034), 0.001, srgb(0.55, 0.56, 0.58));
    // Sights: a notch and a post, with dots to find them by.
    for side in [-1.0, 1.0] {
        s.block(Transform::from_xyz(side * 0.0058, 0.0405, 0.012), Vec3::new(0.0068, 0.0075, 0.008), 0.0008, BLACK);
    }
    s.block(Transform::from_xyz(0.0, 0.0375, 0.012), Vec3::new(0.018, 0.003, 0.008), 0.0005, BLACK);
    s.block(Transform::from_xyz(0.0, 0.0405, -0.148), Vec3::new(0.0034, 0.0078, 0.007), 0.0005, BLACK);
    let glow = slide.of(Finish::Glow);
    for (x, z, r) in [(-0.0058, 0.0162, 0.0011), (0.0058, 0.0162, 0.0011), (0.0, -0.1443, 0.0013)] {
        glow.round(Transform::from_xyz(x, 0.0415, z).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), r, r, 0.0003, 10, Vec3::new(0.75, 0.95, 0.70));
    }

    let mut magazine = Model::default();
    let m = magazine.of(Finish::Gunmetal);
    m.plate(Transform::default(), &line(&[(-0.012, 0.0), (-0.036, -0.088), (0.005, -0.090), (0.024, -0.004)]), 0.019, 0.002, dark() * 0.8);
    magazine.of(Finish::Polymer).plate(Transform::default(), &line(&[(-0.044, -0.088), (-0.045, -0.097), (0.010, -0.100), (0.012, -0.090)]), 0.027, 0.003, frame * 0.8);
    round_on_top(&mut magazine, at(0.008, 0.003), 0.019, 0.0049);

    Build {
        bones: vec![
            (Bone::Body, Vec3::ZERO, Arc::new(body)),
            (Bone::Slide, Vec3::ZERO, Arc::new(slide)),
            (Bone::Magazine, at(0.0, -0.016), Arc::new(magazine)),
            (Bone::Trigger, at(0.048, -0.012), trigger(BLACK)),
        ],
        muzzle: at(0.165, 0.0235),
        sight: at(-0.012, 0.0443),
        relief: 0.42,
        port: Vec3::new(0.014, 0.034, -0.075),
        grip: hold(at(0.001, -0.040), 0.32),
        // The second hand closes over the first.
        fore: Transform::from_translation(at(0.012, -0.050)).with_rotation(Quat::from_rotation_x(-0.32) * Quat::from_rotation_y(-0.35)),
        well: at(-0.020, -0.115),
    }
}

/// The topmost cartridge in a magazine.
fn round_on_top(model: &mut Model, from: Vec3, long: f32, r: f32) {
    let ahead = between(from, from + Vec3::NEG_Z);
    model.of(Finish::Brass).lathe(ahead, &[(0.0, 0.0), (r, 0.0), (r, long)], 12, srgb(0.86, 0.68, 0.36));
    model.of(Finish::Brass).lathe(ahead, &[(r * 0.92, long), (r * 0.8, long + r * 1.1), (r * 0.35, long + r * 2.0), (0.0, long + r * 2.2)], 12, srgb(0.72, 0.42, 0.26));
}

/// The right hand on a grip that leans back by so much.
fn hold(middle: Vec3, lean: f32) -> Transform {
    Transform::from_translation(middle).with_rotation(Quat::from_rotation_x(lean * 0.9))
}

/// The left hand under something that runs forward.
fn support(middle: Vec3) -> Transform {
    // Its knuckles below, fingers up the right side.
    Transform::from_translation(middle).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::NEG_Z, Vec3::NEG_X)))
}

fn carbine() -> Build {
    let (metal, plastic) = (srgb(0.27, 0.28, 0.29), srgb(0.14, 0.145, 0.15));
    let mut body = Model::default();
    let g = body.of(Finish::Gunmetal);
    // Lower receiver with the magazine's well, and the upper on it.
    g.plate(
        Transform::default(),
        &line(&[(-0.030, 0.034), (-0.030, 0.012), (-0.004, 0.004), (0.022, 0.004), (0.078, 0.002), (0.082, -0.034), (0.150, -0.040), (0.154, 0.004), (0.172, 0.010), (0.176, 0.034)]),
        0.025,
        0.003,
        metal,
    );
    g.plate(Transform::default(), &line(&[(-0.030, 0.034), (0.178, 0.034), (0.178, 0.066), (0.172, 0.074), (-0.026, 0.074), (-0.030, 0.068)]), 0.030, 0.005, metal * 0.95);
    // The knob that helps the bolt home, the lug behind the port, pins.
    g.round(Transform::from_xyz(0.016, 0.052, -0.006).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.9, 0.0, -0.9)), 0.006, 0.0055, 0.016, 12, metal * 0.9);
    g.block(Transform::from_xyz(0.017, 0.052, -0.052), Vec3::new(0.008, 0.012, 0.014), 0.002, metal);
    for (f, y) in [(-0.018, 0.022), (0.160, 0.018), (0.040, 0.016), (0.062, 0.018)] {
        for side in [-1.0, 1.0f32] {
            g.round(Transform::from_xyz(side * 0.0125, y, -f).with_rotation(Quat::from_rotation_z(-side * FRAC_PI_2)), 0.0032, 0.003, 0.0012, 10, metal * 1.5);
        }
    }
    // Selector on the left, bolt catch, magazine release on the right.
    g.block(Transform::from_xyz(-0.0145, 0.018, -0.014).with_rotation(Quat::from_rotation_x(0.5)), Vec3::new(0.004, 0.006, 0.020), 0.001, metal * 0.7);
    g.block(Transform::from_xyz(-0.0140, 0.012, -0.088), Vec3::new(0.004, 0.020, 0.009), 0.001, metal * 0.8);
    g.block(Transform::from_xyz(0.0140, 0.006, -0.072), Vec3::new(0.005, 0.010, 0.014), 0.001, metal * 0.8);
    // Barrel, gas block with the front sight's stump, flash hider.
    rod(g, (0.17, 0.50), 0.055, (0.0085, 0.0078), 16, metal);
    rod(g, (0.405, 0.435), 0.055, (0.0125, 0.0125), 16, metal * 0.9);
    rod(g, (0.500, 0.506), 0.055, (0.0095, 0.0095), 16, metal);
    rod(g, (0.506, 0.545), 0.055, (0.0112, 0.0108), 16, metal * 0.85);
    for k in 0..5 {
        let a = TAU * k as f32 / 5.0;
        let out = Vec3::new(a.cos(), a.sin(), 0.0) * 0.0108;
        g.block(Transform::from_translation(at(0.528, 0.055) + out).with_rotation(Quat::from_rotation_z(a)), Vec3::new(0.0012, 0.003, 0.026), 0.0002, Vec3::splat(0.004));
    }
    // A rail along the top of all of it.
    for k in 0..36 {
        let f = -0.024 + 0.0118 * k as f32;
        if (0.178..0.182).contains(&f) {
            continue;
        }
        g.block(Transform::from_translation(at(f, 0.0785)), Vec3::new(0.0205, 0.0052, 0.0062), 0.0008, metal * 0.8);
    }
    // The port, open: the bolt shows in it.
    g.block(Transform::from_xyz(0.0146, 0.055, -0.105), Vec3::new(0.0018, 0.017, 0.056), 0.0004, Vec3::splat(0.010));
    g.block(Transform::from_xyz(0.0165, 0.0425, -0.105), Vec3::new(0.0025, 0.008, 0.054), 0.0006, metal * 0.7);
    bore(&mut body, 0.546, 0.055, 0.0108, 0.0062);

    let p = body.of(Finish::Polymer);
    // Hand guard: eight-sided, slotted, with a rib along each edge.
    p.lathe(between(at(0.180, 0.055), at(1.0, 0.055)) * Transform::from_rotation(Quat::from_rotation_y(PI / 8.0)), &[(0.012, 0.0), (0.0265, 0.0), (0.0265, 0.218), (0.0245, 0.222), (0.012, 0.222)], 8, plastic);
    for side in 0..8 {
        let a = TAU * side as f32 / 8.0;
        if side == 2 {
            continue;
        }
        for k in 0..5 {
            let out = Vec3::new(a.cos(), a.sin(), 0.0) * 0.0243;
            p.block(Transform::from_translation(at(0.208 + 0.040 * k as f32, 0.055) + out).with_rotation(Quat::from_rotation_z(a)), Vec3::new(0.0012, 0.0085, 0.028), 0.0004, Vec3::splat(0.006));
        }
    }
    // The grip, leaning back, and the guard.
    p.plate(
        Transform::default(),
        &line(&[(-0.012, 0.008), (-0.018, -0.006), (-0.014, -0.022), (-0.030, -0.060), (-0.046, -0.096), (-0.040, -0.104), (-0.008, -0.100), (0.002, -0.070), (0.012, -0.040), (0.020, -0.012), (0.026, 0.006)]),
        0.027,
        0.006,
        plastic,
    );
    guard(p, (0.018, 0.004), (0.080, 0.003), 0.027, plastic);
    // The stock on its tube.
    let g = body.of(Finish::Gunmetal);
    rod(g, (-0.185, -0.028), 0.055, (0.0148, 0.0148), 18, metal * 0.9);
    rod(g, (-0.040, -0.030), 0.055, (0.0175, 0.0175), 14, metal * 0.8);
    let p = body.of(Finish::Polymer);
    p.plate(
        Transform::default(),
        &line(&[(-0.236, 0.078), (-0.242, 0.060), (-0.246, -0.030), (-0.242, -0.052), (-0.222, -0.052), (-0.190, -0.020), (-0.140, 0.020), (-0.092, 0.030), (-0.088, 0.070), (-0.100, 0.076)]),
        0.034,
        0.007,
        plastic,
    );
    body.of(Finish::Rubber).plate(Transform::default(), &line(&[(-0.240, 0.078), (-0.251, 0.074), (-0.254, -0.048), (-0.244, -0.054)]), 0.034, 0.004, Vec3::splat(0.015));
    red_dot(&mut body, 0.075, 0.0815);

    let mut slide = Model::default();
    let g = slide.of(Finish::Gunmetal);
    // The bolt behind the port, and the handle at the back that goes with
    // it here, so there is something to see move.
    g.block(Transform::from_xyz(0.0150, 0.055, -0.104), Vec3::new(0.0024, 0.0135, 0.050), 0.0006, srgb(0.62, 0.63, 0.65));
    let mut action = Model::default();
    let g = action.of(Finish::Gunmetal);
    g.block(Transform::from_xyz(0.0, 0.0715, 0.030), Vec3::new(0.034, 0.0060, 0.010), 0.0015, metal * 0.8);
    g.block(Transform::from_xyz(0.0, 0.0715, 0.015), Vec3::new(0.012, 0.0055, 0.030), 0.001, metal * 0.8);

    let mut magazine = Model::default();
    let m = magazine.of(Finish::Polymer);
    m.plate(
        Transform::default(),
        &line(&[(-0.031, 0.030), (-0.031, -0.030), (-0.027, -0.070), (-0.018, -0.108), (-0.006, -0.140), (0.054, -0.122), (0.043, -0.090), (0.036, -0.055), (0.032, -0.020), (0.032, 0.030)]),
        0.0215,
        0.003,
        plastic * 0.9,
    );
    for k in 0..5 {
        let y = -0.040 - 0.019 * k as f32;
        let bend = 0.0012 * (k * k) as f32;
        for side in [-1.0, 1.0] {
            m.block(Transform::from_xyz(side * 0.0108, y, -(0.004 + bend)).with_rotation(Quat::from_rotation_x(0.06 * k as f32)), Vec3::new(0.0014, 0.005, 0.050), 0.0005, plastic * 0.6);
        }
    }
    round_on_top(&mut magazine, at(-0.024, 0.033), 0.036, 0.0047);

    Build {
        bones: vec![
            (Bone::Body, Vec3::ZERO, Arc::new(body)),
            (Bone::Slide, Vec3::ZERO, Arc::new(slide)),
            (Bone::Action, Vec3::ZERO, Arc::new(action)),
            (Bone::Magazine, at(0.116, -0.032), Arc::new(magazine)),
            (Bone::Trigger, at(0.044, 0.002), trigger(metal * 0.5)),
        ],
        muzzle: at(0.555, 0.055),
        sight: at(0.060, 0.0815 + 0.0305),
        relief: 0.175,
        port: Vec3::new(0.020, 0.055, -0.105),
        grip: hold(at(-0.004, -0.046), 0.40),
        fore: support(at(0.300, 0.052)),
        well: at(0.120, -0.100),
    }
}

/// A small sight with a window and a red dot in it, on a rail.
fn red_dot(model: &mut Model, f: f32, y: f32) {
    let c = srgb(0.16, 0.165, 0.17);
    let g = model.of(Finish::Gunmetal);
    g.block(Transform::from_translation(at(f, y + 0.0045)), Vec3::new(0.027, 0.009, 0.040), 0.002, c);
    // The hood: two posts and a bow over them.
    let (wide, high) = (0.0165, 0.0305);
    for side in [-1.0, 1.0] {
        g.block(Transform::from_translation(at(f + 0.004, y + 0.0265) + Vec3::X * side * wide), Vec3::new(0.0032, 0.035, 0.022), 0.0012, c);
        g.block(Transform::from_translation(at(f + 0.004, y + 0.0462) + Vec3::X * side * wide * 0.80).with_rotation(Quat::from_rotation_z(side * 0.9)), Vec3::new(0.0032, 0.0115, 0.022), 0.001, c);
    }
    g.block(Transform::from_translation(at(f + 0.004, y + 0.0492)), Vec3::new(0.0225, 0.0032, 0.022), 0.0012, c);
    g.round(Transform::from_translation(at(f - 0.004, y + 0.006) + Vec3::X * 0.013).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)), 0.0065, 0.006, 0.006, 14, c * 0.7);
    // Coated glass, and the dot.
    let glass = model.of(Finish::Glass);
    glass.cuboid(Transform::from_translation(at(f + 0.006, y + 0.0275)), Vec3::new(wide * 2.0, 0.040, 0.0008), Vec3::new(0.55, 0.8, 1.0));
    model.of(Finish::Glow).round(between(at(f + 0.0045, y + high), at(f - 1.0, y + high)), 0.00042, 0.00042, 0.0001, 12, Vec3::new(9.0, 0.35, 0.15));
}

fn shotgun() -> Build {
    let (metal, wood) = (srgb(0.24, 0.25, 0.27), srgb(0.42, 0.24, 0.13));
    let mut body = Model::default();
    let g = body.of(Finish::Gunmetal);
    g.plate(
        Transform::default(),
        &line(&[(-0.014, 0.036), (-0.018, 0.012), (0.004, 0.002), (0.090, -0.002), (0.180, 0.0), (0.204, 0.004), (0.204, 0.052), (0.192, 0.058), (0.030, 0.058), (0.006, 0.050)]),
        0.031,
        0.0055,
        metal,
    );
    // Barrel over tube, the clamp that ties them, a bead to aim by.
    rod(g, (0.200, 0.690), 0.0395, (0.0128, 0.0116), 20, metal * 0.95);
    rod(g, (0.200, 0.600), 0.0125, (0.0130, 0.0130), 20, metal * 0.9);
    rod(g, (0.600, 0.622), 0.0125, (0.0145, 0.0125), 16, metal * 0.8);
    g.block(Transform::from_translation(at(0.585, 0.026)), Vec3::new(0.017, 0.030, 0.014), 0.002, metal * 0.8);
    g.block(Transform::from_translation(at(0.44, 0.0535)), Vec3::new(0.0055, 0.003, 0.46), 0.0005, metal * 0.7);
    model_bead(&mut body, at(0.682, 0.0565));
    let g = body.of(Finish::Gunmetal);
    g.block(Transform::from_xyz(0.0150, 0.034, -0.125), Vec3::new(0.0020, 0.019, 0.070), 0.0004, Vec3::splat(0.010));
    // The opening underneath, where shells go in.
    g.block(Transform::from_xyz(0.0, 0.0006, -0.135), Vec3::new(0.019, 0.004, 0.076), 0.0004, Vec3::splat(0.008));
    for (f, y) in [(0.020, 0.016), (0.075, 0.014)] {
        for side in [-1.0, 1.0f32] {
            g.round(Transform::from_xyz(side * 0.0155, y, -f).with_rotation(Quat::from_rotation_z(-side * FRAC_PI_2)), 0.0034, 0.003, 0.0012, 10, metal * 1.5);
        }
    }
    guard(g, (0.012, 0.002), (0.084, -0.001), 0.027, metal * 0.7);
    bore(&mut body, 0.691, 0.0395, 0.0116, 0.0093);
    // Stock: walnut, with a neck for the hand, and a rubber butt.
    let w = body.of(Finish::Wood);
    w.plate(
        Transform::default(),
        &line(&[(0.004, 0.046), (0.004, 0.006), (-0.030, -0.014), (-0.075, -0.030), (-0.105, -0.030), (-0.180, -0.052), (-0.320, -0.098), (-0.326, -0.080), (-0.312, 0.020), (-0.300, 0.026), (-0.120, 0.028), (-0.075, 0.022), (-0.040, 0.026)]),
        0.036,
        0.012,
        wood,
    );
    body.of(Finish::Rubber).plate(Transform::default(), &line(&[(-0.318, -0.098), (-0.336, -0.101), (-0.323, 0.024), (-0.306, 0.026)]), 0.037, 0.009, Vec3::splat(0.02));

    let mut pump = Model::default();
    let p = pump.of(Finish::Wood);
    p.lathe(between(at(0.300, 0.0145), at(1.0, 0.0145)), &[(0.0135, 0.0), (0.0235, 0.004), (0.0250, 0.020), (0.0250, 0.150), (0.0225, 0.168), (0.0135, 0.172)], 14, wood * 1.05);
    for k in 0..13 {
        p.lathe(between(at(0.322 + 0.0102 * k as f32, 0.0145), at(1.0, 0.0145)), &[(0.0245, 0.0), (0.0266, 0.0018), (0.0266, 0.0042), (0.0245, 0.006)], 14, wood * 0.75);
    }
    let g = pump.of(Finish::Gunmetal);
    for side in [-1.0, 1.0] {
        g.block(Transform::from_translation(at(0.245, 0.0145) + Vec3::X * side * 0.0135), Vec3::new(0.0025, 0.010, 0.120), 0.0005, metal * 0.9);
    }
    let mut slide = Model::default();
    slide.of(Finish::Gunmetal).block(Transform::from_xyz(0.0156, 0.034, -0.125), Vec3::new(0.0022, 0.0155, 0.066), 0.0005, srgb(0.60, 0.61, 0.63));

    // In a reload the hand brings single shells.
    let mut shell = Model::default();
    let ahead = between(at(-0.032, 0.0), at(1.0, 0.0));
    shell.of(Finish::Brass).lathe(ahead, &[(0.0, 0.0), (0.0112, 0.0), (0.0112, 0.002), (0.0102, 0.003), (0.0102, 0.014)], 16, srgb(0.86, 0.68, 0.36));
    shell.of(Finish::Glossy).lathe(ahead, &[(0.0102, 0.014), (0.0100, 0.062), (0.0075, 0.065), (0.0, 0.063)], 16, srgb(0.62, 0.07, 0.05));

    Build {
        bones: vec![
            (Bone::Body, Vec3::ZERO, Arc::new(body)),
            (Bone::Action, Vec3::ZERO, Arc::new(pump)),
            (Bone::Slide, Vec3::ZERO, Arc::new(slide)),
            (Bone::Magazine, at(0.135, -0.006), Arc::new(shell)),
            (Bone::Trigger, at(0.046, 0.0), trigger(metal * 0.6)),
        ],
        muzzle: at(0.70, 0.0395),
        sight: at(0.030, 0.0635),
        relief: 0.20,
        port: Vec3::new(0.021, 0.036, -0.125),
        grip: hold(at(-0.042, -0.008), 1.05),
        fore: support(at(0.385, 0.0145)),
        well: at(0.125, -0.030),
    }
}

fn model_bead(model: &mut Model, place: Vec3) {
    model.of(Finish::Gunmetal).round(Transform::from_translation(place - Vec3::Y * 0.005), 0.0012, 0.0012, 0.005, 8, dark());
    model.of(Finish::Brass).egg(Transform::from_translation(place + Vec3::Y * 0.001), Vec3::splat(0.0024), srgb(0.95, 0.80, 0.45));
}

fn rifle() -> Build {
    let (metal, stock) = (srgb(0.23, 0.235, 0.25), srgb(0.28, 0.29, 0.21));
    let mut body = Model::default();
    let g = body.of(Finish::Gunmetal);
    rod(g, (-0.030, 0.185), 0.046, (0.0165, 0.0165), 20, metal);
    rod(g, (0.180, 0.230), 0.046, (0.0165, 0.0125), 20, metal);
    rod(g, (0.230, 0.740), 0.046, (0.0125, 0.0092), 18, metal * 0.95);
    rod(g, (0.740, 0.800), 0.046, (0.0135, 0.0135), 18, metal * 0.85);
    for k in 0..3 {
        for side in [-1.0, 1.0] {
            g.block(Transform::from_translation(at(0.755 + 0.015 * k as f32, 0.046) + Vec3::X * side * 0.0125), Vec3::new(0.003, 0.012, 0.007), 0.0004, Vec3::splat(0.004));
        }
    }
    g.block(Transform::from_xyz(0.0125, 0.052, -0.085), Vec3::new(0.010, 0.014, 0.080), 0.001, Vec3::splat(0.010));
    g.plate(Transform::default(), &line(&[(0.050, 0.000), (0.056, -0.034), (0.138, -0.038), (0.140, 0.0)]), 0.024, 0.002, metal * 0.8);
    guard(g, (-0.004, 0.004), (0.054, 0.002), 0.027, metal * 0.8);
    bore(&mut body, 0.801, 0.046, 0.0135, 0.0052);
    let p = body.of(Finish::Polymer);
    p.plate(
        Transform::default(),
        &line(&[
            (0.430, 0.040), (0.180, 0.040), (-0.034, 0.040), (-0.046, 0.026), (-0.090, 0.026), (-0.118, 0.044), (-0.300, 0.046), (-0.312, 0.040), (-0.318, -0.070), (-0.306, -0.084), (-0.190, -0.050), (-0.110, -0.026), (-0.092, -0.046), (-0.074, -0.088), (-0.062, -0.094), (-0.036, -0.088), (-0.030, -0.070), (-0.020, -0.030), (-0.006, 0.002), (0.052, 0.002), (0.146, 0.002), (0.300, 0.008), (0.420, 0.016), (0.434, 0.028),
        ].iter().rev().copied().collect::<Vec<_>>()),
        0.044,
        0.009,
        stock,
    );
    body.of(Finish::Rubber).plate(Transform::default(), &line(&[(-0.306, -0.085), (-0.330, -0.086), (-0.326, 0.044), (-0.304, 0.047)]), 0.040, 0.006, Vec3::splat(0.02));
    // The scope: eyepiece, tube with its two turrets, objective; and the
    // rings that hold it.
    let s = body.of(Finish::Gunmetal);
    let black = srgb(0.13, 0.13, 0.14);
    s.lathe(
        between(at(-0.055, 0.096), at(1.0, 0.096)),
        &[(0.0165, 0.0), (0.0205, 0.0), (0.0210, 0.012), (0.0210, 0.045), (0.0150, 0.070), (0.0130, 0.076), (0.0130, 0.215), (0.0150, 0.225), (0.0245, 0.262), (0.0260, 0.300), (0.0260, 0.335), (0.0225, 0.335), (0.0225, 0.322)],
        28,
        black,
    );
    for (turn, high) in [(0.0f32, 0.016), (-FRAC_PI_2, 0.014)] {
        let q = Quat::from_rotation_z(turn);
        s.round(Transform::from_translation(at(0.092, 0.096) + q * Vec3::Y * 0.011).with_rotation(q), 0.0100, 0.0095, high, 18, black * 0.8);
    }
    for f in [0.042, 0.142] {
        s.lathe(between(at(f, 0.096), at(1.0, 0.096)), &[(0.0130, 0.0), (0.0160, 0.0), (0.0160, 0.014), (0.0130, 0.014)], 20, black * 0.7);
        s.block(Transform::from_translation(at(f + 0.007, 0.0735)), Vec3::new(0.018, 0.022, 0.014), 0.002, black * 0.7);
    }
    let glass = body.of(Finish::Glossy);
    glass.lathe(between(at(0.262, 0.096), at(1.0, 0.096)), &[(0.0226, 0.0), (0.0, 0.004)], 24, Vec3::new(0.010, 0.014, 0.030));
    glass.lathe(between(at(-0.050, 0.096), at(-1.0, 0.096)), &[(0.0170, 0.0), (0.0, 0.003)], 24, Vec3::new(0.010, 0.012, 0.022));

    let mut action = Model::default();
    let b = action.of(Finish::Steel);
    let bright = Vec3::splat(0.55);
    b.round(between(at(-0.060, 0.0), at(0.0, 0.0)), 0.0085, 0.0085, 0.10, 16, bright);
    b.round(between(at(-0.066, 0.0), at(0.0, 0.0)), 0.0060, 0.0105, 0.018, 16, bright * 0.7);
    b.bar(at(-0.026, 0.0), at(-0.030, 0.0) + Vec3::new(0.050, -0.018, 0.0), 0.0046, 0.0040, 10, bright);
    b.egg(Transform::from_translation(at(-0.030, 0.0) + Vec3::new(0.056, -0.020, 0.0)), Vec3::splat(0.0092), bright * 0.35);

    let mut magazine = Model::default();
    magazine.of(Finish::Gunmetal).plate(Transform::default(), &line(&[(-0.040, 0.020), (-0.037, -0.030), (0.037, -0.034), (0.040, 0.020)]), 0.022, 0.003, metal * 0.7);
    round_on_top(&mut magazine, at(-0.034, 0.024), 0.050, 0.006);

    Build {
        bones: vec![
            (Bone::Body, Vec3::ZERO, Arc::new(body)),
            (Bone::Action, at(0.0, 0.046), Arc::new(action)),
            (Bone::Magazine, at(0.096, -0.020), Arc::new(magazine)),
            (Bone::Trigger, at(0.024, 0.002), trigger(metal * 0.6)),
        ],
        muzzle: at(0.82, 0.046),
        sight: at(-0.055, 0.096),
        relief: 0.085,
        port: Vec3::new(0.022, 0.052, -0.085),
        grip: hold(at(-0.040, -0.046), 0.42),
        fore: support(at(0.255, 0.018)),
        well: at(0.096, -0.085),
    }
}

/// A thing of cast metal and orange paint, with a coil that glows and three
/// prongs that open when it has got hold of something.
fn lifter() -> Build {
    let (shell, metal) = (srgb(0.80, 0.38, 0.06), srgb(0.30, 0.31, 0.33));
    let mut body = Model::default();
    let p = body.of(Finish::Paint);
    p.plate(
        Transform::default(),
        &line(&[(-0.130, 0.018), (-0.150, 0.050), (-0.140, 0.100), (-0.100, 0.122), (0.060, 0.122), (0.110, 0.098), (0.130, 0.060), (0.120, 0.022), (0.060, 0.004), (-0.090, 0.004)]),
        0.100,
        0.022,
        shell,
    );
    let g = body.of(Finish::Gunmetal);
    // A drum behind, a collar before, the coil's cage between them.
    rod(g, (-0.170, -0.110), 0.064, (0.040, 0.046), 24, metal * 0.8);
    rod(g, (0.110, 0.150), 0.064, (0.052, 0.058), 24, metal);
    rod(g, (0.235, 0.262), 0.064, (0.060, 0.054), 24, metal);
    for k in 0..6 {
        let a = TAU * (k as f32 + 0.5) / 6.0;
        let out = Vec3::new(a.cos(), a.sin(), 0.0) * 0.050;
        g.bar(at(0.140, 0.064) + out, at(0.245, 0.064) + out, 0.0055, 0.0055, 8, metal * 0.7);
    }
    for (x, y) in [(-0.052, 0.090), (0.052, 0.090), (-0.052, 0.040), (0.052, 0.040)] {
        g.round(Transform::from_xyz(x, y, 0.06).with_rotation(Quat::from_rotation_z(-(x as f32).signum() * FRAC_PI_2)), 0.006, 0.005, 0.004, 8, metal * 1.4);
    }
    // Cables from the drum to the collar, and a handle on top.
    let r = body.of(Finish::Rubber);
    for side in [-1.0f32, 1.0] {
        let points: Vec<Vec3> = (0..=9).map(|k| {
            let t = k as f32 / 9.0;
            at(-0.140 + 0.27 * t, 0.030 - 0.050 * (t * PI).sin()) + Vec3::X * side * (0.046 + 0.016 * (t * PI).sin())
        }).collect();
        for pair in points.windows(2) {
            r.sausage(pair[0], pair[1], 0.0065, 0.0065, 8, Vec3::splat(0.018));
        }
    }
    let p = body.of(Finish::Polymer);
    p.plate(Transform::default(), &line(&[(-0.012, 0.010), (-0.018, -0.006), (-0.014, -0.022), (-0.034, -0.090), (-0.026, -0.100), (0.002, -0.096), (0.012, -0.040), (0.020, -0.012), (0.026, 0.010)]), 0.030, 0.007, srgb(0.16, 0.16, 0.17));
    guard(p, (0.018, 0.006), (0.080, 0.006), 0.027, srgb(0.16, 0.16, 0.17));
    p.sausage(at(0.030, 0.165), at(-0.075, 0.165), 0.012, 0.012, 12, srgb(0.13, 0.13, 0.14));
    p.bar(at(0.030, 0.118), at(0.030, 0.165), 0.010, 0.010, 10, srgb(0.13, 0.13, 0.14));
    p.bar(at(-0.075, 0.118), at(-0.075, 0.165), 0.010, 0.010, 10, srgb(0.13, 0.13, 0.14));

    let mut core = Model::default();
    core.of(Finish::Glow).lathe(between(at(-0.045, 0.0), at(1.0, 0.0)), &[(0.0, 0.0), (0.020, 0.004), (0.026, 0.045), (0.020, 0.086), (0.0, 0.090)], 20, Vec3::new(4.5, 1.7, 0.25));

    let mut prong = Model::default();
    let g = prong.of(Finish::Gunmetal);
    // Out along +y, forward, and in again at the tip.
    g.plate(Transform::default(), &line(&[(0.0, -0.012), (0.045, 0.012), (0.120, 0.010), (0.150, -0.022), (0.142, 0.004), (0.118, 0.030), (0.040, 0.034), (-0.012, 0.010)]), 0.016, 0.003, metal);
    prong.of(Finish::Glow).egg(Transform::from_translation(at(0.147, -0.016)), Vec3::splat(0.006), Vec3::new(4.5, 1.7, 0.25));
    let prong = Arc::new(prong);

    let mut bones = vec![(Bone::Body, Vec3::ZERO, Arc::new(body)), (Bone::Core, at(0.190, 0.064), Arc::new(core)), (Bone::Trigger, at(0.044, 0.006), trigger(srgb(0.6, 0.1, 0.05)))];
    for k in 0..3u8 {
        let a = TAU * k as f32 / 3.0;
        bones.push((Bone::Prong(k), at(0.250, 0.064) + Quat::from_rotation_z(a) * Vec3::Y * 0.050, prong.clone()));
    }
    Build {
        bones,
        muzzle: at(0.40, 0.064),
        sight: at(0.0, 0.13),
        relief: 0.3,
        port: Vec3::ZERO,
        grip: hold(at(-0.004, -0.046), 0.35),
        fore: Transform::from_translation(at(-0.022, 0.165)).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y))),
        well: at(0.1, -0.05),
    }
}

/// How thick the bars are that the hands close round, m.
pub const GRIP: f32 = 0.0165;
pub const FORE: f32 = 0.0235;
/// How fine the player's own hands are sculpted, m.
pub const CELL: f32 = 0.0020;

/// What gloves are made of: the back, the palm and the tips, the guards.
static GLOVE: LazyLock<[Vec3; 3]> = LazyLock::new(|| [srgb(0.37, 0.365, 0.33), srgb(0.235, 0.215, 0.185), srgb(0.14, 0.14, 0.14)]);

/// A gloved hand round a bar of this radius that stands along y: the back
/// of the hand behind it (+z), the right hand's fingers going round its
/// front from the right. `points`: the forefinger lies along the gun
/// instead, whose grip leans back by so much.
/// Sculpted in cells of `fine` m.
pub fn glove(right: bool, radius: f32, points: Option<f32>, fine: f32) -> Model {
    let m = if right { 1.0 } else { -1.0 };
    let [knit, leather, hard] = *GLOVE;
    let on = |angle: f32, y: f32, out: f32| {
        let a = angle.to_radians();
        Vec3::new(m * a.cos() * out, y, -a.sin() * out)
    };
    let wrist = wrist(right, radius);
    let mut c = Clay { color: knit, folds: (0.0007, 0.012), ..default() };
    // The palm behind the bar, and the hand from there to the wrist.
    let palm = on(-52.0, 0.002, radius + 0.015);
    c.tilted(palm, Vec3::new(0.016, 0.043, 0.030), 0.015, 0.0, Quat::from_rotation_y(m * 0.75));
    c.cone(palm.lerp(wrist, 0.25), wrist, 0.029, 0.026, 0.020);
    let fingers = [(0.034, 0.0100), (0.0125, 0.0105), (-0.0095, 0.0100), (-0.0300, 0.0088)];
    for (k, (y, thick)) in fingers.into_iter().enumerate() {
        let out = radius + thick * 0.82;
        let knuckle = on(-10.0, y, out + 0.006);
        // The bones to the knuckles show on the back of the hand.
        c.color = knit;
        c.cone(palm.lerp(wrist, 0.35).with_y(y * 0.45), knuckle, 0.0135, thick * 1.12, 0.010);
        if let Some(lean) = points
            && k == 0
        {
            // Level with the gun, and a little down to the trigger.
            let level = |x: f32, y: f32, z: f32| knuckle + Quat::from_rotation_x(-lean) * Vec3::new(m * x, y, z);
            let (a, b) = (level(0.001, -0.002, -0.036), level(-0.010, -0.008, -0.060));
            c.cone(knuckle, a, thick * 1.1, thick * 0.95, 0.004);
            c.color = leather;
            c.cone(a, b, thick * 0.95, thick * 0.80, 0.0015);
            continue;
        }
        let reach = if k == 3 { 0.9 } else { 1.0 };
        let [a, b, tip] = [58.0, 122.0, 176.0].map(|t| on(t * reach, y - 0.0025, out));
        c.cone(knuckle, a, thick * 1.1, thick, 0.004);
        c.color = leather;
        c.cone(a, b, thick, thick * 0.95, 0.0015);
        c.cone(b, tip, thick * 0.95, thick * 0.80, 0.0015);
    }
    // The ball of the thumb, the web, and the thumb round the other side.
    c.color = leather;
    let thumb = [on(-88.0, 0.012, radius + 0.014), on(-140.0, 0.032, radius + 0.012), on(-188.0, 0.036, radius + 0.0105), on(-226.0, 0.034, radius + 0.009)];
    c.cone(palm, thumb[0], 0.019, 0.0175, 0.014);
    c.cone(thumb[0], thumb[1], 0.0165, 0.0130, 0.010);
    c.cone(thumb[1], thumb[2], 0.0125, 0.0110, 0.003);
    c.cone(thumb[2], thumb[3], 0.0110, 0.0090, 0.002);
    // A strap round the wrist.
    c.color = hard;
    let back = (wrist - palm).normalize();
    c.cone(wrist - back * 0.016, wrist - back * 0.004, 0.0285, 0.0285, 0.002);
    // Moulded guards over the knuckles.
    for (k, (y, thick)) in fingers.into_iter().enumerate() {
        let at = on(-14.0, y, radius + thick * 0.82 + 0.0145);
        c.egg(at, Vec3::new(0.0075, thick * 0.92, if k == 3 { 0.010 } else { 0.0125 }), 0.0025);
    }
    Model::one(Finish::Skin, c.shape(fine))
}

/// Where the forearm begins.
pub fn wrist(right: bool, radius: f32) -> Vec3 {
    Vec3::new(if right { 1.0 } else { -1.0 } * (0.010 + radius * 0.4), -0.018, radius + 0.066)
}

/// The left hand under a long gun's fore-end, in the same frame as
/// [`glove`]: palm below, fingers up the far side, the thumb along the near
/// one, and the wrist where the forearm comes from.
pub fn cradle(fine: f32) -> Model {
    let [knit, leather, hard] = *GLOVE;
    // Thought out as seen along the gun: right, up, forward.
    let on = |x: f32, y: f32, f: f32| Vec3::new(y, f, -x);
    let mut c = Clay { color: knit, folds: (0.0005, 0.010), ..default() };
    let wrist = on(CRADLE.x, CRADLE.y, CRADLE.z);
    // Four fingers: knuckle, two joints, tip; how thick.
    let fingers = [
        ([on(-0.004, -0.0420, 0.044), on(0.036, -0.0250, 0.058), on(0.0405, 0.0010, 0.064), on(0.0330, 0.0200, 0.066)], 0.0102),
        ([on(0.002, -0.0435, 0.021), on(0.040, -0.0235, 0.036), on(0.0415, 0.0050, 0.041), on(0.0320, 0.0240, 0.042)], 0.0106),
        ([on(0.003, -0.0425, -0.002), on(0.039, -0.0240, 0.012), on(0.0410, 0.0030, 0.017), on(0.0320, 0.0220, 0.018)], 0.0101),
        ([on(0.000, -0.0400, -0.023), on(0.033, -0.0270, -0.011), on(0.0390, -0.0060, -0.007), on(0.0350, 0.0120, -0.006)], 0.0090),
    ];
    // The palm: a bone to each knuckle, and flesh between them.
    for (k, ([knuckle, ..], thick)) in fingers.iter().enumerate() {
        c.cone(wrist.lerp(*knuckle, 0.10), *knuckle, 0.0165, thick * 1.12, if k == 0 { 0.0 } else { 0.012 });
    }
    for ([knuckle, a, b, tip], thick) in fingers {
        c.color = knit;
        c.cone(knuckle, a, thick * 1.05, thick * 0.94, 0.005);
        c.egg(a, Vec3::splat(thick * 1.04), 0.003);
        c.cone(a, b, thick * 0.94, thick * 0.88, 0.002);
        c.color = leather;
        c.cone(b.lerp(tip, 0.1), tip, thick * 0.93, thick * 0.80, 0.0008);
        // A seam where the tip is sewn on, and a guard on the knuckle.
        c.color = hard;
        c.cone(b.lerp(tip, 0.06), b.lerp(tip, 0.10), thick * 0.97, thick * 0.97, 0.0006);
        c.cone(knuckle.lerp(a, 0.30) + (knuckle - b) * 0.10, knuckle.lerp(a, 0.72) + (knuckle - b) * 0.10, thick * 0.82, thick * 0.78, 0.0015);
    }
    // The thumb: its ball on the palm, then two bones forward along the gun.
    let thumb = [on(-0.046, -0.044, -0.030), on(-0.0465, -0.018, 0.010), on(-0.0405, 0.003, 0.041), on(-0.0360, 0.0105, 0.068)];
    c.color = knit;
    c.cone(wrist.lerp(thumb[0], 0.4), thumb[0], 0.0190, 0.0190, 0.012);
    c.cone(thumb[0], thumb[1], 0.0185, 0.0140, 0.012);
    // The web between it and the forefinger.
    c.cone(thumb[0].lerp(thumb[1], 0.7), fingers[0].0[0].lerp(wrist, 0.30), 0.0110, 0.0110, 0.014);
    c.cone(thumb[1], thumb[2], 0.0128, 0.0108, 0.004);
    c.egg(thumb[2], Vec3::splat(0.0122), 0.003);
    c.color = leather;
    c.cone(thumb[2].lerp(thumb[3], 0.22), thumb[3], 0.0113, 0.0092, 0.0008);
    c.color = hard;
    for (a, b, t, r) in [(2, 3, 0.18, 0.0118), (1, 2, 0.12, 0.0137)] {
        c.cone(thumb[a].lerp(thumb[b], t), thumb[a].lerp(thumb[b], t + 0.04), r, r, 0.0005);
    }
    // A pad on the back of the thumb.
    let out = on(-0.0030, 0.0070, 0.0);
    c.cone(thumb[1].lerp(thumb[2], 0.32) + out, thumb[1].lerp(thumb[2], 0.74) + out, 0.0078, 0.0070, 0.0010);
    // The glove's own cuff, and the strap that closes it.
    let back = (wrist - fingers[1].0[0]).normalize();
    c.color = knit;
    c.cone(wrist - back * 0.012, wrist + back * 0.014, 0.0265, 0.0285, 0.010);
    c.color = hard;
    c.cone(wrist - back * 0.006, wrist + back * 0.008, 0.0302, 0.0306, 0.0008);
    Model::one(Finish::Skin, c.shape(fine))
}

pub fn cradle_wrist() -> Vec3 {
    Vec3::new(CRADLE.y, CRADLE.z, -CRADLE.x)
}

/// How far a gun's grip leans back, rad.
pub fn lean(slot: usize) -> f32 {
    build(slot).grip.rotation.to_euler(EulerRot::XYZ).0
}

/// The wrist of [`cradle`]: right, up, forward.
const CRADLE: Vec3 = Vec3::new(-0.052, -0.062, -0.055);

/// A sleeve along +y, from the wrist to beyond the elbow.
pub fn sleeve() -> Model {
    let cloth = srgb(0.36, 0.38, 0.28);
    let mut c = Clay { color: cloth, folds: (0.0040, 0.036), ..default() };
    c.cone(Vec3::Y * 0.030, Vec3::Y * 0.17, 0.0325, 0.0425, 0.0);
    c.cone(Vec3::Y * 0.17, Vec3::Y * 0.42, 0.0425, 0.052, 0.02);
    // The cuff, with its tab.
    c.color = cloth * 0.7;
    c.cone(Vec3::Y * 0.010, Vec3::Y * 0.026, 0.0335, 0.0345, 0.003);
    c.cut(Vec3::Y * -0.10, Vec3::splat(0.103), 0.0, 0.001);
    Model::one(Finish::Cloth, c.shape(0.0052))
}

/// Whether a gun's fore-end lies in [`cradle`].
pub fn cradled(slot: usize) -> bool {
    [CARBINE, SHOTGUN, RIFLE].contains(&slot)
}

/// The left hand round a magazine that is in the gun: long ones it takes
/// from the left, fingers round the front.
pub fn grasp(slot: usize) -> Transform {
    let gun = build(slot);
    if cradled(slot) {
        Transform::from_translation(gun.well + Vec3::X * 0.020).with_rotation(Quat::from_rotation_y(-0.25) * Quat::from_rotation_x(0.15))
    } else {
        Transform::from_translation(gun.well).with_rotation(gun.grip.rotation * Quat::from_rotation_y(-0.9))
    }
}

/// The arm that ends in this hand: from its wrist to the elbow. `low`: from
/// 0 to 1, how far the left elbow drops to get at a magazine.
pub fn arm(hand: Transform, right: bool, slot: usize, low: f32) -> Transform {
    let (wrist, elbow) = if right {
        (wrist(true, GRIP), Vec3::new(0.24, -0.40, 0.10))
    } else if cradled(slot) {
        (cradle_wrist(), Vec3::new(-0.24, -0.42, 0.02).lerp(Vec3::new(-0.16, -0.62, -0.20), low))
    } else {
        (wrist(false, FORE), Vec3::new(-0.24, -0.42, 0.02))
    };
    between(hand.transform_point(wrist), elbow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_is_whole() {
        for slot in 0..SLOTS {
            let gun = build(slot);
            assert!(gun.muzzle.z < -0.1 && gun.sight.y > 0.0);
            assert_eq!(gun.bones.iter().filter(|b| b.0 == Bone::Body).count(), 1);
            for (_, shape) in &whole(slot).0 {
                assert_eq!(shape.positions.len(), shape.tangents.len());
                assert!(shape.positions.iter().flatten().all(|v| v.is_finite()));
            }
        }
    }
}
