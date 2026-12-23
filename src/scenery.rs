//! What makes a map look like a place: walls that are darker in their
//! corners and dirty at the foot, pipes and boxes on them, beams under the
//! ceilings, tufts and stones on the ground, and a land beyond the walls.
//! All of it is only to be looked at; what one bumps into is in `levels`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    look::{Drawn, Finish, Model, NoShadow},
    mission::Scenery,
    shapes::{Shape, srgb},
    textures::{fbm, hash, noise},
};

/// How far it is from a point to the nearest thing that is built there,
/// m, below 0 inside of it.
pub type Gap<'a> = &'a dyn Fn(Vec3) -> f32;

/// How far from a point to a box, m.
pub fn beside(p: Vec3, middle: Vec3, size: Vec3) -> f32 {
    let q = (p - middle).abs() - size / 2.0;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much light gets to a surface past what stands close to it, 0 to 1.
fn open(gap: Gap, at: Vec3, normal: Vec3) -> f32 {
    let blocked: f32 = [(0.10, 0.20), (0.32, 0.20), (0.85, 0.18)].iter().map(|(h, w)| w * ((h - gap(at + normal * *h)) / h).clamp(0.0, 1.0)).sum();
    1.0 - blocked
}

/// What weather and boots have done to it.
#[derive(Clone, Copy, PartialEq)]
pub enum Wear {
    /// Stands outside or in: dirt splashed up from below, streaks from above.
    Wall,
    /// Lies under a roof.
    Floor,
    /// Lies under the sky.
    Ground,
}

impl Wear {
    fn tint(self, p: Vec3, n: Vec3, high: f32) -> Vec3 {
        // Along the wall; on the ground this is not used.
        let along = p.dot(Vec3::Y.cross(n)) + 13.0 * n.x + 29.0 * n.z;
        match self {
            Wear::Wall => {
                let patches = 0.80 + 0.40 * fbm(along * 0.22 + 40.0, p.y * 0.3 + 40.0, 0, 3, 71);
                let splashed = 0.55 + 0.9 * noise(along * 0.9 + 99.0, 3.5, 0, 72);
                let foot = 0.66 + 0.34 * smooth(0.05, splashed, p.y);
                let runs = noise(along * 2.1 + 99.0, 0.5, 0, 73).powi(3) * smooth(high - 1.9, high, p.y);
                Vec3::new(1.0, 0.985, 0.96).lerp(Vec3::ONE, foot) * patches * foot * (1.0 - 0.55 * runs)
            }
            Wear::Floor => Vec3::splat(0.74 + 0.50 * fbm(p.x * 0.35 + 50.0, p.z * 0.35 + 50.0, 0, 4, 74)),
            Wear::Ground => {
                let dry = fbm(p.x * 0.10 + 70.0, p.z * 0.10 + 70.0, 0, 4, 75);
                let earth = smooth(0.50, 0.66, fbm(p.x * 0.17 + 90.0, p.z * 0.17 + 90.0, 0, 4, 76));
                Vec3::splat(0.80 + 0.38 * dry).lerp(Vec3::new(0.66, 0.60, 0.52), earth * 0.8)
            }
        }
    }
}

/// A box in the world whose faces are cut up finely enough to be shaded
/// point by point; around `middle`, where it is then put.
pub fn slab(middle: Vec3, size: Vec3, color: Vec3, wear: Wear, gap: Gap) -> Shape {
    let mut shape = Shape::default();
    let half = size / 2.0;
    for (n, along) in [(Vec3::X, Vec3::NEG_Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::NEG_X), (Vec3::Y, Vec3::X), (Vec3::NEG_Y, Vec3::X)] {
        let up = n.cross(along);
        let (w, h) = ((size * along).element_sum().abs(), (size * up).element_sum().abs());
        let face = middle + n * (half * n.abs()).element_sum();
        // What stands on the ground has no underside.
        if n == Vec3::NEG_Y && face.y < 0.05 {
            continue;
        }
        let step = if wear == Wear::Ground { 0.5 } else { 0.4 };
        let (a, b) = ((w / step).ceil().max(1.0) as u32, (h / step).ceil().max(1.0) as u32);
        let first = shape.positions.len() as u32;
        for j in 0..=b {
            for i in 0..=a {
                let p = face + along * (w * (i as f32 / a as f32 - 0.5)) + up * (h * (j as f32 / b as f32 - 0.5));
                let c = color * wear.tint(p, n, middle.y + half.y) * open(gap, p, n);
                // By where it is in the world, so that the next goes on.
                shape.vertex(p - middle, n, along, c, Vec2::new(p.dot(along), -p.dot(up)));
            }
        }
        for (j, i) in (0..b).flat_map(|j| (0..a).map(move |i| (j, i))) {
            let k = first + j * (a + 1) + i;
            shape.indices.extend([k, k + 1, k + a + 2, k, k + a + 2, k + a + 1]);
        }
    }
    shape
}

/// Something on a wall: where, and whether it is under a roof there.
#[derive(Clone, Copy)]
pub struct Face {
    pub at: Vec3,
    pub normal: Vec3,
    pub roofed: bool,
    pub chance: f32,
}

/// Pipes, boxes, vents and signs: nothing that sticks out far enough to be
/// in one's way.
pub fn dress(m: &mut Model, face: Face, high: f32) {
    let turn = Quat::from_rotation_y(face.normal.x.atan2(face.normal.z));
    let on = |x: f32, y: f32, out: f32| Transform::from_translation(face.at + turn * Vec3::new(x, y, out)).with_rotation(turn);
    let (steel, dark, rust) = (srgb(0.46, 0.48, 0.48), srgb(0.17, 0.18, 0.19), srgb(0.42, 0.28, 0.20));
    let shift = (face.chance * 977.0).fract() - 0.5;
    let kind = face.chance;
    // A pipe with its clips, along or up.
    let pipe = |m: &mut Model, from: Transform, to: Transform, thick: f32, color: Vec3| {
        let s = m.of(Finish::Paint);
        s.bar(from.translation, to.translation, thick, thick, 8, color);
        for t in [0.12, 0.5, 0.88] {
            let clip = from.translation.lerp(to.translation, t);
            s.cuboid(Transform::from_translation(clip).with_rotation(turn), Vec3::splat(thick * 2.0 + 0.025) - Vec3::Y * thick, color * 0.55);
        }
    };
    if !face.roofed {
        match kind {
            // Down from the coping.
            k if k < 0.09 => pipe(m, on(shift, 0.05, 0.06), on(shift, high, 0.06), 0.040, if shift > 0.0 { steel } else { rust }),
            // A box, and what feeds it.
            k if k < 0.16 => {
                m.of(Finish::Paint).block(on(shift, 1.35, 0.07), Vec3::new(0.42, 0.58, 0.14), 0.012, srgb(0.40, 0.44, 0.42));
                m.of(Finish::Paint).block(on(shift, 1.35, 0.143), Vec3::new(0.36, 0.52, 0.012), 0.005, srgb(0.45, 0.49, 0.47));
                m.of(Finish::Paint).cuboid(on(shift, 1.44, 0.151), Vec3::new(0.10, 0.09, 0.004), srgb(0.85, 0.66, 0.10));
                pipe(m, on(shift + 0.12, 1.64, 0.035), on(shift + 0.12, high, 0.035), 0.016, dark);
                pipe(m, on(shift - 0.10, 0.02, 0.035), on(shift - 0.10, 1.06, 0.035), 0.016, dark);
            }
            // Cooling, above everybody's head.
            k if k < 0.21 => {
                m.of(Finish::Paint).block(on(shift * 0.6, 2.62, 0.17), Vec3::new(0.86, 0.58, 0.30), 0.02, srgb(0.70, 0.70, 0.66));
                for i in 0..8 {
                    m.of(Finish::Paint).cuboid(on(shift * 0.6 - 0.12, 2.40 + i as f32 * 0.063, 0.322), Vec3::new(0.52, 0.020, 0.012), dark);
                }
                for x in [-0.34, 0.34] {
                    m.of(Finish::Paint).cuboid(on(shift * 0.6 + x, 2.30, 0.14), Vec3::new(0.04, 0.05, 0.28), dark);
                }
                pipe(m, on(shift * 0.6 + 0.38, 0.4, 0.03), on(shift * 0.6 + 0.38, 2.34, 0.03), 0.014, dark);
            }
            // A sign: keep out, and why.
            k if k < 0.25 => {
                m.of(Finish::Paint).block(on(shift, 1.85, 0.012), Vec3::new(0.52, 0.38, 0.012), 0.003, srgb(0.86, 0.68, 0.10));
                m.of(Finish::Paint).cuboid(on(shift, 1.95, 0.020), Vec3::new(0.44, 0.09, 0.004), srgb(0.06, 0.06, 0.06));
                for (i, w) in [0.40, 0.32, 0.36].into_iter().enumerate() {
                    m.of(Finish::Paint).cuboid(on(shift, 1.855 - i as f32 * 0.055, 0.020), Vec3::new(w, 0.022, 0.004), srgb(0.10, 0.10, 0.10));
                }
            }
            _ => {}
        }
        return;
    }
    match kind {
        // Pipes under the ceiling, all along the square.
        k if k < 0.22 => {
            pipe(m, on(-1.0, high - 0.42, 0.09), on(1.0, high - 0.42, 0.09), 0.050, rust);
            pipe(m, on(-1.0, high - 0.56, 0.06), on(1.0, high - 0.56, 0.06), 0.028, steel);
        }
        // Fuses.
        k if k < 0.30 => {
            m.of(Finish::Paint).block(on(shift, 1.45, 0.06), Vec3::new(0.50, 0.70, 0.12), 0.010, srgb(0.52, 0.54, 0.52));
            for (i, x) in [-0.14, 0.0, 0.14].into_iter().enumerate() {
                m.of(Finish::Polymer).block(on(shift + x, 1.52, 0.125), Vec3::new(0.08, 0.14, 0.03), 0.006, dark);
                m.of(Finish::Glow).cuboid(on(shift + x, 1.66, 0.123), Vec3::new(0.018, 0.018, 0.010), if i == 1 { srgb(0.9, 0.2, 0.05) } else { srgb(0.15, 0.8, 0.2) });
            }
            pipe(m, on(shift, 1.80, 0.035), on(shift, high - 0.2, 0.035), 0.018, dark);
        }
        // Notices.
        k if k < 0.38 => {
            m.of(Finish::Wood).block(on(shift * 0.8, 1.55, 0.012), Vec3::new(0.90, 0.60, 0.022), 0.004, srgb(0.52, 0.36, 0.20));
            for i in 0..5 {
                let (a, b) = (hash(i, (kind * 9999.0) as i32, 5), hash(i, (kind * 9999.0) as i32, 6));
                let sheet = on(shift * 0.8 - 0.33 + 0.165 * i as f32, 1.50 + 0.12 * a, 0.0255).mul_transform(Transform::from_rotation(Quat::from_rotation_z((b - 0.5) * 0.16)));
                m.of(Finish::Rubber).cuboid(sheet, Vec3::new(0.13, 0.18, 0.002), if i == 3 { srgb(0.80, 0.72, 0.40) } else { srgb(0.78, 0.77, 0.72) });
            }
        }
        // To put fires out with.
        k if k < 0.43 => {
            let red = srgb(0.62, 0.06, 0.05);
            m.of(Finish::Paint).round(on(shift, 0.85, 0.09), 0.065, 0.065, 0.40, 12, red);
            m.of(Finish::Paint).round(on(shift, 1.25, 0.09), 0.065, 0.022, 0.05, 12, red);
            m.of(Finish::Polymer).block(on(shift, 1.33, 0.10), Vec3::new(0.03, 0.05, 0.10), 0.006, dark);
            m.of(Finish::Rubber).bar((on(shift + 0.03, 1.31, 0.10)).translation, (on(shift + 0.085, 0.98, 0.10)).translation, 0.009, 0.009, 6, dark);
            m.of(Finish::Paint).cuboid(on(shift, 1.72, 0.006), Vec3::new(0.18, 0.18, 0.006), red);
        }
        _ => {}
    }
}

/// Dry grass and stones on two by two metres, more of it at the edges
/// where nobody walks.
pub fn litter(m: &mut Model, spot: Vec3, seed: i32, gap: Gap) {
    let h = |k: i32, s: u32| hash(seed, k, s);
    for k in 0..9 {
        let at = spot + Vec3::new(h(k, 81) * 2.0 - 1.0, 0.0, h(k, 82) * 2.0 - 1.0);
        let near = gap(at + Vec3::Y * 0.9);
        let patch = fbm(at.x * 0.3 + 60.0, at.z * 0.3 + 60.0, 0, 2, 83);
        if near < 0.05 || h(k, 84) > if near < 0.5 { 0.62 } else { smooth(0.50, 0.75, patch) * 0.8 } {
            continue;
        }
        let tall = 0.10 + 0.20 * h(k, 85);
        for b in 0..9 {
            let a = (b as f32 + h(k * 16 + b, 86)) / 9.0 * TAU;
            let (out, side) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
            let foot = at + out * 0.03;
            let tip = foot + out * tall * (0.25 + 0.7 * h(k * 16 + b, 87)) + Vec3::Y * tall * (0.7 + 0.5 * h(k * 16 + b, 88));
            let color = srgb(0.46, 0.42, 0.22).lerp(srgb(0.34, 0.38, 0.17), h(k, 89)) * (0.7 + 0.5 * h(k * 16 + b, 90));
            let s = m.of(Finish::Rubber);
            // Lit like the ground it stands on, from either side.
            let i = s.positions.len() as u32;
            for (p, c) in [(foot - side * 0.007, color * 0.45), (foot + side * 0.007, color * 0.45), (tip, color)] {
                s.vertex(p, (Vec3::Y + out * 0.3).normalize(), side, c, Vec2::ZERO);
            }
            s.indices.extend([i, i + 1, i + 2, i, i + 2, i + 1]);
        }
    }
    for k in 0..5 {
        let at = spot + Vec3::new(h(k, 91) * 2.0 - 1.0, 0.0, h(k, 92) * 2.0 - 1.0);
        let size = 0.012 + 0.055 * h(k, 93).powi(3);
        if h(k, 94) < 0.6 && gap(at + Vec3::Y * 0.5) > 0.02 {
            let turn = Quat::from_euler(EulerRot::YXZ, h(k, 95) * TAU, h(k, 96), h(k, 97));
            m.of(Finish::Concrete).block(Transform::from_translation(at + Vec3::Y * size * 0.25).with_rotation(turn), Vec3::new(1.0, 0.7, 1.3) * size, size * 0.25, srgb(0.50, 0.45, 0.38) * (0.7 + 0.5 * h(k, 98)));
        }
    }
}

/// Two beams of steel under a ceiling, a square long.
pub fn beam(m: &mut Model, at: Vec3, along: Vec3) {
    let turn = Transform::from_translation(at).looking_to(along, Vec3::Y);
    let color = srgb(0.36, 0.30, 0.26);
    for (y, wide, tall) in [(-0.012, 0.15, 0.024), (-0.10, 0.022, 0.16), (-0.19, 0.15, 0.024)] {
        m.of(Finish::Paint).cuboid(turn.mul_transform(Transform::from_xyz(0.0, y, 0.0)), Vec3::new(wide, tall, 2.0), color * if y < -0.15 { 1.0 } else { 0.7 });
    }
}

/// The land beyond the walls, whose nearest corner is that far away:
/// fields, hills, and a town that has seen better days.
pub fn beyond(c: &mut Commands, reach: f32, seed: i32, night: bool) {
    let h = |k: i32, s: u32| hash(seed * 131 + k, k, s);
    let mut m = Model::default();

    // Rings of ground, flat near by, hills far off.
    const ROUND: u32 = 96;
    let rings = [reach * 0.4, reach + 10.0, reach + 30.0, reach + 60.0, 150.0, 210.0, 280.0, 360.0, 450.0, 560.0, 700.0];
    let ground = |r: f32, a: f32| {
        let p = Vec2::from_angle(a) * r;
        let far = smooth(130.0, 480.0, r);
        let hill = fbm(p.x * 0.006 + 80.0, p.y * 0.006 + 80.0 + seed as f32 * 7.0, 0, 5, 101);
        Vec3::new(p.x, -0.09 + far * (hill - 0.26).max(0.0) * 150.0, p.y)
    };
    let land = m.of(Finish::Rubber);
    for (k, r) in rings.into_iter().enumerate() {
        for i in 0..=ROUND {
            let a = i as f32 / ROUND as f32 * TAU;
            let p = ground(r, a);
            let (dr, da) = (ground(r + 8.0, a) - ground(r - 8.0, a), ground(r, a + 0.03) - ground(r, a - 0.03));
            let field = fbm(p.x * 0.03 + 99.0, p.z * 0.03 + 99.0, 0, 3, 102);
            let color = srgb(0.60, 0.52, 0.38).lerp(srgb(0.36, 0.38, 0.22), smooth(0.35, 0.65, field) * smooth(reach, reach + 60.0, r)).lerp(srgb(0.28, 0.31, 0.25), smooth(200.0, 420.0, r));
            land.vertex(p, da.cross(dr).normalize_or(Vec3::Y), Vec3::X, color * (0.85 + 0.3 * h(k as i32 * 200 + i as i32, 103)), Vec2::ZERO);
        }
    }
    for (k, i) in (0..rings.len() as u32 - 1).flat_map(|k| (0..ROUND).map(move |i| (k, i))) {
        let v = k * (ROUND + 1) + i;
        land.indices.extend([v, v + 1, v + ROUND + 1, v + 1, v + ROUND + 2, v + ROUND + 1]);
    }

    // Buildings, turned to the walls more or less.
    let count = 26;
    for k in 0..count {
        let a = (k as f32 + 0.7 * h(k, 111)) / count as f32 * TAU;
        let r = reach + 26.0 + 85.0 * h(k, 112);
        let at = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let turn = Quat::from_rotation_y(((-a / (PI / 2.0)).round() + (h(k, 113) - 0.5) * 0.35) * PI / 2.0);
        let base = Transform::from_translation(at).with_rotation(turn);
        let place = |x: f32, y: f32, z: f32| base.mul_transform(Transform::from_xyz(x, y, z));
        let tone = 0.75 + 0.4 * h(k, 114);
        match (h(k, 115) * 10.0) as i32 {
            // A hall with a pitched roof.
            0..=2 => {
                let (w, d, y) = (14.0 + 12.0 * h(k, 116), 22.0 + 16.0 * h(k, 117), 7.0 + 4.0 * h(k, 118));
                let color = srgb(0.52, 0.50, 0.46).lerp(srgb(0.36, 0.42, 0.46), h(k, 119)) * tone;
                m.of(Finish::Concrete).cuboid(place(0.0, y / 2.0, 0.0), Vec3::new(w, y, d), color);
                let gable = [Vec2::new(-w / 2.0 - 0.5, 0.0), Vec2::new(w / 2.0 + 0.5, 0.0), Vec2::new(0.0, w * 0.24)];
                m.of(Finish::Paint).plate(place(0.0, y, 0.0).mul_transform(Transform::from_rotation(Quat::from_rotation_y(PI / 2.0))), &gable, d + 1.0, 0.0, srgb(0.36, 0.24, 0.20) * tone);
            }
            // Chimneys, one or two.
            3 | 4 => {
                for (x, tall) in [(0.0, 34.0 + 14.0 * h(k, 116)), (7.0, 26.0 * h(k, 117).round())] {
                    if tall > 1.0 {
                        m.of(Finish::Brick).round(place(x, 0.0, 0.0), 1.9, 1.15, tall, 14, srgb(0.52, 0.32, 0.25) * tone);
                        for y in [tall - 1.2, tall - 5.0] {
                            m.of(Finish::Paint).round(place(x, y, 0.0), 1.40, 1.34, 1.3, 14, srgb(0.72, 0.68, 0.62));
                        }
                    }
                }
                m.of(Finish::Brick).cuboid(place(2.0, 4.0, 5.0), Vec3::new(20.0, 8.0, 12.0), srgb(0.50, 0.33, 0.27) * tone);
            }
            // Water on legs.
            5 => {
                let y = 17.0 + 5.0 * h(k, 116);
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let foot = base.transform_point(Vec3::new(x * 3.2, 0.0, z * 3.2));
                    m.of(Finish::Paint).bar(foot, base.transform_point(Vec3::new(x * 2.2, y, z * 2.2)), 0.22, 0.18, 6, srgb(0.30, 0.28, 0.26));
                    m.of(Finish::Paint).bar(foot.with_y(y * 0.5), base.transform_point(Vec3::new(-z * 2.7, y * 0.5, x * 2.7)), 0.10, 0.10, 6, srgb(0.30, 0.28, 0.26));
                }
                let tank = [(0.0, 0.0), (3.4, 0.5), (3.6, 5.0), (0.4, 6.8), (0.0, 6.9)];
                m.of(Finish::Paint).lathe(place(0.0, y, 0.0), &tank, 20, srgb(0.44, 0.40, 0.36) * tone);
            }
            // Flats, with windows.
            _ => {
                let floors = 4 + (h(k, 116) * 5.0) as i32;
                let (w, d, y) = (16.0 + 14.0 * h(k, 117), 11.0, floors as f32 * 3.0 + 1.0);
                let color = srgb(0.60, 0.57, 0.52).lerp(srgb(0.54, 0.46, 0.40), h(k, 118)) * tone;
                m.of(Finish::Concrete).cuboid(place(0.0, y / 2.0, 0.0), Vec3::new(d, y, w), color);
                m.of(Finish::Concrete).cuboid(place(0.0, y + 0.15, 0.0), Vec3::new(d + 0.6, 0.5, w + 0.6), color * 0.7);
                m.of(Finish::Concrete).cuboid(place(1.0, y + 1.4, w * 0.2), Vec3::new(3.0, 2.4, 3.4), color * 0.8);
                let across = (w / 3.0) as i32;
                for (f, i, side) in (0..floors).flat_map(|f| (0..across).flat_map(move |i| [(f, i, 1.0f32), (f, i, -1.0)])) {
                    let lights = hash(k * 100 + i, f * 2 + side as i32, 119);
                    let pane = place(side * (d / 2.0 + 0.02), f as f32 * 3.0 + 2.4, (i as f32 + 0.5 - across as f32 / 2.0) * 3.0);
                    if night && lights < 0.16 {
                        m.of(Finish::Glow).cuboid(pane, Vec3::new(0.05, 1.3, 1.4), Vec3::new(0.55, 0.36, 0.14) * (0.5 + 3.0 * lights));
                    } else {
                        m.of(Finish::Glossy).cuboid(pane, Vec3::new(0.05, 1.3, 1.4), srgb(0.13, 0.15, 0.18) * (0.6 + lights));
                    }
                }
            }
        }
    }
    // Trees between them: a trunk, and a crown of a few lumps.
    for k in 0..44 {
        let a = h(k, 121) * TAU;
        let r = reach + 12.0 + 95.0 * h(k, 122);
        let at = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let tall = 6.0 + 6.0 * h(k, 123);
        let green = srgb(0.20, 0.25, 0.12).lerp(srgb(0.30, 0.31, 0.15), h(k, 124));
        m.of(Finish::Wood).bar(at, at + Vec3::Y * tall * 0.5, 0.28, 0.16, 6, srgb(0.26, 0.20, 0.15));
        for b in 0..5 {
            let j = |s: u32| hash(k * 8 + b, 7, s) - 0.5;
            let lump = Vec3::new(j(125) * 3.0, tall * (0.42 + 0.12 * b as f32), j(126) * 3.0);
            m.of(Finish::Rubber).append(&leaves(k * 8 + b, (2.3 - 0.28 * b as f32) * tall / 10.0, green * (0.75 + 0.13 * b as f32)), Transform::from_translation(at + lump));
        }
    }
    c.spawn((Scenery, NoShadow, Drawn::new(m), Transform::default(), Visibility::default()));
}

/// A lump of leaves, dark underneath.
fn leaves(seed: i32, size: f32, color: Vec3) -> Shape {
    let mut s = Shape::default();
    const AROUND: u32 = 9;
    const ROWS: u32 = 6;
    for r in 0..=ROWS {
        for i in 0..=AROUND {
            let (v, u) = (r as f32 / ROWS as f32 * PI, i as f32 / AROUND as f32 * TAU);
            let n = Vec3::new(v.sin() * u.cos(), v.cos(), v.sin() * u.sin());
            let bump = 0.72 + 0.56 * hash((i % AROUND) as i32 + seed * 31, r as i32, 127);
            let light = 0.40 + 0.60 * smooth(-0.7, 0.9, n.y);
            s.vertex(n * size * bump * Vec3::new(1.0, 0.8, 1.0), n, Vec3::X, color * light * (0.7 + 0.6 * hash(i as i32, r as i32 + seed, 128)), Vec2::ZERO);
        }
    }
    for (r, i) in (0..ROWS).flat_map(|r| (0..AROUND).map(move |i| (r, i))) {
        let k = r * (AROUND + 1) + i;
        s.indices.extend([k, k + 1, k + AROUND + 1, k + 1, k + AROUND + 2, k + AROUND + 1]);
    }
    s
}

/// A door for that opening, its middle at the middle: ribbed steel, a
/// striped foot, a handle on either side.
pub fn door(wide: f32, high: f32, color: Vec3) -> Model {
    let mut m = Model::default();
    let at = Transform::from_xyz;
    let p = m.of(Finish::Paint);
    p.block(Transform::IDENTITY, Vec3::new(wide - 0.02, high, 0.09), 0.008, color * 0.80);
    for side in [-1.0, 1.0] {
        // A frame of flat steel round ribs that stand out.
        for (x, y, w, h) in [(0.0, high / 2.0 - 0.07, wide - 0.04, 0.12), (0.0, 0.05, wide - 0.04, 0.09), (0.0, -high / 2.0 + 0.17, wide - 0.04, 0.32), (-wide / 2.0 + 0.08, 0.0, 0.12, high - 0.03), (wide / 2.0 - 0.08, 0.0, 0.12, high - 0.03)] {
            p.block(at(x, y, side * 0.052), Vec3::new(w, h, 0.026), 0.006, color);
        }
        for i in 0..11 {
            let x = -wide / 2.0 + 0.24 + (wide - 0.48) * i as f32 / 10.0;
            p.block(at(x, 0.19, side * 0.047), Vec3::new(0.07, high - 0.62, 0.022), 0.009, color * 0.92);
        }
        // Yellow and black, leaning.
        let n = 12;
        for i in 0..n {
            let step = (wide - 0.10) / n as f32;
            let x = -wide / 2.0 + 0.05 + step * i as f32;
            let (low, tall, z, lean) = (-high / 2.0 + 0.06, 0.20, side * 0.0665, step * 0.45);
            let mut corners = [Vec3::new(x, low, z), Vec3::new(x + step - lean, low, z), Vec3::new(x + step, low + tall, z), Vec3::new(x + lean, low + tall, z)];
            if side < 0.0 {
                corners.reverse();
            }
            p.quad(corners, if i % 2 == 0 { srgb(0.82, 0.62, 0.08) } else { srgb(0.07, 0.07, 0.07) });
        }
    }
    for side in [-1.0, 1.0] {
        m.of(Finish::Steel).block(at(wide / 2.0 - 0.26, 0.05, side * 0.075), Vec3::new(0.16, 0.10, 0.02), 0.004, Vec3::splat(0.35));
        m.of(Finish::Steel).block(at(wide / 2.0 - 0.30, 0.05, side * 0.105), Vec3::new(0.18, 0.026, 0.026), 0.008, Vec3::splat(0.6));
    }
    m
}
