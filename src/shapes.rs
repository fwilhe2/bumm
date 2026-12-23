//! Meshes put together from simple solids, coloured per vertex: plates cut
//! from an outline, and things turned on a lathe. Guns, crates and people
//! are all made of these two.
//!
//! Texture coordinates are in metres, so a plank and a wall wear the same
//! wood at the same size.

use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

#[derive(Default, Clone)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub tangents: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

/// A colour as painted, from sRGB, to the linear values meshes carry.
pub fn srgb(r: f32, g: f32, b: f32) -> Vec3 {
    let c = Color::srgb(r, g, b).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

/// Edges that meet at less than this are one round surface, not a corner.
const ROUND: f32 = 0.75; // the cosine of about 41°

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn vertex(&mut self, position: Vec3, normal: Vec3, tangent: Vec3, color: Vec3, uv: Vec2) -> u32 {
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
        self.tangents.push([tangent.x, tangent.y, tangent.z, 1.0]);
        self.colors.push([color.x, color.y, color.z, 1.0]);
        self.uvs.push(uv.to_array());
        self.positions.len() as u32 - 1
    }

    /// A flat four-sided face, corners counterclockwise as seen, u along
    /// its first edge.
    pub fn quad(&mut self, corners: [Vec3; 4], color: Vec3) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let along = (corners[1] - corners[0]).normalize_or(normal.any_orthonormal_vector());
        let up = normal.cross(along);
        let i = self.positions.len() as u32;
        for c in corners {
            self.vertex(c, normal, along, color, Vec2::new(c.dot(along), -c.dot(up)));
        }
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A flat square that shows a whole picture: for decals and particles.
    pub fn card(&mut self, corners: [Vec3; 4], color: Vec3, alpha: f32) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let along = (corners[1] - corners[0]).normalize_or(Vec3::X);
        let i = self.positions.len() as u32;
        for (c, uv) in corners.into_iter().zip([Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(1.0, 0.0), Vec2::ZERO]) {
            self.vertex(c, normal, along, color, uv);
            self.colors.last_mut().unwrap()[3] = alpha;
        }
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A box of full `size` around `at`, sharp edges.
    pub fn cuboid(&mut self, at: Transform, size: Vec3, color: Vec3) {
        let h = size / 2.0;
        let p = |x: f32, y: f32, z: f32| at.transform_point(Vec3::new(x * h.x, y * h.y, z * h.z));
        for face in [
            [p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)],
            [p(1., -1., -1.), p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.)],
            [p(1., -1., 1.), p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.)],
            [p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)],
            [p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), p(-1., 1., -1.)],
            [p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)],
        ] {
            self.quad(face, color);
        }
    }

    /// A box with every edge planed off by `bevel`: they catch the light.
    pub fn block(&mut self, at: Transform, size: Vec3, bevel: f32, color: Vec3) {
        let (z, y, b) = (size.z / 2.0, size.y / 2.0, bevel.min(size.min_element() * 0.45));
        let outline = [(-z + b, -y), (z - b, -y), (z, -y + b), (z, y - b), (z - b, y), (-z + b, y), (-z, y - b), (-z, -y + b)].map(|(x, y)| Vec2::new(x, y));
        self.plate(at, &outline, size.x, b, color);
    }

    /// A plate sawn out along `outline` and `width` thick across x, its
    /// edges bevelled. The outline is a side view from the right: its x is
    /// forward (−z), its y up, either way round.
    pub fn plate(&mut self, at: Transform, outline: &[Vec2], width: f32, bevel: f32, color: Vec3) {
        let n = outline.len();
        // Clockwise it would be inside out.
        let mut outline = outline.to_vec();
        if (0..n).map(|i| outline[i].perp_dot(outline[(i + 1) % n])).sum::<f32>() < 0.0 {
            outline.reverse();
        }
        let half = width / 2.0;
        let bevel = bevel.min(half * 0.95);
        let out = |i: usize| {
            let d = (outline[(i + 1) % n] - outline[i]).normalize_or(Vec2::X);
            Vec2::new(d.y, -d.x)
        };
        let inner: Vec<Vec2> = (0..n)
            .map(|i| {
                let (a, b) = (out((i + n - 1) % n), out(i));
                outline[i] - (a + b) / (1.0 + a.dot(b)).max(0.35) * bevel
            })
            .collect();
        let place = |x: f32, p: Vec2| at.transform_point(Vec3::new(x, p.y, -p.x));
        let turn = |v: Vec3| (at.rotation * v).normalize_or(Vec3::Y);
        // Where two edges run on into each other the normals do as well.
        let normal = |edge: usize, end: usize| {
            let (mine, other) = (out(edge), out((edge + if end == 0 { n - 1 } else { 1 }) % n));
            if mine.dot(other) > ROUND { (mine + other).normalize() } else { mine }
        };
        let mut run = 0.0;
        for i in 0..n {
            let j = (i + 1) % n;
            let long = outline[i].distance(outline[j]);
            if long < 1e-6 {
                continue;
            }
            // From the left bevel over the edge to the right one.
            let rows = [(-half, inner[i], inner[j]), (-half + bevel, outline[i], outline[j]), (half - bevel, outline[i], outline[j]), (half, inner[i], inner[j])];
            for r in 0..3 {
                let side = r as f32 - 1.0;
                if bevel <= 0.0 && r != 1 {
                    continue;
                }
                let flat = |end: usize| {
                    let n2 = normal(i, end);
                    turn(Vec3::new(side, n2.y, -n2.x))
                };
                let along = turn({
                    let d = outline[j] - outline[i];
                    Vec3::new(0.0, d.y, -d.x)
                });
                let (a, b) = (rows[r], rows[r + 1]);
                let first = self.positions.len() as u32;
                self.vertex(place(a.0, a.1), flat(0), along, color, Vec2::new(run, a.0));
                self.vertex(place(a.0, a.2), flat(1), along, color, Vec2::new(run + long, a.0));
                self.vertex(place(b.0, b.2), flat(1), along, color, Vec2::new(run + long, b.0));
                self.vertex(place(b.0, b.1), flat(0), along, color, Vec2::new(run, b.0));
                self.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            }
            run += long;
        }
        let faces = triangulate(&inner);
        for (x, side) in [(half, 1.0f32), (-half, -1.0)] {
            let first = self.positions.len() as u32;
            for p in &inner {
                self.vertex(place(x, *p), turn(Vec3::X * side), turn(Vec3::NEG_Z * side), color, Vec2::new(p.x * side, -p.y));
            }
            for [a, b, c] in &faces {
                if side > 0.0 {
                    self.indices.extend([first + a, first + b, first + c]);
                } else {
                    self.indices.extend([first + a, first + c, first + b]);
                }
            }
        }
    }

    /// Something turned on a lathe round `at`'s y: `profile` is radius and
    /// height from bottom to top (outside upwards; back down inside for a
    /// tube).
    pub fn lathe(&mut self, at: Transform, profile: &[(f32, f32)], sides: u32, color: Vec3) {
        let points: Vec<Vec2> = profile.iter().map(|p| Vec2::new(p.0, p.1)).collect();
        let out = |i: usize| {
            let d = (points[i + 1] - points[i]).normalize_or(Vec2::Y);
            Vec2::new(d.y, -d.x)
        };
        let widest = points.iter().map(|p| p.x).fold(0.0, f32::max);
        let mut run = 0.0;
        for i in 0..points.len() - 1 {
            let (a, b) = (points[i], points[i + 1]);
            if a.distance(b) < 1e-7 {
                continue;
            }
            let mine = out(i);
            let blend = |other: Option<Vec2>| match other {
                Some(o) if mine.dot(o) > ROUND => (mine + o).normalize(),
                _ => mine,
            };
            let ends = [blend((i > 0).then(|| out(i - 1))), blend((i + 2 < points.len()).then(|| out(i + 1)))];
            let first = self.positions.len() as u32;
            for k in 0..=sides {
                let (sin, cos) = (TAU * k as f32 / sides as f32).sin_cos();
                let around = at.rotation * Vec3::new(-sin, 0.0, -cos);
                for (p, n, v) in [(a, ends[0], run), (b, ends[1], run + a.distance(b))] {
                    let normal = (at.rotation * Vec3::new(cos * n.x, n.y, -sin * n.x)).normalize_or(Vec3::Y);
                    // Seen from the end, a disc carries the texture flat.
                    let uv = if mine.y.abs() > 0.9 { Vec2::new(cos, sin) * p.x } else { Vec2::new(widest * TAU * k as f32 / sides as f32, -v) };
                    self.vertex(at.transform_point(Vec3::new(cos * p.x, p.y, -sin * p.x)), normal, around, color, uv);
                }
            }
            for k in 0..sides {
                let i = first + 2 * k;
                if a.x > 1e-6 {
                    self.indices.extend([i, i + 2, i + 1]);
                }
                if b.x > 1e-6 {
                    self.indices.extend([i + 2, i + 3, i + 1]);
                }
            }
            run += a.distance(b);
        }
    }

    /// A round bar or cone standing on `at`'s origin along its y.
    pub fn round(&mut self, at: Transform, foot: f32, top: f32, height: f32, sides: u32, color: Vec3) {
        self.lathe(at, &[(0.0, 0.0), (foot, 0.0), (top, height), (0.0, height)], sides, color);
    }

    /// A round bar between two points.
    pub fn bar(&mut self, from: Vec3, to: Vec3, foot: f32, top: f32, sides: u32, color: Vec3) {
        self.round(between(from, to), foot, top, from.distance(to), sides, color);
    }

    /// A pipe standing on `at`'s origin: outer and inner radius.
    pub fn tube(&mut self, at: Transform, outer: f32, inner: f32, height: f32, sides: u32, color: Vec3) {
        self.lathe(at, &[(inner, 0.0), (outer, 0.0), (outer, height), (inner, height), (inner, 0.0)], sides, color);
    }

    /// A sausage from one point to another, a radius at each end.
    pub fn sausage(&mut self, from: Vec3, to: Vec3, foot: f32, top: f32, sides: u32, color: Vec3) {
        let long = from.distance(to);
        let mut profile = Vec::new();
        for k in 0..=5 {
            let a = PI / 2.0 * k as f32 / 5.0;
            profile.push((foot * a.sin(), -foot * a.cos()));
        }
        for k in 0..=5 {
            let a = PI / 2.0 * k as f32 / 5.0;
            profile.push((top * a.cos(), long + top * a.sin()));
        }
        self.lathe(between(from, to), &profile, sides, color);
    }

    /// An egg: a ball stretched to these half sizes.
    pub fn egg(&mut self, at: Transform, half: Vec3, color: Vec3) {
        const SIDES: u32 = 18;
        const RINGS: u32 = 11;
        let first = self.positions.len() as u32;
        for r in 0..=RINGS {
            let (y, out) = (PI * r as f32 / RINGS as f32).sin_cos();
            for s in 0..=SIDES {
                let (sin, cos) = (TAU * s as f32 / SIDES as f32).sin_cos();
                let p = Vec3::new(cos * y, out, sin * y);
                let uv = Vec2::new(half.x * TAU * s as f32 / SIDES as f32, half.y * PI * r as f32 / RINGS as f32);
                self.vertex(at.transform_point(p * half), at.rotation * (p / half).normalize_or(Vec3::Y), at.rotation * Vec3::new(-sin, 0.0, cos), color, uv);
            }
        }
        for r in 0..RINGS {
            for s in 0..SIDES {
                let a = first + r * (SIDES + 1) + s;
                let b = a + SIDES + 1;
                self.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }

    /// Adds all of another shape, put somewhere.
    pub fn append(&mut self, other: &Shape, at: Transform) {
        let first = self.positions.len() as u32;
        let turn = |v: &[f32]| at.rotation * Vec3::new(v[0], v[1], v[2]);
        self.positions.extend(other.positions.iter().map(|p| at.transform_point(Vec3::from_array(*p)).to_array()));
        self.normals.extend(other.normals.iter().map(|n| turn(n).to_array()));
        self.tangents.extend(other.tangents.iter().map(|t| turn(t).extend(t[3]).to_array()));
        self.colors.extend(&other.colors);
        self.uvs.extend(&other.uvs);
        self.indices.extend(other.indices.iter().map(|i| i + first));
    }

    pub fn with(mut self, other: &Shape, at: Transform) -> Self {
        self.append(other, at);
        self
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// A frame standing at `from`, its y toward `to`.
pub fn between(from: Vec3, to: Vec3) -> Transform {
    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)))
}

/// Cuts a counterclockwise polygon into triangles, an ear at a time.
fn triangulate(points: &[Vec2]) -> Vec<[u32; 3]> {
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut faces = Vec::new();
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&k| {
            let (ia, ib, ic) = (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
            let (a, b, c) = (points[ia], points[ib], points[ic]);
            turn(a, b, c) > 1e-12
                && !left.iter().any(|&i| i != ia && i != ib && i != ic && turn(a, b, points[i]) >= 0.0 && turn(b, c, points[i]) >= 0.0 && turn(c, a, points[i]) >= 0.0)
        });
        // A sliver has no ear left: any corner will do.
        let k = ear.unwrap_or(0);
        faces.push([left[(k + n - 1) % n] as u32, left[k] as u32, left[(k + 1) % n] as u32]);
        left.remove(k);
    }
    faces.push([left[0] as u32, left[1] as u32, left[2] as u32]);
    faces
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much a closed shape holds: right only if every face points out.
    fn volume(shape: &Shape) -> f32 {
        let p = |i: u32| Vec3::from_array(shape.positions[i as usize]);
        shape.indices.chunks(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0).sum()
    }

    /// Every face's winding agrees with the normals it is lit by.
    fn faces_agree(shape: &Shape) {
        for t in shape.indices.chunks(3) {
            let p = |i: usize| Vec3::from_array(shape.positions[t[i] as usize]);
            let face = (p(1) - p(0)).cross(p(2) - p(0));
            if face.length() < 1e-6 {
                continue;
            }
            let lit = Vec3::from_array(shape.normals[t[0] as usize]);
            assert!(face.normalize().dot(lit) > 0.2, "a face looks away from its normal: {face} {lit}");
        }
    }

    #[test]
    fn solids_are_closed_and_face_outward() {
        let mut cube = Shape::default();
        cube.cuboid(Transform::default(), Vec3::new(1.0, 2.0, 3.0), Vec3::ONE);
        assert!((volume(&cube) - 6.0).abs() < 1e-3);
        let mut block = Shape::default();
        block.block(Transform::default(), Vec3::new(1.0, 2.0, 3.0), 0.01, Vec3::ONE);
        assert!((volume(&block) - 6.0).abs() < 0.03, "{}", volume(&block));
        let mut rod = Shape::default();
        rod.round(Transform::default(), 1.0, 1.0, 2.0, 64, Vec3::ONE);
        assert!((volume(&rod) - TAU).abs() < 0.05, "{}", volume(&rod));
        let mut tube = Shape::default();
        tube.tube(Transform::default(), 1.0, 0.5, 2.0, 64, Vec3::ONE);
        assert!((volume(&tube) - TAU * 0.75).abs() < 0.05, "{}", volume(&tube));
        let mut ball = Shape::default();
        ball.sausage(Vec3::ZERO, Vec3::Y * 1e-4, 1.0, 1.0, 48, Vec3::ONE);
        assert!((volume(&ball) - 4.0 / 3.0 * PI).abs() < 0.15, "{}", volume(&ball));
        let mut egg = Shape::default();
        egg.egg(Transform::default(), Vec3::ONE, Vec3::ONE);
        assert!(volume(&egg) > 3.5);
        for shape in [&cube, &block, &rod, &tube, &ball, &egg] {
            faces_agree(shape);
        }
    }

    #[test]
    fn a_bent_outline_is_cut_right() {
        // An L: concave.
        let l = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)].map(|(x, y)| Vec2::new(x, y));
        let area: f32 = triangulate(&l).iter().map(|t| {
            let [a, b, c] = t.map(|i| l[i as usize]);
            (b - a).perp_dot(c - a) / 2.0
        }).sum();
        assert!((area - 3.0).abs() < 1e-5, "{area}");
        let mut plate = Shape::default();
        plate.plate(Transform::default(), &l, 0.5, 0.0, Vec3::ONE);
        assert!((volume(&plate) - 1.5).abs() < 1e-3, "{}", volume(&plate));
        faces_agree(&plate);
        // The other way round it is the same.
        let mut back = Shape::default();
        back.plate(Transform::default(), &l.into_iter().rev().collect::<Vec<_>>(), 0.5, 0.0, Vec3::ONE);
        assert!((volume(&back) - 1.5).abs() < 1e-3, "{}", volume(&back));
        faces_agree(&back);
    }
}
