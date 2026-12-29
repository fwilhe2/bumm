//! Things to knock about: what each weighs, what it is made of, and how it
//! ends. Crates splinter, melons burst, petrol burns and goes up, and a gas
//! bottle with a hole in it flies off before it does.
//!
//! A new thing is a [`Kind`], a line in [`Kind::make`] and a shape in
//! [`shape`].

use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, TAU},
    sync::{Arc, LazyLock, Mutex},
};

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    harm::{Blast, Harming, How, Hurt, Layer, Solid, Surface},
    look::{Drawn, Finish, Model},
    shapes::{Shape, srgb},
    sound::{Play, Sound},
    textures::hash,
    tools::Dice,
};

#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Crate,
    Drum,
    Fuel,
    Gas,
    Block,
    Cinder,
    Plank,
    Pallet,
    Tyre,
    Melon,
    Bottle,
    Can,
    Ball,
    Cone,
    Table,
    Gong,
    Grenade,
}

/// A thing in numbers.
struct Make {
    collider: Collider,
    /// kg.
    mass: f32,
    solid: Solid,
    friction: f32,
    bounce: f32,
    /// What it takes, on a person's scale of 100, and the fastest knock it
    /// survives, m/s. Without one it lasts for ever.
    fragile: Option<(f32, f32)>,
}

impl Kind {
    fn make(self) -> Make {
        let make = |collider, mass, solid, friction, bounce, fragile| Make { collider, mass, solid, friction, bounce, fragile };
        use Surface::*;
        match self {
            Kind::Crate => make(Collider::cuboid(0.8, 0.8, 0.8), 24.0, Solid::hollow(Wood, 0.022), 0.55, 0.1, Some((95.0, 9.0))),
            Kind::Drum => make(Collider::cylinder(0.29, 0.88), 17.0, Solid::hollow(Steel, 0.0009), 0.45, 0.2, None),
            Kind::Fuel => make(Collider::cylinder(0.29, 0.88), 38.0, Solid::hollow(Steel, 0.0009), 0.45, 0.1, Some((75.0, 10.5))),
            Kind::Gas => make(Collider::cylinder(0.15, 0.62), 14.0, Solid::hollow(Steel, 0.0012), 0.45, 0.2, Some((140.0, 17.0))),
            Kind::Block => make(Collider::cuboid(1.0, 0.5, 0.5), 560.0, Solid::of(Concrete), 0.75, 0.0, None),
            Kind::Cinder => make(Collider::cuboid(0.39, 0.19, 0.19), 13.0, Solid::hollow(Concrete, 0.012), 0.7, 0.0, None),
            Kind::Plank => make(Collider::cuboid(2.4, 0.045, 0.2), 9.0, Solid::of(Wood), 0.6, 0.1, None),
            Kind::Pallet => make(Collider::cuboid(1.2, 0.14, 0.8), 19.0, Solid::hollow(Wood, 0.02), 0.6, 0.05, Some((160.0, 14.0))),
            Kind::Tyre => make(Collider::cylinder(0.33, 0.2), 9.0, Solid::hollow(Rubber, 0.012), 0.9, 0.55, None),
            Kind::Melon => make(Collider::sphere(0.14), 5.0, Solid::of(Fruit), 0.5, 0.15, Some((3.0, 4.6))),
            Kind::Bottle => make(Collider::cylinder(0.037, 0.28), 0.6, Solid::hollow(Glass, 0.004), 0.4, 0.1, Some((1.0, 3.6))),
            Kind::Can => make(Collider::cylinder(0.034, 0.116), 0.36, Solid::hollow(Steel, 0.0003), 0.4, 0.2, None),
            Kind::Ball => make(Collider::sphere(0.11), 0.43, Solid::hollow(Rubber, 0.003), 0.6, 0.78, None),
            Kind::Cone => make(Collider::cone(0.19, 0.5), 2.4, Solid::hollow(Rubber, 0.006), 0.8, 0.2, None),
            Kind::Table => {
                let leg = |x: f32, z: f32| (Vec3::new(x, -0.05, z), Quat::IDENTITY, Collider::cuboid(0.07, 0.7, 0.07));
                let parts = vec![(Vec3::new(0.0, 0.33, 0.0), Quat::IDENTITY, Collider::cuboid(1.8, 0.05, 0.8)), leg(0.8, 0.32), leg(-0.8, 0.32), leg(0.8, -0.32), leg(-0.8, -0.32)];
                make(Collider::compound(parts), 27.0, Solid::of(Wood), 0.6, 0.05, None)
            }
            Kind::Gong => make(Collider::cylinder(0.24, 0.016), 22.0, Solid::of(Steel), 0.4, 0.2, None),
            Kind::Grenade => make(Collider::capsule(0.032, 0.03), 0.4, Solid::of(Steel), 0.6, 0.35, None),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Crate => "crate",
            Kind::Drum => "empty drum",
            Kind::Fuel => "petrol drum",
            Kind::Gas => "gas bottle",
            Kind::Block => "concrete block",
            Kind::Cinder => "cinder block",
            Kind::Plank => "plank",
            Kind::Pallet => "pallet",
            Kind::Tyre => "tyre",
            Kind::Melon => "melon",
            Kind::Bottle => "bottle",
            Kind::Can => "can",
            Kind::Ball => "football",
            Kind::Cone => "traffic cone",
            Kind::Table => "table",
            Kind::Gong => "steel plate",
            Kind::Grenade => "grenade",
        }
    }

    /// From its middle to the ground it stands on, m.
    pub fn half_height(self) -> f32 {
        match self {
            Kind::Crate => 0.4,
            Kind::Drum | Kind::Fuel => 0.44,
            Kind::Gas => 0.31,
            Kind::Block => 0.25,
            Kind::Cinder => 0.095,
            Kind::Plank => 0.0225,
            Kind::Pallet => 0.07,
            Kind::Tyre => 0.1,
            Kind::Melon => 0.14,
            Kind::Bottle => 0.14,
            Kind::Can => 0.058,
            Kind::Ball => 0.11,
            Kind::Cone => 0.25,
            Kind::Table => 0.4,
            Kind::Gong => 0.24,
            Kind::Grenade => 0.05,
        }
    }
}

/// Breaks when this is used up.
#[derive(Component, Clone, Copy, Debug)]
pub struct Fragile {
    left: f32,
    knock: f32,
}

/// Goes up when the time is over; burns until then, if it `burns`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Fuse {
    pub left: f32,
    pub burns: bool,
    pub by: Option<Entity>,
}

/// Gas streams out of a hole and drives the bottle along.
#[derive(Component, Clone, Copy, Debug)]
pub struct Jet {
    /// The hole and the way out of it, as the bottle sees them.
    pub at: Vec3,
    pub out: Vec3,
}

/// A window pane: stands still until it breaks.
#[derive(Component, Clone, Copy, Debug)]
pub struct Pane(pub Vec2);

/// Goes after this many seconds.
#[derive(Component, Clone, Copy, Debug)]
pub struct Fades(pub f32);

/// Put down by the yard or by hand: taken away again on a reset.
#[derive(Component)]
pub struct Loose;

/// Something came apart: for dust and splinters in the air.
#[derive(Message, Clone, Debug)]
pub struct Broke {
    pub at: Vec3,
    pub surface: Surface,
    pub size: f32,
}

pub struct PropsPlugin;

impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Broke>().add_systems(FixedUpdate, (wear, burn, fade).chain().after(Harming));
    }
}

static MODELS: LazyLock<Mutex<HashMap<(Kind, u8), Arc<Model>>>> = LazyLock::new(Default::default);

fn model(kind: Kind, variant: u8) -> Drawn {
    Drawn(MODELS.lock().unwrap().entry((kind, variant)).or_insert_with(|| Arc::new(shape(kind, variant))).clone())
}

pub fn spawn(commands: &mut Commands, kind: Kind, at: Transform) -> Entity {
    let make = kind.make();
    // Which colour: by the place, so it is the same every time.
    let place = (at.translation * 7.0).round().as_ivec3();
    let variant = (hash(place.x, place.z, place.y as u32) * 4.0) as u8 % 4;
    let mut entity = commands.spawn((
        kind,
        Loose,
        RigidBody::Dynamic,
        make.collider,
        Mass(make.mass),
        Layer::prop(),
        make.solid,
        Friction::new(make.friction),
        Restitution::new(make.bounce),
        CollisionEventsEnabled,
        model(kind, variant),
        at,
        Visibility::default(),
    ));
    if let Some((left, knock)) = make.fragile {
        entity.insert(Fragile { left, knock });
    }
    // Round things would roll for ever.
    if matches!(kind, Kind::Ball | Kind::Melon | Kind::Tyre | Kind::Drum | Kind::Fuel | Kind::Can | Kind::Gas | Kind::Grenade) {
        entity.insert((AngularDamping(0.6), LinearDamping(0.05)));
    }
    entity.id()
}

pub fn throw_grenade(commands: &mut Commands, at: Vec3, velocity: Vec3, by: Entity) {
    let grenade = spawn(commands, Kind::Grenade, Transform::from_translation(at));
    commands.entity(grenade).insert((
        Fuse { left: 2.8, burns: false, by: Some(by) },
        LinearVelocity(velocity),
        AngularVelocity(Vec3::new(-9.0, 2.0, 4.0)),
        // Small and fast: it would be through a wall between two steps.
        SweptCcd::default(),
    ));
}

/// A sheet of glass, `size` wide and high, facing z.
pub fn pane(commands: &mut Commands, size: Vec2, at: Transform) {
    let mut shape = Shape::default();
    shape.cuboid(Transform::default(), size.extend(0.008), Vec3::ONE);
    commands.spawn((
        Pane(size),
        Loose,
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, 0.02),
        Layer::fixed(),
        Solid::hollow(Surface::Glass, 0.004),
        Fragile { left: 4.0, knock: 2.2 },
        Drawn::new(Model::one(Finish::Glass, shape)),
        at,
        Visibility::default(),
    ));
}

/// Counts down what is hit, and ends it.
fn wear(
    mut commands: Commands,
    mut hurts: MessageReader<Hurt>,
    mut things: Query<(&Transform, Option<&Kind>, Option<&Pane>, &mut Fragile, Option<&mut Fuse>, Has<Jet>, Option<&LinearVelocity>)>,
    mut broke: MessageWriter<Broke>,
    mut plays: MessageWriter<Play>,
    mut dice: Local<Dice>,
) {
    let mut gone = Vec::new();
    for hurt in hurts.read() {
        if gone.contains(&hurt.body) {
            continue;
        }
        let Ok((at, kind, pane, mut fragile, fuse, jets, velocity)) = things.get_mut(hurt.body) else { continue };
        let knocked = matches!(hurt.how, How::Knock(speed) if speed > fragile.knock);
        if !matches!(hurt.how, How::Knock(_)) {
            fragile.left -= hurt.amount;
        }
        let over = knocked || fragile.left <= 0.0;
        match kind {
            Some(Kind::Fuel | Kind::Gas) => {
                let gas = kind == Some(&Kind::Gas);
                // Set off by another blast it follows a moment later: a row
                // of drums goes one after the other.
                let soon = if hurt.how == How::Blast { 0.08 + 0.22 * dice.unit() } else { 0.0 };
                let left = if over { soon } else if hurt.how == How::Bullet { if gas { 2.4 } else { 3.0 } } else { continue };
                match fuse {
                    Some(mut fuse) => fuse.left = fuse.left.min(left),
                    None => {
                        commands.entity(hurt.body).insert(Fuse { left, burns: true, by: hurt.by });
                        plays.write(Play::at(Sound::Ignite, at.translation));
                    }
                }
                if gas && !jets && hurt.how == How::Bullet {
                    let back = at.rotation.inverse();
                    let hole = back * (hurt.at - at.translation);
                    // Out of the side that was hit, and always a bit along
                    // it, so that it spins and flies.
                    let out = (hole.with_y(0.0).normalize_or(Vec3::X) - Vec3::Y * 1.3 * if hole.y < 0.0 { 1.0 } else { -1.0 }).normalize();
                    commands.entity(hurt.body).insert(Jet { at: hole, out });
                }
            }
            _ if over => {
                gone.push(hurt.body);
                commands.entity(hurt.body).despawn();
                let velocity = velocity.map_or(Vec3::ZERO, |v| v.0);
                shatter(&mut commands, &mut dice, kind.copied(), pane.copied(), at, velocity + hurt.push * 0.02, hurt.at);
                let surface = match kind {
                    Some(Kind::Melon) => Surface::Fruit,
                    Some(Kind::Bottle) | None => Surface::Glass,
                    _ => Surface::Wood,
                };
                broke.write(Broke { at: at.translation, surface, size: pane.map_or(0.5, |p| p.0.max_element()) });
                plays.write(Play::at(Sound::Break(surface), at.translation));
            }
            _ => {}
        }
    }
}

/// The pieces of what broke.
fn shatter(commands: &mut Commands, dice: &mut Dice, kind: Option<Kind>, pane: Option<Pane>, at: &Transform, velocity: Vec3, hit: Vec3) {
    static PIECES: LazyLock<[Arc<Model>; 5]> = LazyLock::new(|| {
        let mut board = Shape::default();
        board.block(Transform::default(), Vec3::new(0.7, 0.022, 0.12), 0.003, srgb(0.72, 0.55, 0.36));
        let mut short = Shape::default();
        short.block(Transform::default(), Vec3::new(0.32, 0.022, 0.12), 0.003, srgb(0.66, 0.50, 0.33));
        let mut rind = Model::default();
        rind.of(Finish::Glossy).cuboid(Transform::from_xyz(0.0, 0.035, 0.0), Vec3::new(0.13, 0.012, 0.11), srgb(0.10, 0.28, 0.09));
        rind.of(Finish::Glossy).egg(Transform::from_xyz(0.0, 0.0, 0.0), Vec3::new(0.06, 0.04, 0.05), srgb(0.80, 0.10, 0.10));
        let mut shard = Shape::default();
        shard.plate(Transform::default(), &[Vec2::new(-0.06, -0.04), Vec2::new(0.07, -0.02), Vec2::new(-0.01, 0.07)], 0.006, 0.0, Vec3::ONE);
        let mut chip = Shape::default();
        chip.plate(Transform::default(), &[Vec2::new(-0.018, -0.02), Vec2::new(0.02, -0.01), Vec2::new(0.0, 0.025)], 0.004, 0.0, srgb(0.20, 0.42, 0.18));
        [Model::one(Finish::Wood, board), Model::one(Finish::Wood, short), rind, Model::one(Finish::Glass, shard), Model::one(Finish::Glossy, chip)].map(Arc::new)
    });
    let (many, piece, size, mass, surface) = match (kind, pane) {
        (Some(Kind::Melon), _) => (7, 2, Vec3::new(0.12, 0.07, 0.10), 0.5, Surface::Fruit),
        (Some(Kind::Bottle), _) => (6, 4, Vec3::new(0.01, 0.04, 0.04), 0.05, Surface::Glass),
        (_, Some(pane)) => (((pane.0.x * pane.0.y * 14.0) as usize).clamp(8, 40), 3, Vec3::new(0.008, 0.10, 0.10), 0.15, Surface::Glass),
        _ => (12, 0, Vec3::new(0.7, 0.022, 0.12), 1.6, Surface::Wood),
    };
    for k in 0..many {
        let (piece, size) = if piece == 0 && k % 2 == 1 { (1, Vec3::new(0.32, 0.022, 0.12)) } else { (piece, size) };
        let local = match pane {
            Some(pane) => Vec3::new(dice.pm() * pane.0.x * 0.48, dice.pm() * pane.0.y * 0.48, 0.0),
            None => dice.ball() * if surface == Surface::Wood { 0.34 } else { 0.07 },
        };
        let place = at.transform_point(local);
        let out = (place - hit).normalize_or(Vec3::Y);
        commands.spawn((
            Drawn(PIECES[piece].clone()),
            RigidBody::Dynamic,
            Collider::cuboid(size.x, size.y, size.z),
            Mass(mass),
            Layer::debris(),
            Solid::of(surface),
            Friction::new(0.7),
            Restitution::new(0.15),
            Fades(9.0 + 5.0 * dice.unit()),
            LinearVelocity(velocity * (0.4 + 0.6 * dice.unit()) + out * (1.0 + 2.0 * dice.unit()) + dice.ball()),
            AngularVelocity(dice.ball() * 9.0),
            Transform::from_translation(place).with_rotation(at.rotation * Quat::from_euler(EulerRot::XYZ, dice.unit() * TAU, dice.unit() * TAU, dice.unit() * TAU)),
            Visibility::default(),
        ));
    }
}

/// Fuses burn down; gas drives its bottle about meanwhile.
fn burn(mut commands: Commands, time: Res<Time>, mut fuses: Query<(Entity, &Transform, &Kind, &mut Fuse, Option<&Jet>, Option<Forces>)>, mut blasts: MessageWriter<Blast>) {
    let dt = time.delta_secs();
    for (entity, at, kind, mut fuse, jet, forces) in &mut fuses {
        fuse.left -= dt;
        if fuse.left <= 0.0 {
            let strength = match kind {
                Kind::Fuel => 1.0,
                Kind::Gas => 0.7,
                _ => 0.55,
            };
            blasts.write(Blast { at: at.translation, strength, by: fuse.by });
            commands.entity(entity).despawn();
        } else if let (Some(jet), Some(mut forces)) = (jet, forces) {
            let push = at.rotation * -jet.out * 420.0;
            forces.apply_force_at_point(push, at.transform_point(jet.at * 0.35));
        }
    }
}

/// Splinters and the like don't lie about for ever, and never too many.
fn fade(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Fades, &mut Transform)>) {
    const MOST: usize = 260;
    let crowd = all.iter().len();
    let haste = if crowd > MOST { 12.0 } else { 1.0 };
    for (entity, mut fades, mut transform) in &mut all {
        fades.0 -= time.delta_secs() * haste;
        if fades.0 <= 0.0 {
            commands.entity(entity).despawn();
        } else if fades.0 < 0.5 {
            // It sinks away rather than popping.
            transform.translation.y -= 0.3 * time.delta_secs();
        }
    }
}

/// What it looks like; `variant` 0 to 3 is its colour.
fn shape(kind: Kind, variant: u8) -> Model {
    let mut model = Model::default();
    let up = Transform::from_translation;
    let pick = |colors: [Vec3; 4]| colors[variant as usize % 4];
    match kind {
        Kind::Crate => {
            let tone = pick([srgb(0.74, 0.57, 0.37), srgb(0.66, 0.50, 0.33), srgb(0.78, 0.62, 0.42), srgb(0.60, 0.47, 0.32)]);
            let wood = model.of(Finish::Wood);
            for turn in [Quat::IDENTITY, Quat::from_rotation_y(FRAC_PI_2), Quat::from_rotation_y(2.0 * FRAC_PI_2), Quat::from_rotation_y(-FRAC_PI_2), Quat::from_rotation_x(FRAC_PI_2), Quat::from_rotation_x(-FRAC_PI_2)] {
                let place = |x: f32, y: f32, z: f32, roll: f32| Transform::from_rotation(turn) * Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_z(roll));
                // Five boards, a gap between them, and a frame over them.
                for k in 0..5 {
                    let shade = 0.86 + 0.16 * hash(k, variant as i32, 3);
                    wood.block(place(0.0, -0.31 + 0.155 * k as f32, 0.366, 0.0), Vec3::new(0.74, 0.148, 0.02), 0.003, tone * shade * 0.8);
                }
                for side in [-1.0, 1.0] {
                    wood.block(place(side * 0.345, 0.0, 0.387, 0.0), Vec3::new(0.11, 0.80, 0.026), 0.004, tone);
                    wood.block(place(0.0, side * 0.345, 0.386, 0.0), Vec3::new(0.58, 0.11, 0.024), 0.004, tone * 0.95);
                }
                wood.block(place(0.0, 0.0, 0.385, 0.785), Vec3::new(0.76, 0.10, 0.02), 0.004, tone * 0.9);
            }
            // Nail heads catch the light.
            let steel = model.of(Finish::Steel);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                for z in [-1.0f32, 1.0] {
                    steel.round(Transform::from_xyz(sx * 0.345, sy * 0.345, z * 0.399).with_rotation(Quat::from_rotation_x(z * FRAC_PI_2)), 0.007, 0.006, 0.003, 6, Vec3::splat(0.4));
                }
            }
        }
        Kind::Drum | Kind::Fuel => {
            let fuel = kind == Kind::Fuel;
            let color = if fuel { srgb(0.74, 0.09, 0.06) } else { pick([srgb(0.16, 0.30, 0.48), srgb(0.24, 0.36, 0.28), srgb(0.42, 0.43, 0.44), srgb(0.62, 0.44, 0.14)]) };
            let (r, h) = (0.283, 0.44);
            let paint = model.of(Finish::Paint);
            let rib = |y: f32| [(r, y - 0.018), (r + 0.010, y - 0.006), (r + 0.010, y + 0.006), (r, y + 0.018)];
            let mut profile = vec![(0.0, -h + 0.015), (r - 0.012, -h + 0.015), (r - 0.012, -h), (r + 0.007, -h), (r + 0.007, -h + 0.016), (r, -h + 0.02)];
            profile.extend(rib(-0.147));
            profile.extend(rib(0.147));
            profile.extend([(r, h - 0.02), (r + 0.007, h - 0.016), (r + 0.007, h), (r - 0.012, h), (r - 0.012, h - 0.015), (0.0, h - 0.015)]);
            paint.lathe(Transform::default(), &profile, 32, color);
            if fuel {
                paint.lathe(Transform::default(), &[(r + 0.0015, -0.11), (r + 0.0015, 0.11)], 32, srgb(0.88, 0.86, 0.80));
                for side in [0.0, std::f32::consts::PI] {
                    // The sign for what burns: a diamond.
                    let turn = Quat::from_rotation_y(side);
                    let at = Transform::from_translation(turn * Vec3::new(0.0, 0.0, r + 0.004)).with_rotation(turn * Quat::from_rotation_z(0.785));
                    paint.cuboid(at, Vec3::new(0.15, 0.15, 0.004), srgb(0.95, 0.66, 0.05));
                    paint.cuboid(at * up(Vec3::Z * 0.002), Vec3::new(0.07, 0.07, 0.004), srgb(0.05, 0.05, 0.05));
                }
            }
            let steel = model.of(Finish::Steel);
            steel.round(up(Vec3::new(0.19, h - 0.015, 0.0)), 0.032, 0.030, 0.014, 12, Vec3::splat(0.35));
            steel.round(up(Vec3::new(-0.19, h - 0.015, 0.04)), 0.018, 0.017, 0.012, 10, Vec3::splat(0.35));
        }
        Kind::Gas => {
            let color = pick([srgb(0.62, 0.64, 0.66), srgb(0.70, 0.12, 0.08), srgb(0.14, 0.32, 0.55), srgb(0.62, 0.64, 0.66)]);
            let paint = model.of(Finish::Paint);
            let mut profile = Vec::new();
            for k in 0..=6 {
                let a = FRAC_PI_2 * k as f32 / 6.0;
                profile.push((0.148 * a.sin(), -0.17 - 0.09 * a.cos()));
            }
            for k in 0..=6 {
                let a = FRAC_PI_2 * k as f32 / 6.0;
                profile.push((0.148 * a.cos(), 0.12 + 0.09 * a.sin()));
            }
            paint.lathe(Transform::default(), &profile, 24, color);
            paint.tube(up(Vec3::Y * -0.31), 0.118, 0.113, 0.09, 24, color * 0.7);
            paint.tube(up(Vec3::Y * 0.20), 0.085, 0.080, 0.11, 20, color * 0.8);
            let brass = model.of(Finish::Brass);
            brass.round(up(Vec3::Y * 0.205), 0.016, 0.014, 0.05, 10, srgb(0.85, 0.66, 0.32));
            brass.round(Transform::from_xyz(0.0, 0.245, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), 0.009, 0.009, 0.045, 8, srgb(0.85, 0.66, 0.32));
        }
        Kind::Block => model.of(Finish::Concrete).block(Transform::default(), Vec3::new(1.0, 0.5, 0.5), 0.025, Vec3::splat(0.62)),
        Kind::Cinder => {
            let tone = Vec3::splat(0.50 + 0.05 * variant as f32);
            let concrete = model.of(Finish::Concrete);
            for z in [-1.0, 1.0] {
                concrete.block(up(Vec3::Z * z * 0.079), Vec3::new(0.39, 0.19, 0.032), 0.003, tone);
            }
            for x in [-1.0, 0.0, 1.0] {
                concrete.block(up(Vec3::X * x * 0.179), Vec3::new(0.032, 0.188, 0.13), 0.002, tone * 0.95);
            }
        }
        Kind::Plank => model.of(Finish::Wood).block(Transform::default(), Vec3::new(2.4, 0.045, 0.2), 0.004, srgb(0.72, 0.56, 0.37)),
        Kind::Pallet => {
            let tone = srgb(0.62, 0.50, 0.36);
            let wood = model.of(Finish::Wood);
            for k in 0..7 {
                wood.block(up(Vec3::new(-0.55 + 0.1833 * k as f32, 0.059, 0.0)), Vec3::new(0.10, 0.022, 0.8), 0.003, tone * (0.85 + 0.2 * hash(k, 1, variant as u32)));
            }
            for z in [-0.35, 0.0, 0.35] {
                wood.block(up(Vec3::new(0.0, 0.037, z)), Vec3::new(1.2, 0.022, 0.09), 0.003, tone * 0.9);
                wood.block(up(Vec3::new(0.0, -0.059, z)), Vec3::new(1.2, 0.022, 0.09), 0.003, tone * 0.85);
                for x in [-0.53, 0.0, 0.53] {
                    wood.block(up(Vec3::new(x, -0.01, z)), Vec3::new(0.14, 0.076, 0.09), 0.003, tone * 0.8);
                }
            }
        }
        Kind::Tyre => {
            let mut profile = vec![];
            for k in 0..=14 {
                let a = TAU * k as f32 / 14.0;
                let (sin, cos) = a.sin_cos();
                // A tread flatter than a ring.
                profile.push((0.255 - 0.085 * cos.signum() * cos.abs().powf(0.6) * -1.0, 0.098 * sin.signum() * sin.abs().powf(0.6)));
            }
            let rubber = model.of(Finish::Rubber);
            rubber.lathe(Transform::default(), &profile, 28, Vec3::splat(0.022));
            for k in 0..28 {
                let turn = Quat::from_rotation_y(TAU * k as f32 / 28.0);
                for side in [-1.0, 1.0] {
                    rubber.cuboid(Transform::from_translation(turn * Vec3::new(0.338, side * 0.045, 0.0)).with_rotation(turn * Quat::from_rotation_x(side * 0.35)), Vec3::new(0.012, 0.07, 0.034), Vec3::splat(0.018));
                }
            }
        }
        Kind::Melon => {
            let shape = model.of(Finish::Glossy);
            shape.egg(Transform::default(), Vec3::new(0.137, 0.137, 0.150), Vec3::ONE);
            // Dark and light stripes from pole to pole, wavy.
            for (p, c) in shape.positions.iter().zip(&mut shape.colors) {
                let a = p[0].atan2(p[2]);
                let light = ((a * 9.0 + (p[1] * 40.0).sin() * 0.6).sin() * 1.6).clamp(-1.0, 1.0) * 0.5 + 0.5;
                let v = srgb(0.07, 0.20, 0.07).lerp(srgb(0.45, 0.58, 0.25), light);
                *c = [v.x, v.y, v.z, 1.0];
            }
        }
        Kind::Bottle => {
            let color = pick([srgb(0.10, 0.30, 0.12), srgb(0.32, 0.17, 0.05), srgb(0.10, 0.30, 0.12), srgb(0.55, 0.66, 0.64)]);
            model.of(Finish::Glossy).lathe(up(Vec3::Y * -0.14), &[(0.0, 0.0), (0.034, 0.0), (0.037, 0.006), (0.037, 0.165), (0.031, 0.195), (0.0145, 0.225), (0.0130, 0.268), (0.0155, 0.270), (0.0155, 0.280), (0.0, 0.280)], 16, color);
            model.of(Finish::Cloth).lathe(up(Vec3::Y * -0.14), &[(0.0375, 0.055), (0.0375, 0.135)], 16, srgb(0.86, 0.82, 0.70));
        }
        Kind::Can => {
            let color = pick([srgb(0.72, 0.08, 0.08), srgb(0.10, 0.26, 0.55), srgb(0.14, 0.45, 0.20), srgb(0.85, 0.80, 0.72)]);
            model.of(Finish::Glossy).lathe(up(Vec3::Y * -0.058), &[(0.0335, 0.010), (0.0335, 0.104)], 18, color);
            model.of(Finish::Steel).lathe(up(Vec3::Y * -0.058), &[(0.0, 0.006), (0.024, 0.0), (0.0335, 0.010)], 18, Vec3::splat(0.75));
            model.of(Finish::Steel).lathe(up(Vec3::Y * -0.058), &[(0.0335, 0.104), (0.028, 0.114), (0.028, 0.116), (0.025, 0.112), (0.0, 0.112)], 18, Vec3::splat(0.75));
        }
        Kind::Ball => {
            let shape = model.of(Finish::Glossy);
            shape.egg(Transform::default(), Vec3::splat(0.11), srgb(0.92, 0.92, 0.90));
            // Twelve dark spots, where an icosahedron has its corners.
            let g = 1.618_034f32;
            for (a, b) in [(1.0, g), (-1.0, g), (1.0, -g), (-1.0, -g)] {
                for p in [Vec3::new(0.0, a, b), Vec3::new(a, b, 0.0), Vec3::new(b, 0.0, a)] {
                    let n = p.normalize();
                    shape.lathe(Transform::from_translation(n * 0.1035).with_rotation(Quat::from_rotation_arc(Vec3::Y, n)), &[(0.036, 0.0), (0.030, 0.0045), (0.0, 0.0078)], 5, srgb(0.06, 0.06, 0.07));
                }
            }
        }
        Kind::Cone => {
            let rubber = model.of(Finish::Glossy);
            let (orange, white) = (srgb(0.92, 0.30, 0.05), srgb(0.90, 0.90, 0.88));
            rubber.block(up(Vec3::Y * -0.24), Vec3::new(0.36, 0.022, 0.36), 0.004, orange * 0.8);
            for (a, b, ra, rb, color) in [(-0.23, -0.05, 0.145, 0.092, orange), (-0.05, 0.08, 0.092, 0.055, white), (0.08, 0.25, 0.055, 0.022, orange)] {
                rubber.lathe(Transform::default(), &[(ra, a), (rb, b)], 20, color);
            }
            rubber.lathe(Transform::default(), &[(0.022, 0.25), (0.0, 0.25)], 20, orange);
        }
        Kind::Table => {
            let tone = srgb(0.58, 0.45, 0.32);
            let wood = model.of(Finish::Wood);
            for k in 0..5 {
                wood.block(up(Vec3::new(0.0, 0.33, -0.32 + 0.16 * k as f32)), Vec3::new(1.8, 0.045, 0.156), 0.004, tone * (0.88 + 0.16 * hash(k, 2, 9)));
            }
            for (x, z) in [(0.8, 0.32), (-0.8, 0.32), (0.8, -0.32), (-0.8, -0.32)] {
                wood.block(up(Vec3::new(x, -0.05, z)), Vec3::new(0.07, 0.7, 0.07), 0.005, tone * 0.85);
            }
            for z in [-0.32, 0.32] {
                wood.block(up(Vec3::new(0.0, 0.27, z)), Vec3::new(1.53, 0.08, 0.03), 0.004, tone * 0.8);
            }
        }
        Kind::Gong => {
            model.of(Finish::Paint).lathe(Transform::default(), &[(0.0, -0.008), (0.236, -0.008), (0.24, -0.004), (0.24, 0.004), (0.236, 0.008), (0.0, 0.008)], 32, srgb(0.86, 0.86, 0.82));
        }
        Kind::Grenade => {
            let body = model.of(Finish::Polymer);
            body.lathe(up(Vec3::Y * -0.045), &[(0.0, 0.0), (0.018, 0.001), (0.029, 0.014), (0.032, 0.032), (0.029, 0.052), (0.016, 0.064), (0.0, 0.065)], 16, srgb(0.20, 0.25, 0.14));
            let steel = model.of(Finish::Gunmetal);
            steel.round(up(Vec3::Y * 0.019), 0.012, 0.010, 0.020, 10, Vec3::splat(0.30));
            steel.block(Transform::from_xyz(0.017, 0.012, 0.0).with_rotation(Quat::from_rotation_z(0.25)), Vec3::new(0.004, 0.055, 0.011), 0.001, Vec3::splat(0.35));
        }
    }
    model
}
