//! What things are made of, to the eye. A [`Model`] is a few shapes, each
//! with a [`Finish`]; whatever carries [`Drawn`] gets its meshes and
//! materials here, when there is a window to draw them in. Without one (the
//! tests) nothing happens and nothing is missed.

use std::{collections::HashMap, sync::Arc};

use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, math::Affine2, prelude::*};

use crate::{
    shapes::Shape,
    textures::{fbm, hash, noise, normals, tiling},
};

/// A material, shared by everything that wears it; its colour comes from
/// the shapes' vertices.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Finish {
    /// Painted sheet metal, scratched here and there.
    Paint,
    Concrete,
    Brick,
    /// Sawn boards, the grain along u.
    Wood,
    /// The yard's floor and the land around it.
    Tarmac,
    Sand,
    /// Blued and parkerised: barrels, bolts, slides.
    Gunmetal,
    /// Bare bright steel.
    Steel,
    Brass,
    /// Grips, stocks, magazines.
    Polymer,
    Rubber,
    Cloth,
    Skin,
    /// Shiny and smooth: a melon, a football, a bottle.
    Glossy,
    Glass,
    /// Lights itself.
    Glow,
    /// The soft shadow right under something, on a card.
    Shade,
}

const ALL: [Finish; 17] = [
    Finish::Paint,
    Finish::Concrete,
    Finish::Brick,
    Finish::Wood,
    Finish::Tarmac,
    Finish::Sand,
    Finish::Gunmetal,
    Finish::Steel,
    Finish::Brass,
    Finish::Polymer,
    Finish::Rubber,
    Finish::Cloth,
    Finish::Skin,
    Finish::Glossy,
    Finish::Glass,
    Finish::Glow,
    Finish::Shade,
];

/// Shapes by finish.
#[derive(Default, Clone)]
pub struct Model(pub Vec<(Finish, Shape)>);

impl Model {
    /// The shape of this finish, to add to.
    pub fn of(&mut self, finish: Finish) -> &mut Shape {
        if let Some(i) = self.0.iter().position(|(f, _)| *f == finish) {
            return &mut self.0[i].1;
        }
        self.0.push((finish, Shape::default()));
        &mut self.0.last_mut().unwrap().1
    }

    pub fn one(finish: Finish, shape: Shape) -> Self {
        Self(vec![(finish, shape)])
    }
}

/// To be drawn, on whatever it is put. Things that share the model share
/// its meshes, and are drawn together.
#[derive(Component, Clone)]
pub struct Drawn(pub Arc<Model>);

impl Drawn {
    pub fn new(model: Model) -> Self {
        Self(Arc::new(model))
    }
}

/// What is drawn in its place from further away than [`FAR`].
#[derive(Component, Clone)]
pub struct Faraway(pub Arc<Model>);

/// m: closer, one sees the pouches.
const FAR: f32 = 14.0;

/// Casts no shadow: what is held right before the eye.
#[derive(Component)]
pub struct NoShadow;

#[derive(Resource, Default)]
struct Cache {
    finishes: HashMap<Finish, Handle<StandardMaterial>>,
    /// By the model's address; the model is kept so that stays its own.
    models: HashMap<usize, (Arc<Model>, Vec<(Finish, Handle<Mesh>)>)>,
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cache>().add_systems(PreStartup, finish).add_systems(PostUpdate, draw.before(bevy::transform::TransformSystems::Propagate));
    }
}

fn draw(mut commands: Commands, drawn: Query<(Entity, &Drawn, Option<&Faraway>, Has<NoShadow>), Changed<Drawn>>, mut cache: ResMut<Cache>, mut meshes: ResMut<Assets<Mesh>>) {
    let cache = &mut *cache;
    for (entity, Drawn(near), far, no_shadow) in &drawn {
        let ranges = match far {
            None => [Some((near, None)), None],
            Some(Faraway(far)) => [Some((near, Some(VisibilityRange::abrupt(0.0, FAR)))), Some((far, Some(VisibilityRange::abrupt(FAR, 2000.0))))],
        };
        for (model, range) in ranges.into_iter().flatten() {
        let (_, parts) = cache.models.entry(Arc::as_ptr(model) as usize).or_insert_with(|| {
            let parts = model.0.iter().filter(|(_, s)| !s.is_empty()).map(|(f, s)| (*f, meshes.add(s.clone().mesh()))).collect();
            (model.clone(), parts)
        });
        commands.entity(entity).insert_if_new(Visibility::default()).with_children(|children| {
            for (finish, mesh) in parts {
                let mut part = children.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(cache.finishes[finish].clone())));
                if no_shadow || matches!(finish, Finish::Glass | Finish::Glow | Finish::Shade) {
                    part.insert(NotShadowCaster);
                }
                if let Some(range) = &range {
                    part.insert(range.clone());
                }
            }
        });
        }
    }
    // A model worn by nothing any more goes, or every plank ever splintered
    // would stay.
    if cache.models.len() > 400 {
        cache.models.retain(|_, (model, _)| Arc::strong_count(model) > 1);
    }
}

/// Nothing but a round spot that fades toward its rim.
fn soft(power: f32) -> Image {
    tiling(64, true, |x, y| {
        let r = (Vec2::new(x as f32, y as f32) - 31.5).length() / 31.0;
        [1.0, 1.0, 1.0, (1.0 - r).clamp(0.0, 1.0).powf(power)]
    })
}

/// Bricks: how far into the mortar a point is, 0 to 1, and which brick.
fn brick(x: usize, y: usize, size: usize) -> (f32, i32) {
    let (rows, across) = (24, 8);
    let row = y * rows / size;
    let v = (y * rows) as f32 / size as f32 - row as f32;
    let u = (x * across) as f32 / size as f32 + if row.is_multiple_of(2) { 0.0 } else { 0.5 };
    let col = u.floor() as i32 % across as i32;
    let edge = ((u.fract() - 0.5).abs() * 2.0 * 0.25 / (1.0 / 12.0)).max(0.0);
    let d = (1.0 - (v - 0.5).abs() * 2.0).min((0.25 / (1.0 / 12.0)) - edge);
    (((0.16 - d) / 0.16).clamp(0.0, 1.0), row as i32 * 31 + col)
}

fn finish(mut cache: ResMut<Cache>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    const N: usize = 512;
    let f = |v: usize| v as f32 / N as f32;
    // Each works itself out on its own thread: they take a while.
    let mut textures: HashMap<Finish, (Option<Image>, Option<Image>)> = HashMap::new();
    std::thread::scope(|scope| {
        let grey = |v: f32| [v, v, v, 1.0];
        let concrete = scope.spawn(move || {
            // Stains, shuttering marks, pores.
            let height = move |x: usize, y: usize| {
                let pore = (hash(x as i32 / 2, y as i32 / 2, 31) - 0.985).max(0.0) * 60.0;
                0.6 * fbm(f(x) * 8.0, f(y) * 8.0, 8, 5, 1) - pore.min(1.0) * 0.5
            };
            let image = tiling(N, true, |x, y| {
                let stain = fbm(f(x) * 3.0, f(y) * 3.0, 3, 5, 9);
                let fine = noise(f(x) * 180.0, f(y) * 180.0, 180, 4);
                grey(0.66 + 0.30 * stain + 0.07 * fine + 0.12 * (height(x, y) - 0.3))
            });
            (image, normals(N, 2.5, height))
        });
        let bricks = scope.spawn(move || {
            // Two metres of wall, or one sees it repeat.
            const N: usize = 1024;
            let f = |v: usize| v as f32 / N as f32;
            // Chipped edges: the joints wander into the bricks here and there.
            let joint = move |x: usize, y: usize| {
                let (mortar, which) = brick(x, y, N);
                let chip = ((fbm(f(x) * 70.0, f(y) * 70.0, 70, 3, 11) - 0.70) * 5.0 + mortar * 0.6).clamp(0.0, 1.0);
                (mortar.max(chip * 0.55), which)
            };
            let height = move |x: usize, y: usize| (1.0 - joint(x, y).0) * (0.75 + 0.35 * fbm(f(x) * 48.0, f(y) * 48.0, 48, 3, 3));
            let image = tiling(N, true, |x, y| {
                let (mortar, which) = joint(x, y);
                // Every brick its own: most alike, some burnt dark, some pale.
                let (a, b) = (hash(which, 5, 7), hash(which, 6, 7));
                let burnt = if a > 0.93 { 0.74 } else if a < 0.06 { 1.14 } else { 1.0 };
                let tone = (0.74 + 0.22 * b) * burnt + 0.24 * (fbm(f(x) * 60.0, f(y) * 60.0, 60, 3, 8) - 0.5);
                let clay = Vec3::new(1.0, 0.86 + 0.18 * hash(which, 8, 7), 0.84 + 0.12 * b) * tone;
                // White bloom of salt in patches.
                let salt = ((fbm(f(x) * 5.0, f(y) * 5.0, 5, 4, 12) - 0.60) * 4.0).clamp(0.0, 0.35);
                let c = clay.lerp(Vec3::new(0.95, 1.30, 1.45) * 0.62, mortar).lerp(Vec3::new(0.95, 1.15, 1.25), salt);
                [c.x, c.y, c.z, 1.0]
            });
            (image, normals(N, 5.0, height))
        });
        let wood = scope.spawn(move || {
            // Long fibres, rings that wander along them, a knot or two.
            let grain = move |x: usize, y: usize| {
                let bend = noise(f(x) * 3.0, f(y) * 6.0, 0, 3) * 0.05 * (f(x) * std::f32::consts::PI).sin();
                let rings = ((f(y) + bend) * 90.0 + 5.0 * noise(f(x) * 2.0, f(y) * 12.0, 0, 7) * (f(x) * std::f32::consts::PI).sin()).sin() * 0.5 + 0.5;
                let fibre = noise(f(x) * 12.0, f(y) * 256.0, 0, 5);
                0.55 * rings.powi(2) + 0.45 * fibre
            };
            let image = tiling(N, true, |x, y| {
                let g = grain(x, y);
                let tone = 0.95 - 0.20 * g - 0.10 * fbm(f(x) * 4.0, f(y) * 4.0, 4, 3, 2);
                [tone, tone * (1.0 - 0.05 * g), tone * (1.0 - 0.12 * g), 1.0]
            });
            (image, normals(N, 1.6, grain))
        });
        let tarmac = scope.spawn(move || {
            let stones = move |x: usize, y: usize| noise(f(x) * 150.0, f(y) * 150.0, 150, 1) * 0.7 + noise(f(x) * 70.0, f(y) * 70.0, 70, 2) * 0.3;
            let image = tiling(N, true, |x, y| {
                let patch = fbm(f(x) * 3.0, f(y) * 3.0, 3, 5, 12);
                grey(0.52 + 0.38 * patch + 0.24 * (stones(x, y) - 0.5))
            });
            (image, normals(N, 2.2, stones))
        });
        let sand = scope.spawn(move || {
            let ripple = move |x: usize, y: usize| {
                let wave = (f(x) * std::f32::consts::TAU * 6.0 + 5.0 * fbm(f(x) * 4.0, f(y) * 4.0, 4, 3, 6)).sin() * 0.5 + 0.5;
                0.5 * wave + 0.4 * fbm(f(x) * 10.0, f(y) * 10.0, 10, 5, 3) + 0.25 * noise(f(x) * 200.0, f(y) * 200.0, 200, 4)
            };
            let image = tiling(N, true, |x, y| {
                let t = 0.72 + 0.22 * fbm(f(x) * 5.0, f(y) * 5.0, 5, 5, 8) + 0.12 * (ripple(x, y) - 0.5);
                [t, t * 0.985, t * 0.96, 1.0]
            });
            (image, normals(N, 3.0, ripple))
        });
        let paint = scope.spawn(move || {
            // Mostly even; where it is worn, small chips and fine scratches.
            let wear = move |x: usize, y: usize| {
                let worn = ((fbm(f(x) * 5.0, f(y) * 5.0, 5, 3, 41) - 0.48) * 3.5).clamp(0.0, 1.0);
                let chips = ((fbm(f(x) * 46.0, f(y) * 46.0, 46, 3, 42) - 0.66) * 14.0).clamp(0.0, 1.0);
                let lines = ((noise(f(x) * 14.0 + f(y) * 3.0, f(y) * 230.0, 0, 43) - 0.93) * 16.0).clamp(0.0, 1.0);
                (chips * worn + lines * worn * 0.4).min(1.0)
            };
            let image = tiling(N, true, |x, y| {
                let w = wear(x, y);
                let dirt = 0.82 + 0.20 * fbm(f(x) * 4.0, f(y) * 4.0, 4, 5, 44) + 0.05 * (noise(f(x) * 170.0, f(y) * 170.0, 170, 45) - 0.5);
                let bare = Vec3::new(0.50, 0.42, 0.36);
                let c = Vec3::splat(dirt).lerp(bare, w * 0.65);
                [c.x, c.y, c.z, 1.0]
            });
            (image, normals(N, 1.2, move |x, y| 0.4 * noise(f(x) * 60.0, f(y) * 60.0, 60, 46) - wear(x, y)))
        });
        let cloth = scope.spawn(move || {
            let weave = move |x: usize, y: usize| {
                let t = std::f32::consts::TAU * 85.0;
                (f(x) * t).sin() * (f(y) * t).sin() * 0.035 + 0.88 * fbm(f(x) * 6.0, f(y) * 6.0, 6, 4, 13)
            };
            let image = tiling(N, true, |x, y| {
                // A few blotches: work clothes, or camouflage.
                let blotch = ((fbm(f(x) * 4.0, f(y) * 4.0, 4, 4, 17) - 0.5) * 5.0).clamp(-1.0, 1.0);
                grey(0.86 + 0.07 * blotch + 0.10 * (weave(x, y) - 0.4))
            });
            (image, normals(N, 1.4, weave))
        });
        let polymer = scope.spawn(move || {
            let fine = move |x: usize, y: usize| noise(f(x) * 170.0, f(y) * 170.0, 170, 51);
            normals(N, 0.8, fine)
        });
        let metal = scope.spawn(move || {
            // Handled: brighter where fingers and holsters rub.
            tiling(N, true, |x, y| grey(0.84 + 0.22 * fbm(f(x) * 7.0, f(y) * 7.0, 7, 5, 61) + 0.05 * noise(f(x) * 4.0, f(y) * 200.0, 0, 62)))
        });
        textures.insert(Finish::Shade, (Some(soft(1.6)), None));
        for (finish, job) in [
            (Finish::Concrete, concrete),
            (Finish::Brick, bricks),
            (Finish::Wood, wood),
            (Finish::Tarmac, tarmac),
            (Finish::Sand, sand),
            (Finish::Paint, paint),
            (Finish::Cloth, cloth),
        ] {
            let (image, normal) = job.join().unwrap();
            textures.insert(finish, (Some(image), Some(normal)));
        }
        textures.insert(Finish::Polymer, (None, Some(polymer.join().unwrap())));
        textures.insert(Finish::Gunmetal, (Some(metal.join().unwrap()), None));
    });

    for finish in ALL {
        // Metres one tile covers, roughness, metal, how much it reflects.
        let (tile, rough, metal, reflect) = match finish {
            Finish::Paint => (1.3, 0.48, 0.0, 0.5),
            Finish::Concrete => (3.0, 0.92, 0.0, 0.3),
            Finish::Brick => (2.0, 0.94, 0.0, 0.25),
            Finish::Wood => (1.2, 0.78, 0.0, 0.3),
            Finish::Tarmac => (4.0, 0.95, 0.0, 0.25),
            Finish::Sand => (5.0, 0.97, 0.0, 0.2),
            Finish::Gunmetal => (0.12, 0.40, 0.85, 0.5),
            Finish::Steel => (0.5, 0.26, 1.0, 0.5),
            Finish::Brass => (0.5, 0.24, 1.0, 0.5),
            Finish::Polymer => (0.06, 0.62, 0.0, 0.42),
            Finish::Rubber => (0.5, 0.86, 0.0, 0.3),
            Finish::Cloth => (0.22, 0.95, 0.0, 0.2),
            Finish::Skin => (0.5, 0.58, 0.0, 0.4),
            Finish::Glossy => (0.5, 0.18, 0.0, 0.5),
            Finish::Glass => (1.0, 0.05, 0.0, 0.6),
            Finish::Glow | Finish::Shade => (1.0, 1.0, 0.0, 0.0),
        };
        let (color, normal) = textures.remove(&finish).unwrap_or_default();
        let material = StandardMaterial {
            base_color: if finish == Finish::Glass { Color::srgba(0.75, 0.88, 0.86, 0.22) } else { Color::WHITE },
            base_color_texture: color.map(|i| images.add(i)),
            normal_map_texture: normal.map(|i| images.add(i)),
            uv_transform: Affine2::from_scale(Vec2::splat(1.0 / tile)),
            perceptual_roughness: rough,
            metallic: metal,
            reflectance: reflect,
            alpha_mode: if matches!(finish, Finish::Glass | Finish::Shade) { AlphaMode::Blend } else { AlphaMode::Opaque },
            unlit: matches!(finish, Finish::Glow | Finish::Shade),
            ..default()
        };
        cache.finishes.insert(finish, materials.add(material));
    }
}
