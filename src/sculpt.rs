//! Digital clay, after `sculpt.js` in <https://github.com/fwilhe2/tod>: a
//! [`Clay`] is a list of simple volumes that melt into each other (a signed
//! distance field), and [`Clay::shape`] wraps one continuous skin around
//! them, darker where little light gets in. For what is not made of plates
//! and turned parts: people, clothes, gloves.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{shapes::Shape, textures::hash};

pub enum Form {
    /// Between two points, a radius at each.
    Cone(Vec3, Vec3, f32, f32),
    /// Half sizes, and the turn into its own frame.
    Egg(Vec3, Vec3, Quat),
    /// The same, a box with edges this round.
    Slab(Vec3, Vec3, f32, Quat),
}

pub struct Lump {
    form: Form,
    /// How far it melts into what is there already, m.
    melt: f32,
    color: Vec3,
    /// Also on the other side of x = 0.
    both: bool,
    cut: bool,
    middle: Vec3,
    reach: f32,
}

#[derive(Default)]
pub struct Clay {
    pub lumps: Vec<Lump>,
    /// What comes next is on both sides, and of this colour.
    pub both: bool,
    pub color: Vec3,
    /// How deep the folds are, m, and how far apart.
    pub folds: (f32, f32),
}

impl Clay {
    pub fn cone(&mut self, from: Vec3, to: Vec3, foot: f32, top: f32, melt: f32) {
        self.push(Form::Cone(from, to, foot, top), melt, false);
    }
    pub fn egg(&mut self, at: Vec3, half: Vec3, melt: f32) {
        self.push(Form::Egg(at, half, Quat::IDENTITY), melt, false);
    }
    pub fn slab(&mut self, at: Vec3, half: Vec3, round: f32, melt: f32) {
        self.tilted(at, half, round, melt, Quat::IDENTITY);
    }
    pub fn tilted(&mut self, at: Vec3, half: Vec3, round: f32, melt: f32, turn: Quat) {
        self.push(Form::Slab(at, half, round, turn.inverse()), melt, false);
    }
    /// Takes a box away.
    pub fn cut(&mut self, at: Vec3, half: Vec3, round: f32, melt: f32) {
        self.push(Form::Slab(at, half, round, Quat::IDENTITY), melt, true);
    }

    fn push(&mut self, form: Form, melt: f32, cut: bool) {
        let (middle, reach) = match &form {
            Form::Cone(a, b, ra, rb) => ((*a + *b) / 2.0, a.distance(*b) / 2.0 + ra.max(*rb)),
            Form::Egg(at, half, _) => (*at, half.max_element()),
            Form::Slab(at, half, ..) => (*at, half.length()),
        };
        self.lumps.push(Lump { form, melt: melt.max(1e-5), color: self.color, both: self.both, cut, middle, reach });
    }

    /// The distance to the surface, less than 0 inside, and the colour of
    /// the volume that is nearest.
    fn at(&self, p: Vec3) -> (f32, Vec3) {
        let (mut d, mut color, mut nearest) = (1e3f32, Vec3::ONE, 1e3f32);
        for lump in &self.lumps {
            let p = if lump.both { p.with_x(p.x.abs()) } else { p };
            // Too far away to make a difference.
            let near = p.distance(lump.middle) - lump.reach;
            if if lump.cut { near > lump.melt - d } else { near > d + lump.melt } {
                continue;
            }
            let s = match &lump.form {
                Form::Cone(a, b, ra, rb) => {
                    let way = *b - *a;
                    let t = ((p - *a).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    (p - *a - way * t).length() - (ra + (rb - ra) * t)
                }
                Form::Egg(at, half, turn) => {
                    let q = *turn * (p - *at);
                    let (k0, k1) = ((q / *half).length(), (q / (*half * *half)).length());
                    if k1 < 1e-6 { -half.min_element() } else { k0 * (k0 - 1.0) / k1 }
                }
                Form::Slab(at, half, round, turn) => {
                    let q = (*turn * (p - *at)).abs() - (*half - Vec3::splat(*round));
                    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
                }
            };
            if lump.cut {
                let h = (lump.melt - (d + s).abs()).max(0.0) / lump.melt;
                d = d.max(-s) + h * h * lump.melt * 0.25;
            } else {
                let h = (lump.melt - (d - s).abs()).max(0.0) / lump.melt;
                d = d.min(s) - h * h * lump.melt * 0.25;
                // Where two colours meet, the edge is a little soft: hard, it
                // would show the cells.
                color = color.lerp(lump.color, ((nearest - s) / 0.0024 + 0.5).clamp(0.0, 1.0));
                nearest = nearest.min(s);
            }
        }
        let (deep, apart) = self.folds;
        if deep > 0.0 && d.abs() < 4.0 * deep {
            let q = p / apart;
            // Cloth folds across the limb rather than along it.
            d -= deep * (wobble(q * Vec3::new(0.8, 1.7, 0.8)) + 0.45 * wobble(q * 2.6 + 9.0));
        }
        (d, color)
    }

    /// The skin, one point in each cell the surface goes through.
    pub fn shape(&self, cell: f32) -> Shape {
        let (mut min, mut max) = (Vec3::splat(1e3), Vec3::splat(-1e3));
        for lump in self.lumps.iter().filter(|l| !l.cut) {
            for m in [lump.middle, if lump.both { lump.middle * Vec3::new(-1.0, 1.0, 1.0) } else { lump.middle }] {
                (min, max) = (min.min(m - lump.reach), max.max(m + lump.reach));
            }
        }
        let min = min - 2.0 * cell;
        let size = ((max + 2.0 * cell - min) / cell).ceil().as_uvec3() + 1;
        let (sx, sy, sz) = (size.x as usize, size.y as usize, size.z as usize);
        let index = |x: usize, y: usize, z: usize| x + y * sx + z * sx * sy;
        let place = |x: usize, y: usize, z: usize| min + Vec3::new(x as f32, y as f32, z as f32) * cell;

        // Only blocks that the surface can go through are looked at closely.
        const BLOCK: usize = 4;
        let skip = BLOCK as f32 * cell * 1.4 + 2.0 * self.folds.0;
        let mut grid = vec![0f32; sx * sy * sz];
        for (bz, by, bx) in (0..sz).step_by(BLOCK).flat_map(|z| (0..sy).step_by(BLOCK).flat_map(move |y| (0..sx).step_by(BLOCK).map(move |x| (z, y, x)))) {
            let middle = self.at(place(bx, by, bz) + BLOCK as f32 * cell / 2.0).0;
            for (z, y, x) in (bz..(bz + BLOCK).min(sz)).flat_map(|z| (by..(by + BLOCK).min(sy)).flat_map(move |y| (bx..(bx + BLOCK).min(sx)).map(move |x| (z, y, x)))) {
                grid[index(x, y, z)] = if middle.abs() > skip { middle } else { self.at(place(x, y, z)).0 };
            }
        }

        let mut points: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
        let mut point_of = vec![u32::MAX; grid.len()];
        for (z, y, x) in (0..sz - 1).flat_map(|z| (0..sy - 1).flat_map(move |y| (0..sx - 1).map(move |x| (z, y, x)))) {
            let corner = |c: usize| grid[index(x + (c & 1), y + (c >> 1 & 1), z + (c >> 2))];
            let inside = (0..8).filter(|c| corner(*c) < 0.0).count();
            if inside == 0 || inside == 8 {
                continue;
            }
            // Amid where the cell's edges cross the surface.
            let (mut sum, mut hits) = (Vec3::ZERO, 0.0);
            for c in 0..8 {
                for (axis, way) in [(1, Vec3::X), (2, Vec3::Y), (4, Vec3::Z)] {
                    let (a, b) = (corner(c), corner(c | axis));
                    if c & axis == 0 && (a < 0.0) != (b < 0.0) {
                        sum += Vec3::new((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2) as f32) + way * (a / (a - b));
                        hits += 1.0;
                    }
                }
            }
            let mut p = place(x, y, z) + sum / hits * cell;
            let e = cell * 0.3;
            let slope = |v: Vec3| self.at(p + v * e).0 * v;
            let n = (slope(Vec3::new(1.0, -1.0, -1.0)) + slope(Vec3::new(-1.0, -1.0, 1.0)) + slope(Vec3::new(-1.0, 1.0, -1.0)) + slope(Vec3::ONE)).normalize_or(Vec3::Y);
            // The middle rounds things off: back onto the surface.
            let (off, color) = self.at(p);
            p -= n * off.clamp(-cell / 2.0, cell / 2.0);
            point_of[index(x, y, z)] = points.len() as u32;
            points.push((p, n, color * self.open(p, n)));
        }

        // Each edge of the grid that crosses it joins the cells around.
        let mut faces: Vec<[u32; 3]> = Vec::new();
        for (z, y, x) in (1..sz - 1).flat_map(|z| (1..sy - 1).flat_map(move |y| (1..sx - 1).map(move |x| (z, y, x)))) {
            let here = grid[index(x, y, z)] < 0.0;
            let of = |a: usize, b: usize, c: usize| point_of[index(x - a, y - b, z - c)];
            for (there, [a, b, c, d]) in [
                (index(x + 1, y, z), [of(0, 1, 1), of(0, 0, 1), of(0, 0, 0), of(0, 1, 0)]),
                (index(x, y + 1, z), [of(1, 0, 1), of(1, 0, 0), of(0, 0, 0), of(0, 0, 1)]),
                (index(x, y, z + 1), [of(1, 1, 0), of(0, 1, 0), of(0, 0, 0), of(1, 0, 0)]),
            ] {
                if here == (grid[there] < 0.0) || [a, b, c, d].contains(&u32::MAX) {
                    continue;
                }
                for [p, q, r] in [[a, b, c], [a, c, d]] {
                    faces.push(if here { [p, q, r] } else { [p, r, q] });
                }
            }
        }

        // Cloth lies on from the side each face looks to.
        let mut shape = Shape::default();
        let mut known: HashMap<(u32, u8), u32> = HashMap::new();
        for face in faces {
            let [a, b, c] = face.map(|i| points[i as usize].0);
            let n = (b - a).cross(c - a).abs();
            let side = if n.x > n.y && n.x > n.z { 0 } else if n.y > n.z { 1 } else { 2 };
            for i in face {
                let to = *known.entry((i, side)).or_insert_with(|| {
                    let (p, n, color) = points[i as usize];
                    let (along, uv) = match side {
                        0 => (Vec3::Z, Vec2::new(p.z, -p.y)),
                        1 => (Vec3::X, Vec2::new(p.x, p.z)),
                        _ => (Vec3::X, Vec2::new(p.x, -p.y)),
                    };
                    shape.vertex(p, n, (along - n * along.dot(n)).normalize_or(Vec3::X), color, uv)
                });
                shape.indices.push(to);
            }
        }
        shape
    }

    /// How much light gets to a point of the surface: less in creases.
    fn open(&self, p: Vec3, n: Vec3) -> f32 {
        let far = 0.05f32.min(self.lumps.iter().map(|l| l.reach).fold(0.0, f32::max) * 0.35);
        let shut: f32 = (1..=4)
            .map(|i| {
                let h = far * (i as f32 / 4.0).powf(1.5);
                (1.0 - self.at(p + n * h).0.max(0.0) / h).max(0.0)
            })
            .sum();
        0.25 + 0.75 * (1.0 - shut / 4.0).max(0.0).powf(1.3)
    }
}

/// Smooth chance in space, −1 to 1.
fn wobble(p: Vec3) -> f32 {
    let base = p.floor();
    let f = p - base;
    let f = f * f * (3.0 - 2.0 * f);
    let i = base.as_ivec3();
    let at = |x: i32, y: i32, z: i32| hash(i.x + x, i.y + y, (i.z + z) as u32) * 2.0 - 1.0;
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let layer = |z: i32| mix(mix(at(0, 0, z), at(1, 0, z), f.x), mix(at(0, 1, z), at(1, 1, z), f.x), f.y);
    mix(layer(0), layer(1), f.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_of_clay_is_a_ball_and_closed() {
        let mut clay = Clay { color: Vec3::ONE, ..default() };
        clay.egg(Vec3::X, Vec3::splat(0.1), 0.0);
        let shape = clay.shape(0.01);
        assert!(shape.indices.len() > 1000);
        let mut edges: HashMap<[[i32; 3]; 2], i32> = HashMap::new();
        for face in shape.indices.chunks(3) {
            let p = [0, 1, 2].map(|k| Vec3::from_array(shape.positions[face[k] as usize]));
            let n = Vec3::from_array(shape.normals[face[0] as usize]);
            assert!((p[0].distance(Vec3::X) - 0.1).abs() < 0.002);
            assert!((p[1] - p[0]).cross(p[2] - p[0]).dot(n) >= -1e-9, "a face looks inside");
            let key = |v: Vec3| (v * 1e5).round().as_ivec3().to_array();
            for k in 0..3 {
                let (a, b) = (key(p[k]), key(p[(k + 1) % 3]));
                if a == b {
                    continue;
                }
                *edges.entry(if a < b { [a, b] } else { [b, a] }).or_default() += if a < b { 1 } else { -1 };
            }
        }
        assert!(edges.values().all(|n| *n == 0), "it has a hole");
    }
}
