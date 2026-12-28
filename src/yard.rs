//! The place: a walled yard. By the start things to push about, to the
//! east a shooting range, to the north an outpost with its guards.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    controls::Order,
    foes::{self, Post},
    harm::{Layer, Solid, Surface},
    look::{Drawn, Finish, Model},
    mission::{Place, Scenery, Travel},
    player::Player,
    props::{self, Kind, Loose},
    scenery::{Wear, beside, slab},
    shapes::{Shape, srgb},
    tuning::Tuning,
    walker::Walker,
};

/// What can be put down with B, or D-pad up.
pub const SHELF: [Kind; 14] =
    [Kind::Crate, Kind::Fuel, Kind::Drum, Kind::Gas, Kind::Melon, Kind::Tyre, Kind::Ball, Kind::Cinder, Kind::Plank, Kind::Pallet, Kind::Block, Kind::Cone, Kind::Table, Kind::Bottle];

/// What is put down next; one past the shelf is an opponent.
#[derive(Resource, Default)]
pub struct Chosen(pub usize);

impl Chosen {
    pub fn name(&self) -> &'static str {
        SHELF.get(self.0).map_or("opponent", |k| k.name())
    }
}

pub struct YardPlugin;

impl Plugin for YardPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Order>().init_resource::<Chosen>().add_systems(Update, orders);
    }
}

/// All of it, for whoever comes here.
pub fn raise(commands: &mut Commands) {
    build(commands);
    fill(commands);
}

/// Something that stays where it is.
pub fn fixed(commands: &mut Commands, at: Transform, size: Vec3, bevel: f32, finish: Finish, color: Vec3, surface: Surface) -> Entity {
    let mut shape = Shape::default();
    if bevel > 0.0 {
        shape.block(Transform::IDENTITY, size, bevel, color);
    } else {
        shape.cuboid(Transform::IDENTITY, size, color);
    }
    built(commands, at, size, finish, shape, surface)
}

/// The same, with a look of its own.
pub fn built(commands: &mut Commands, at: Transform, size: Vec3, finish: Finish, shape: Shape, surface: Surface) -> Entity {
    commands.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), at, Drawn::new(Model::one(finish, shape)), Visibility::default(), Layer::fixed(), Solid::of(surface), Friction::new(0.8), Scenery)).id()
}

fn build(c: &mut Commands) {
    let at = Transform::from_xyz;
    let turned = |x: f32, y: f32, z: f32, yaw: f32| Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(yaw));
    let (grey, pale, sand) = (srgb(0.55, 0.54, 0.51), srgb(0.70, 0.66, 0.58), srgb(0.62, 0.53, 0.40));
    let wood = srgb(0.50, 0.36, 0.22);

    fixed(c, at(0.0, -0.5, 0.0), Vec3::new(140.0, 1.0, 140.0), 0.0, Finish::Sand, sand, Surface::Dirt);
    fixed(c, at(0.0, -0.485, 12.0), Vec3::new(30.0, 1.0, 26.0), 0.0, Finish::Concrete, grey, Surface::Concrete);
    fixed(c, at(35.0, -0.488, -14.0), Vec3::new(14.0, 1.0, 84.0), 0.0, Finish::Tarmac, srgb(0.3, 0.3, 0.3), Surface::Concrete);
    for (x, z, w, d) in [(0.0, -60.0, 120.5, 0.5), (0.0, 35.0, 120.5, 0.5), (-60.0, -12.5, 0.5, 95.0), (60.0, -12.5, 0.5, 95.0)] {
        let (place, size) = (at(x, 2.0, z), Vec3::new(w, 4.0, d));
        built(c, place, size, Finish::Brick, slab(place.translation, size, srgb(0.60, 0.36, 0.28), Wear::Wall, &|p| p.y), Surface::Concrete);
        fixed(c, at(x, 4.08, z), Vec3::new(w + 0.1, 0.16, d + 0.14), 0.03, Finish::Concrete, grey, Surface::Concrete);
    }

    // The range: a bench to shoot from, and frames for the plates.
    fixed(c, at(35.0, 0.5, 25.5), Vec3::new(5.0, 1.0, 0.7), 0.03, Finish::Wood, wood, Surface::Wood);
    fixed(c, at(28.0, 1.2, -8.0), Vec3::new(0.3, 2.4, 60.0), 0.03, Finish::Concrete, grey, Surface::Concrete);
    for (i, far) in RANGE.into_iter().enumerate() {
        let z = 25.0 - far;
        let x = 31.0 + 2.6 * i as f32;
        for side in [-0.75, 0.75] {
            fixed(c, at(x + side, 1.15, z), Vec3::new(0.09, 2.3, 0.09), 0.01, Finish::Paint, srgb(0.75, 0.2, 0.1), Surface::Steel);
        }
        fixed(c, at(x, 2.3, z), Vec3::new(1.6, 0.09, 0.09), 0.01, Finish::Paint, srgb(0.75, 0.2, 0.1), Surface::Steel);
    }

    // Beside the start: a ramp, a fulcrum, a gantry, a frame for glass.
    fixed(c, at(-9.0, 0.45, 3.0).with_rotation(Quat::from_rotation_x(0.30)), Vec3::new(3.0, 0.2, 5.0), 0.03, Finish::Wood, wood, Surface::Wood);
    fixed(c, at(0.0, 0.16, 5.0), Vec3::new(0.9, 0.32, 0.14), 0.05, Finish::Steel, grey, Surface::Steel);
    for x in [6.6, 9.4] {
        fixed(c, at(x, 1.8, 4.0), Vec3::new(0.16, 3.6, 0.16), 0.02, Finish::Paint, srgb(0.85, 0.6, 0.1), Surface::Steel);
    }
    fixed(c, at(8.0, 3.6, 4.0), Vec3::new(3.0, 0.16, 0.16), 0.02, Finish::Paint, srgb(0.85, 0.6, 0.1), Surface::Steel);
    for x in [-6.05, -4.0, -1.95] {
        fixed(c, at(x, 1.2, -1.0), Vec3::new(0.1, 2.4, 0.12), 0.01, Finish::Paint, pale, Surface::Steel);
    }

    // The outpost: containers, barriers, a house with an upper floor.
    for (x, y, z, yaw, color) in [
        (-22.0, 1.3, -14.0, 0.2, srgb(0.15, 0.30, 0.45)),
        (-14.0, 1.3, -30.0, 1.4, srgb(0.55, 0.20, 0.12)),
        (12.0, 1.3, -17.0, 1.57, srgb(0.20, 0.38, 0.25)),
        (12.4, 3.9, -17.6, 1.45, srgb(0.60, 0.45, 0.12)),
        (20.0, 1.3, -38.0, 0.0, srgb(0.15, 0.30, 0.45)),
    ] {
        fixed(c, turned(x, y, z, yaw), Vec3::new(6.06, 2.59, 2.44), 0.04, Finish::Paint, color, Surface::Steel);
    }
    for (x, z, yaw) in [(-6.0, -9.0, 0.1), (-2.5, -9.4, -0.05), (4.0, -12.0, 0.3), (-10.0, -20.0, 1.3), (3.0, -24.0, 0.0), (7.0, -30.0, 0.8), (-25.0, -26.0, 0.3), (15.0, -28.0, 1.5)] {
        fixed(c, turned(x, 0.42, z, yaw), Vec3::new(2.6, 0.84, 0.36), 0.08, Finish::Concrete, grey, Surface::Concrete);
    }
    // The house, 10 by 8 m, its door to the south.
    let (hx, hz) = (-2.0, -42.0);
    let mut house = Vec::new();
    let mut wall = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32| house.push((Vec3::new(hx + x, y, hz + z), Vec3::new(w, h, d)));
    for (y, sill) in [(0.0, false), (3.0, true)] {
        // South: two pieces, and what is over the gap (and under it).
        wall(-3.15, y + 1.4, 4.0, 3.7, 2.8, 0.25);
        wall(3.15, y + 1.4, 4.0, 3.7, 2.8, 0.25);
        wall(0.0, y + 2.5, 4.0, 2.6, 0.6, 0.25);
        if sill {
            wall(0.0, y + 0.45, 4.0, 2.6, 0.9, 0.25);
        }
        // North, with a window; west; east, with one.
        for (x, w) in [(-3.15, 3.7), (3.15, 3.7)] {
            wall(x, y + 1.4, -4.0, w, 2.8, 0.25);
        }
        wall(0.0, y + 0.45, -4.0, 2.6, 0.9, 0.25);
        wall(0.0, y + 2.5, -4.0, 2.6, 0.6, 0.25);
        wall(-4.88, y + 1.4, 0.0, 0.25, 2.8, 7.75);
        wall(4.88, y + 1.4, -2.4, 0.25, 2.8, 2.95);
        wall(4.88, y + 1.4, 2.4, 0.25, 2.8, 2.95);
        wall(4.88, y + 0.45, 0.0, 0.25, 0.9, 1.85);
        wall(4.88, y + 2.5, 0.0, 0.25, 0.6, 1.85);
    }
    // The floor above leaves room for the stairs along the west wall.
    wall(0.85, 2.9, 0.0, 7.8, 0.2, 7.75);
    wall(-3.9, 2.9, -3.1, 1.75, 0.2, 1.6);
    wall(0.0, 5.9, 0.0, 10.2, 0.2, 8.3);
    for i in 0..15 {
        let top = 0.2 * (i + 1) as f32;
        wall(-3.95, top / 2.0, 3.0 - 0.36 * i as f32, 1.5, top, 0.36);
    }
    // Up to the floor above, without a slit.
    for (middle, size) in house.iter_mut().filter(|(m, s)| (m.y + s.y / 2.0 - 2.8).abs() < 0.01) {
        (middle.y, size.y) = (middle.y + 0.1, size.y + 0.2);
    }
    let gap = |p: Vec3| house.iter().map(|(middle, size)| beside(p, *middle, *size)).fold(p.y, f32::min);
    for (middle, size) in &house {
        built(c, Transform::from_translation(*middle), *size, Finish::Concrete, slab(*middle, *size, pale, Wear::Wall, &gap), Surface::Concrete);
    }

    // The guards, all at the far end: the start is out of their sight.
    for (x, z) in [(-2.0, -34.0), (12.0, -46.0), (-16.0, -40.0), (-10.0, -52.0), (22.0, -52.0)] {
        c.spawn((Post::default(), Scenery, at(x, 0.0, z)));
    }
}

/// How far away the plates hang, m.
const RANGE: [f32; 4] = [10.0, 25.0, 50.0, 75.0];

/// Everything that can be moved.
fn fill(c: &mut Commands) {
    let at = Transform::from_xyz;
    let mut put = |kind: Kind, x: f32, foot: f32, z: f32| props::spawn(c, kind, at(x, foot + kind.half_height() + 0.002, z));

    // Crates to climb or throw down, and drums.
    for (x, y) in [(-1.0, 0), (0.0, 0), (1.0, 0), (-0.5, 1), (0.5, 1), (0.0, 2)] {
        put(Kind::Crate, 5.0 + x * 0.84, y as f32 * 0.803, 10.0);
    }
    for (x, z) in [(-6.0, 11.0), (-6.7, 11.3), (-6.3, 10.3)] {
        put(Kind::Drum, x, 0.0, z);
    }
    put(Kind::Fuel, -12.0, 0.0, 9.0);
    put(Kind::Fuel, -12.7, 0.0, 9.3);
    put(Kind::Gas, -11.3, 0.0, 8.6);
    // A wall of cinder blocks to shoot or push down.
    for row in 0..7 {
        for i in 0..6 {
            put(Kind::Cinder, -13.0 + 0.40 * i as f32 + if row % 2 == 1 { 0.2 } else { 0.0 }, 0.191 * row as f32, 2.0);
        }
    }
    // A table with things that burst.
    put(Kind::Table, 1.2, 0.0, 13.0);
    let top = 2.0 * Kind::Table.half_height() + 0.01;
    for i in 0..5 {
        put(if i % 2 == 0 { Kind::Bottle } else { Kind::Can }, 0.5 + 0.17 * i as f32, top, 13.0);
    }
    put(Kind::Melon, 1.65, top, 13.0);
    put(Kind::Melon, 1.95, top, 12.95);
    // A seesaw: the plank over the bar, a block on one end.
    put(Kind::Plank, 0.0, 0.33, 5.0);
    put(Kind::Cinder, 1.0, 0.39, 5.0);
    for (kind, x, z) in [(Kind::Ball, 3.0, 15.0), (Kind::Ball, -3.0, 14.0), (Kind::Cone, -2.0, 9.0), (Kind::Cone, -3.0, 9.0), (Kind::Tyre, 10.0, 12.0), (Kind::Block, 9.0, 7.5), (Kind::Pallet, 11.0, 9.0), (Kind::Pallet, -9.0, 14.0)] {
        put(kind, x, 0.0, z);
    }
    for i in 0..4 {
        put(Kind::Tyre, 12.0, 0.202 * i as f32, 14.0);
    }
    // On the bench, and about the outpost.
    for i in 0..6 {
        put(if i % 2 == 0 { Kind::Can } else { Kind::Bottle }, 33.2 + 0.7 * i as f32, 1.0, 25.4);
    }
    for (kind, x, z) in [
        (Kind::Fuel, -5.0, -11.0),
        (Kind::Fuel, 5.5, -13.0),
        (Kind::Fuel, 6.2, -13.3),
        (Kind::Gas, 9.0, -21.0),
        (Kind::Fuel, -12.0, -26.0),
        (Kind::Fuel, 2.0, -36.0),
        (Kind::Gas, 1.2, -36.3),
        (Kind::Crate, -7.0, -13.0),
        (Kind::Crate, -8.0, -13.2),
        (Kind::Crate, 6.0, -26.0),
        (Kind::Crate, -18.0, -20.0),
        (Kind::Drum, 15.0, -24.0),
        (Kind::Pallet, 0.0, -18.0),
    ] {
        put(kind, x, 0.0, z);
    }

    // Glass in the frame.
    for x in [-5.02, -2.98] {
        props::pane(c, Vec2::new(1.9, 2.2), at(x, 1.15, -1.0));
    }
    // A tyre on a rope, and steel plates on short ones.
    let hook = c.spawn((Loose, RigidBody::Static, at(8.0, 3.5, 4.0))).id();
    let tyre = props::spawn(c, Kind::Tyre, at(8.0, 1.2, 4.0).with_rotation(Quat::from_rotation_x(1.57)));
    c.spawn((Loose, DistanceJoint::new(hook, tyre).with_local_anchor2(Vec3::new(0.0, 0.0, -0.33)).with_limits(0.0, 1.97)));
    for (i, far) in RANGE.into_iter().enumerate() {
        let (x, z) = (31.0 + 2.6 * i as f32, 25.0 - far);
        let hook = c.spawn((Loose, RigidBody::Static, at(x, 2.25, z))).id();
        let gong = props::spawn(c, Kind::Gong, at(x, 1.6, z).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
        for side in [-0.17, 0.17] {
            c.spawn((Loose, DistanceJoint::new(hook, gong).with_local_anchor1(Vec3::new(side, 0.0, 0.0)).with_local_anchor2(Vec3::new(side, 0.0, -0.17)).with_limits(0.0, 0.48), JointDamping { linear: 0.05, angular: 0.3 }));
        }
    }
}

fn orders(mut commands: Commands, mut orders: MessageReader<Order>, tuning: Res<Tuning>, space: SpatialQuery, mut time: ResMut<Time<Virtual>>, mut chosen: ResMut<Chosen>, place: Res<Place>, mut travels: MessageWriter<Travel>, player: Query<(Entity, &Player, &Walker, &Transform)>, loose: Query<Entity, With<Loose>>, mut posts: Query<&mut Post>, mut seed: Local<u32>) {
    for order in orders.read() {
        match order {
            // In a level nothing is conjured up, and all of it starts anew.
            Order::Place | Order::Next if place.0 != 0 => {}
            Order::Reset if place.0 != 0 => {
                travels.write(Travel(*place));
            }
            Order::Next => chosen.0 = (chosen.0 + 1) % (SHELF.len() + 1),
            Order::SlowMotion => {
                let speed = if time.relative_speed() < 0.99 { 1.0 } else { tuning.world.slow };
                time.set_relative_speed(speed);
            }
            Order::Reset => {
                for entity in &loose {
                    commands.entity(entity).try_despawn();
                }
                for mut post in &mut posts {
                    (post.guard, post.vacant) = (None, 0.0);
                }
                fill(&mut commands);
            }
            Order::Place => {
                let Ok((me, player, walker, at)) = player.single() else { continue };
                let eye = player.eye(walker, at.translation);
                let dir = player.aim() * Vec3::NEG_Z;
                let filter = Layer::opaque().with_excluded_entities([me]);
                let hit = Dir3::new(dir).ok().and_then(|d| space.cast_ray(eye, d, 12.0, true, &filter));
                let spot = match hit {
                    Some(hit) => eye + dir * hit.distance + hit.normal * 0.5,
                    None => eye + dir * 5.0,
                };
                match SHELF.get(chosen.0) {
                    Some(kind) => {
                        props::spawn(&mut commands, *kind, Transform::from_translation(spot).with_rotation(Quat::from_rotation_y(player.yaw)));
                    }
                    None => {
                        *seed += 1;
                        foes::spawn(&mut commands, spot, tuning.foes.health, *seed * 97 + 11);
                    }
                }
            }
        }
    }
}
