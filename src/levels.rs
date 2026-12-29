//! Builds a level from its [`Plan`]: walls and roofs, doors and lamps, what
//! lies about and who stands guard.
//!
//! The tests walk through every level: one that cannot be finished fails.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    foes::Post,
    harm::{Layer, Solid, Surface},
    items,
    look::{Drawn, Finish, Model, NoShadow},
    mission::{Checkpoint, Door, Raises, Scenery, Switch, Target, Zone},
    plan::{Guard, Level, Plan, SIDE, Thing},
    props::{self, Kind},
    scenery::{self, Face, Wear, beside, slab},
    shapes::{Shape, srgb},
    sky::Mood,
    textures::hash,
    yard::{built, fixed},
};

/// Health comes back by itself only up to here; the rest is lying about.
pub const MENDS: f32 = 35.0;

/// m: the walls' height, a door's, a platform's.
const HIGH: f32 = 3.2;
const DOOR: f32 = 2.3;
const RAISED: f32 = 1.5;

impl Plan {
    /// How far it is from a point to the nearest thing that is built, up
    /// to a metre: for the shade it is in.
    fn gap(&self, roofs: &[bool], p: Vec3) -> f32 {
        let (x, z) = ((p.x / SIDE + self.wide as f32 / 2.0).floor() as i32, (p.z / SIDE + self.deep as f32 / 2.0).floor() as i32);
        let mut gap = p.y.min(1.0);
        for (a, b) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (x + a, z + b))) {
            let spot = self.spot(a, b);
            let mut stands = |low: f32, high: f32, wide: f32, deep: f32| gap = gap.min(beside(p, spot + Vec3::Y * (low + high) / 2.0, Vec3::new(wide, high - low, deep)));
            match self.at(a, b) {
                Thing::Wall => stands(0.0, HIGH, SIDE, SIDE),
                Thing::Door(..) => stands(DOOR, HIGH, SIDE, SIDE),
                Thing::Raised | Thing::Lookout => stands(0.0, RAISED, SIDE, SIDE),
                Thing::Cover => stands(0.0, 1.15, 1.8, 0.45),
                _ => {}
            }
            if a >= 0 && b >= 0 && a < self.wide && b < self.deep && roofs[(b * self.wide + a) as usize] {
                stands(HIGH - 0.2, HIGH, SIDE, SIDE);
            }
        }
        gap
    }

    /// As few rectangles as easily found over the squares wanted: first
    /// corner, squares along x and along z.
    fn boxes(&self, wanted: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32, i32, i32)> {
        let mut left: Vec<bool> = self.all().map(|(x, z, _)| wanted(x, z)).collect();
        let mut boxes = Vec::new();
        for z in 0..self.deep {
            for x in 0..self.wide {
                let is = |left: &[bool], x: i32, z: i32| x < self.wide && z < self.deep && left[(z * self.wide + x) as usize];
                if !is(&left, x, z) {
                    continue;
                }
                let w = (0..).take_while(|i| is(&left, x + i, z)).count() as i32;
                let d = (0..).take_while(|k| (0..w).all(|i| is(&left, x + i, z + k))).count() as i32;
                for (i, k) in (0..w).flat_map(|i| (0..d).map(move |k| (i, k))) {
                    left[((z + k) * self.wide + x + i) as usize] = false;
                }
                boxes.push((x, z, w, d));
            }
        }
        boxes
    }
}

/// Half of what a zone takes up.
pub fn zone() -> Vec3 {
    Vec3::new(SIDE / 2.0, 1.2, SIDE / 2.0)
}

/// The green light on a switch that has been pressed.
pub fn lit() -> impl Bundle {
    (Drawn::new(lamp(srgb(0.15, 0.95, 0.25), 0.075)), Transform::from_xyz(0.0, 0.56, 0.02), Visibility::default())
}

fn lamp(color: Vec3, size: f32) -> Model {
    let mut shape = Shape::default();
    shape.egg(Transform::IDENTITY, Vec3::splat(size), color);
    Model::one(Finish::Glow, shape)
}

/// Puts a level up; returns where one starts.
pub fn build(c: &mut Commands, level: &Level) -> Vec3 {
    let plan = &level.plan;
    let at = Transform::from_translation;
    let up = |y: f32| Vec3::Y * y;
    let (grey, sand) = (srgb(0.55, 0.54, 0.51), srgb(0.62, 0.53, 0.40));
    let (finish, [r, g, b]) = level.walls;
    let color = srgb(r, g, b);
    // A box over some squares, from one height to another.
    let over = |(x, z, w, d): (i32, i32, i32, i32), low: f32, high: f32| {
        let middle = (plan.spot(x, z) + plan.spot(x + w - 1, z + d - 1)) / 2.0;
        (at(middle + up((low + high) / 2.0)), Vec3::new(w as f32 * SIDE, high - low, d as f32 * SIDE))
    };

    let (wide, deep) = (plan.wide as f32 * SIDE, plan.deep as f32 * SIDE);
    let roofs = plan.roofs();
    let roofed = |x: i32, z: i32| roofs[(z * plan.wide + x) as usize];
    let gap = |p: Vec3| plan.gap(&roofs, p);
    let number = level.seed();

    // One stands on more than there is to see.
    let ground = slab(up(-0.5), Vec3::new(wide + 8.0, 1.0, deep + 8.0), sand, Wear::Ground, &gap);
    let ground = built(c, at(up(-0.5)), Vec3::new(wide + 80.0, 1.0, deep + 80.0), Finish::Sand, ground, Surface::Dirt);
    c.entity(ground).insert(NoShadow);
    scenery::beyond(c, (wide.max(deep) / 2.0) * 1.2, number, level.mood == Mood::Night);
    for square in plan.boxes(|x, z| plan.at(x, z) == Thing::Wall) {
        let (place, size) = over(square, 0.0, HIGH);
        built(c, place, size, finish, slab(place.translation, size, color, Wear::Wall, &gap), Surface::Concrete);
        // A foot and a coping, or it is only a slab.
        let (foot, wider) = (over(square, 0.0, 0.32), Vec3::new(0.07, 0.0, 0.07));
        let top = over(square, HIGH, HIGH + 0.14);
        for (at, size) in [(foot.0, foot.1 + wider), (top.0, top.1 + wider * 2.0)] {
            c.spawn((Scenery, Drawn::new(Model::one(Finish::Concrete, slab(at.translation, size, grey * 0.85, Wear::Wall, &gap))), at, Visibility::default()));
        }
    }
    for square in plan.boxes(roofed) {
        let (place, size) = over(square, HIGH - 0.2, HIGH);
        built(c, place, size, Finish::Concrete, slab(place.translation, size, grey, Wear::Floor, &gap), Surface::Concrete);
    }
    for square in plan.boxes(|x, z| roofed(x, z) || matches!(plan.at(x, z), Thing::Door(..) | Thing::Window)) {
        let (place, size) = over(square, -0.5, 0.015);
        built(c, place, size, Finish::Concrete, slab(place.translation, size, grey, Wear::Floor, &gap), Surface::Concrete);
    }
    for square in plan.boxes(|x, z| matches!(plan.at(x, z), Thing::Raised | Thing::Lookout)) {
        let (place, size) = over(square, 0.0, RAISED);
        built(c, place, size, Finish::Concrete, slab(place.translation, size, grey, Wear::Wall, &gap), Surface::Concrete);
    }

    // What hangs on the walls, lies about, and holds the ceilings up.
    let (mut hung, mut lies) = (Model::default(), Model::default());
    let solid = |x: i32, z: i32| matches!(plan.at(x, z), Thing::Wall | Thing::Window | Thing::Door(..));
    for (x, z, thing) in plan.all() {
        if thing == Thing::Wall {
            for (k, (a, b)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
                let inside = (0..plan.wide).contains(&(x + a)) && (0..plan.deep).contains(&(z + b));
                // Doors slide into the walls beside them; stairs go along.
                if inside && !solid(x + a, z + b) && !matches!(plan.at(x + a, z + b), Thing::Raised | Thing::Lookout | Thing::Stairs(..)) {
                    let normal = Vec3::new(a as f32, 0.0, b as f32);
                    let face = Face { at: plan.spot(x, z) + normal * SIDE / 2.0, normal, roofed: roofed(x + a, z + b), chance: hash(x * 4 + k as i32, z, 21 + number as u32) };
                    scenery::dress(&mut hung, face, HIGH - if roofed(x + a, z + b) { 0.2 } else { 0.0 });
                }
            }
            continue;
        }
        if !solid(x, z) && roofed(x, z) {
            for (a, b, along) in [(1, 0, Vec3::Z), (0, 1, Vec3::X)] {
                // Across the shorter way, every other square.
                let run = |a: i32, b: i32| (1..).take_while(|i| plan.at(x + a * i, z + b * i) != Thing::Wall && roofed(x + a * i, z + b * i)).count() + (1..).take_while(|i| plan.at(x - a * i, z - b * i) != Thing::Wall && roofed(x - a * i, z - b * i)).count();
                let (ahead, aside) = (run(a, b), run(b, a));
                if (aside < ahead || (aside == ahead && a == 1)) && (x * a + z * b) % 2 == 0 && !solid(x + a, z + b) && roofed(x + a, z + b) {
                    scenery::beam(&mut hung, plan.spot(x, z) + Vec3::new(a as f32, 0.0, b as f32) * SIDE / 2.0 + up(HIGH - 0.2), along);
                }
            }
        } else if !solid(x, z) && !matches!(thing, Thing::Raised | Thing::Lookout | Thing::Stairs(..) | Thing::Zone(_)) {
            scenery::litter(&mut lies, plan.spot(x, z), x * 64 + z, &gap);
        }
    }
    c.spawn((Scenery, Drawn::new(hung), Transform::default(), Visibility::default()));
    c.spawn((Scenery, NoShadow, Drawn::new(lies), Transform::default(), Visibility::default()));

    let mut start = Vec3::ZERO;
    for (x, z, thing) in plan.all() {
        let spot = plan.spot(x, z);
        let chance = hash(x, z, 5);
        // Between walls to the east and west it faces north, else east.
        let across = plan.at(x - 1, z) == Thing::Wall || plan.at(x + 1, z) == Thing::Wall;
        let turn = Quat::from_rotation_y(if across { 0.0 } else { std::f32::consts::FRAC_PI_2 });
        let faces = |y: f32| at(spot + up(y)).with_rotation(turn);
        // Nothing stands quite straight.
        let loosely = |off: Vec3| at(spot + off).with_rotation(Quat::from_rotation_y((chance - 0.5) * 0.7));
        let mut put = |kind: Kind, off: Vec3| props::spawn(c, kind, loosely(off + up(kind.half_height() + 0.018)));
        match thing {
            Thing::Wall | Thing::Open | Thing::Roofed | Thing::Raised | Thing::Way(..) => {}
            Thing::Window => {
                fixed(c, faces(0.5), Vec3::new(SIDE, 1.0, 0.3), 0.0, finish, color, Surface::Concrete);
                fixed(c, faces((2.2 + HIGH) / 2.0), Vec3::new(SIDE, HIGH - 2.2, 0.3), 0.0, finish, color, Surface::Concrete);
                props::pane(c, Vec2::new(SIDE, 1.2), faces(1.6));
            }
            Thing::Stairs(east, south) => {
                let way = Vec3::new(east as f32, 0.0, south as f32);
                let steps = (RAISED / 0.3).round() as i32;
                let deep = SIDE / steps as f32;
                for i in 0..steps {
                    let top = RAISED * (i + 1) as f32 / steps as f32;
                    let middle = spot + way * (deep * (i as f32 + 0.5) - SIDE / 2.0) + up(top / 2.0);
                    let size = Vec3::new(if east != 0 { deep } else { SIDE }, top, if south != 0 { deep } else { SIDE });
                    fixed(c, at(middle), size, 0.0, Finish::Concrete, grey, Surface::Concrete);
                }
            }
            Thing::Cover => {
                fixed(c, at(spot + up(0.575)), Vec3::new(1.8, 1.15, 0.45), 0.06, Finish::Concrete, grey, Surface::Concrete);
            }
            Thing::Lamp => {
                let mut shape = Shape::default();
                shape.cuboid(Transform::IDENTITY, Vec3::new(0.9, 0.05, 0.22), Vec3::new(1.0, 0.93, 0.80));
                c.spawn((Scenery, Drawn::new(Model::one(Finish::Glow, shape)), at(spot + up(HIGH - 0.23)), Visibility::default()))
                    .with_child((PointLight { color: Color::srgb(1.0, 0.90, 0.74), intensity: LAMP, range: 12.0, shadow_maps_enabled: false, ..default() }, at(up(-0.35))));
            }
            Thing::Lantern => {
                fixed(c, at(spot + up(1.7)), Vec3::new(0.12, 3.4, 0.12), 0.02, Finish::Paint, srgb(0.20, 0.22, 0.22), Surface::Steel);
                let mut m = Model::default();
                m.of(Finish::Paint).block(at(up(0.10)), Vec3::new(0.50, 0.10, 0.50), 0.02, srgb(0.20, 0.22, 0.22));
                m.of(Finish::Glow).cuboid(Transform::IDENTITY, Vec3::new(0.40, 0.12, 0.40), Vec3::new(1.0, 0.62, 0.26));
                c.spawn((Scenery, Drawn::new(m), at(spot + up(3.42)), Visibility::default()))
                    .with_child((PointLight { color: Color::srgb(1.0, 0.66, 0.34), intensity: LAMP * 1.6, range: 18.0, shadow_maps_enabled: false, ..default() }, at(up(-0.35))));
            }
            Thing::Door(needs, [r, g, b]) => {
                fixed(c, faces((DOOR + HIGH) / 2.0), Vec3::new(SIDE, HIGH - DOOR, 0.5), 0.0, finish, color, Surface::Concrete);
                // It goes into the wall at its side.
                let along = turn * Vec3::X;
                let beside = plan.at(x + along.x.round() as i32, z + along.z.round() as i32);
                let away = if beside == Thing::Wall { along } else { -along };
                let shut = spot + up(DOOR / 2.0 + 0.02);
                let m = scenery::door(SIDE, DOOR, srgb(r, g, b) * 0.42);
                // What it slides in.
                let mut frame = Shape::default();
                let paint = srgb(0.24, 0.25, 0.26);
                for x in [-1.0, 1.0] {
                    frame.block(at(Vec3::new(x * (SIDE / 2.0 - 0.02), 0.0, 0.0)), Vec3::new(0.10, DOOR, 0.40), 0.01, paint);
                }
                frame.block(at(up(DOOR / 2.0 - 0.03)), Vec3::new(SIDE, 0.10, 0.40), 0.01, paint);
                c.spawn((Scenery, Drawn::new(Model::one(Finish::Paint, frame)), at(shut).with_rotation(turn), Visibility::default()));
                c.spawn((
                    (Door { needs, shut, open: shut + away * (SIDE - 0.1), moved: 0.0, opens: false }, Scenery),
                    (RigidBody::Kinematic, Collider::cuboid(SIDE, DOOR, 0.12), Layer::fixed(), Solid::hollow(Surface::Steel, 0.006)),
                    (Drawn::new(m), at(shut).with_rotation(turn), Visibility::default()),
                ));
            }
            Thing::Start => start = spot,
            Thing::Check => {
                c.spawn((Checkpoint { passed: false }, Scenery, at(spot + up(1.0))));
            }
            Thing::Zone(flag) => {
                let mut shape = Shape::default();
                shape.cuboid(Transform::IDENTITY, Vec3::new(SIDE - 0.1, 0.02, SIDE - 0.1), srgb(0.10, 0.62, 0.22));
                c.spawn((Zone(zone()), Raises(flag), Scenery, at(spot + up(1.0)), Visibility::default())).with_child((Drawn::new(Model::one(Finish::Glow, shape)), at(up(-0.99)), Visibility::default()));
            }
            Thing::Trip(flag) => {
                c.spawn((Zone(zone()), Raises(flag), Scenery, at(spot + up(1.0))));
            }
            Thing::Guard(Guard { leash, waits, group, faces, round }) => {
                let faces = faces.map(|(x, z)| (-x as f32).atan2(-z as f32));
                let round = round.map(|n| plan.round(n).into_iter().map(|(x, z)| plan.spot(x, z)).collect()).unwrap_or_default();
                let mut post = c.spawn((Post { leash, waits, faces, round, once: true, ..default() }, Scenery, at(spot)));
                if let Some(flag) = group {
                    post.insert(Raises(flag));
                }
            }
            Thing::Lookout => {
                c.spawn((Post { leash: 1.0, once: true, ..default() }, Scenery, at(spot + up(RAISED))));
            }
            Thing::Item(item) => {
                items::spawn(c, item, spot);
            }
            Thing::Prize(item, flag) => {
                let prize = items::spawn(c, item, spot);
                c.entity(prize).insert(Raises(flag));
            }
            Thing::Prop(kind) => {
                put(kind, Vec3::ZERO);
            }
            Thing::Crates => {
                for (x, y) in [(-0.42, 0.0), (0.42, 0.0), (0.05, 0.803)] {
                    let off = Quat::from_rotation_y((chance - 0.5) * 0.7) * Vec3::X * x;
                    put(Kind::Crate, off + up(y));
                }
            }
            Thing::Target(flag) => {
                let drum = put(Kind::Fuel, Vec3::ZERO);
                put(Kind::Fuel, Vec3::new(0.62, 0.0, 0.1));
                put(Kind::Fuel, Vec3::new(-0.2, 0.0, 0.62));
                put(Kind::Gas, Vec3::new(-0.5, 0.0, -0.3));
                c.entity(drum).insert((Target, Raises(flag)));
            }
            Thing::Switch(flag, label) => {
                let desk = fixed(c, at(spot + up(0.55)), Vec3::new(0.7, 1.1, 0.45), 0.03, Finish::Paint, srgb(0.30, 0.36, 0.40), Surface::Steel);
                c.entity(desk).insert((Switch { label, pressed: false }, Raises(flag))).with_child((Drawn::new(lamp(srgb(0.95, 0.10, 0.05), 0.06)), Transform::from_xyz(0.0, 0.56, 0.02), Visibility::default()));
            }
        }
    }
    start
}

/// How bright the lamps are, lm; the sun outside is as bright as a sun.
const LAMP: f32 = 260_000.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        check::ways,
        controls::Intent,
        foes::Foe,
        guns::{CARBINE, PISTOL},
        harm::{How, Hurt},
        mission::{Mission, Place, Travel},
        plan,
        player::Player,
        tests::{game, run},
        tuning::Tuning,
        walker::Walker,
    };

    /// Walks where the map says, presses and takes what the steps ask for.
    /// Guards are blind and fall when met: this is about the way.
    fn play(number: usize) {
        let level = plan::get(number - 1).unwrap();
        let plan = &level.plan;
        let mut app = game(Place(number));
        {
            let mut tuning = app.world_mut().resource_mut::<Tuning>();
            (tuning.foes.blind, tuning.world.unhurt) = (true, true);
        }
        run(&mut app, 0.5);
        for (text, flag) in &level.steps {
            let mut spent = 0;
            while !app.world().resource::<Mission>().up(flag) {
                spent += 1;
                assert!(spent < 60 * 100, "{}: stuck at {:?} with {text:?}", level.name, app.world_mut().query_filtered::<&Transform, With<Player>>().single(app.world()).unwrap().translation);
                let world = app.world_mut();
                let (me, here) = world.query_filtered::<(Entity, &Transform), With<Player>>().single(world).map(|(e, t)| (e, t.translation)).unwrap();
                let foes: Vec<(Entity, Vec3)> = world.query_filtered::<(Entity, &Transform), With<Foe>>().iter(world).map(|(e, t)| (e, t.translation)).collect();
                for (foe, at) in foes.iter().filter(|f| f.1.distance(here) < 4.0) {
                    world.write_message(Hurt { body: *foe, part: *foe, amount: 500.0, push: Vec3::ZERO, at: *at, by: Some(me), how: How::Blast });
                }
                // The marker is what a player would follow.
                let marker = world.resource::<Mission>().marker;
                let flags = world.resource::<Mission>().flags.iter().copied().collect();
                let from = plan.square(here);
                let mut go = Vec3::ZERO;
                let mut look = Vec3::NEG_Z;
                if let Some(to) = marker {
                    look = to - here;
                    let ways = ways(plan, &flags, from);
                    let goal = plan.square(to);
                    let end = [(0, 0), (0, 1), (1, 0), (0, -1), (-1, 0)].iter().map(|d| (goal.0 + d.0, goal.1 + d.1)).find(|s| ways.contains_key(s));
                    if let Some(mut s) = end {
                        while ways[&s] != from && s != from {
                            s = ways[&s];
                        }
                        go = (plan.spot(s.0, s.1) - here).with_y(0.0);
                    }
                    // What can only be shot is not walked into.
                    if matches!(plan.at(goal.0, goal.1), Thing::Target(_)) && look.length() < 3.5 {
                        let target = world.query_filtered::<(Entity, &Transform), With<Target>>().iter(world).min_by(|a, b| a.1.translation.distance(here).total_cmp(&b.1.translation.distance(here))).map(|t| t.0);
                        if let Some(target) = target {
                            world.write_message(Hurt { body: target, part: target, amount: 500.0, push: Vec3::ZERO, at: to, by: Some(me), how: How::Blast });
                        }
                    }
                }
                let (mut player, mut intent) = world.query::<(&mut Player, &mut Intent)>().single_mut(world).unwrap();
                player.yaw = (-look.x).atan2(-look.z);
                let local = Quat::from_rotation_y(-player.yaw) * go;
                intent.go = if go.length() > 0.15 { Vec2::new(local.x, -local.z).normalize() } else { Vec2::ZERO };
                intent.grab = true;
                app.update();
            }
        }
        run(&mut app, 0.1);
        let mission = app.world().resource::<Mission>();
        assert!(mission.over && mission.fallen > 0);
        println!("{}: {:.0} s, {} of {} fallen", level.name, mission.time, mission.fallen, mission.posted);
        // On to the next, and nothing of the last one stays.
        let next = Place(number).next();
        app.world_mut().write_message(Travel(next));
        run(&mut app, 1.0);
        let world = app.world_mut();
        assert_eq!(*world.resource::<Place>(), next);
        assert!(!world.resource::<Mission>().over);
        let expected = if next.0 == 0 { 0 } else { plan::get(next.0 - 1).unwrap().plan.find(|t| matches!(t, Thing::Door(..))).len() };
        assert_eq!(world.query::<&Door>().iter(world).count(), expected);
        let (walker, at) = world.query_filtered::<(&Walker, &Transform), With<Player>>().single(world).unwrap();
        assert!(walker.grounded && walker.feet(at.translation).y.abs() < 0.1);
    }

    #[test]
    fn the_depot_can_be_walked_through() {
        play(1);
    }

    #[test]
    fn the_fuel_store_can_be_walked_through() {
        play(2);
    }

    #[test]
    fn the_relay_station_can_be_walked_through() {
        play(3);
    }

    #[test]
    fn the_harbour_can_be_walked_through() {
        play(4);
    }

    #[test]
    fn the_barracks_can_be_walked_through() {
        play(5);
    }

    #[test]
    fn the_fortress_can_be_walked_through() {
        play(6);
    }

    /// Moves the player, inside a step of the simulation: anywhere else it
    /// would be taken for a jerk and smoothed away.
    #[derive(Resource, Default)]
    struct Put(Option<Vec3>);

    /// The first level, with nobody who shoots.
    fn depot() -> App {
        quiet(1)
    }

    fn quiet(level: usize) -> App {
        let mut app = game(Place(level));
        app.init_resource::<Put>().add_systems(FixedUpdate, |mut put: ResMut<Put>, mut players: Query<&mut Transform, With<Player>>| {
            if let (Some(to), Ok(mut at)) = (put.0.take(), players.single_mut()) {
                at.translation = to;
            }
        });
        app.world_mut().resource_mut::<Tuning>().foes.blind = true;
        run(&mut app, 0.5);
        app
    }

    /// Puts the player there looking north, and lets them do something for
    /// a while: where their feet and what their speed was at each step.
    fn act(app: &mut App, from: Vec3, seconds: f32, mut what: impl FnMut(f32, &mut Intent)) -> Vec<(Vec3, f32, bool)> {
        app.world_mut().resource_mut::<Put>().0 = Some(from + Vec3::Y * 0.95);
        run(app, 0.2);
        (0..(seconds * 60.0) as usize)
            .map(|i| {
                let world = app.world_mut();
                let (mut player, mut intent) = world.query::<(&mut Player, &mut Intent)>().single_mut(world).unwrap();
                player.yaw = 0.0;
                *intent = Intent::default();
                what(i as f32 / 60.0, &mut intent);
                app.update();
                let world = app.world_mut();
                let (walker, at) = world.query_filtered::<(&Walker, &Transform), With<Player>>().single(world).unwrap();
                (walker.feet(at.translation), walker.velocity.with_y(0.0).length(), walker.sliding.is_some())
            })
            .collect()
    }

    /// Up on what is chest high and down behind it, but not up a wall.
    #[test]
    fn cover_can_be_climbed_over_and_walls_cannot() {
        let plan = &plan::get(0).unwrap().plan;
        let open = |x, z| matches!(plan.at(x, z), Thing::Open);
        let mut app = depot();
        let cover = plan.find(|t| t == Thing::Cover).into_iter().find(|&(x, z)| open(x, z - 1) && open(x, z + 1) && open(x, z - 2)).unwrap();
        let at = plan.spot(cover.0, cover.1);
        let went = act(&mut app, at + Vec3::Z * 1.2, 1.6, |t, i| (i.go, i.jump) = (Vec2::Y, (0.1..0.12).contains(&t)));
        let high = went.iter().map(|w| w.0.y).fold(0.0, f32::max);
        let last = went.last().unwrap().0;
        assert!((1.1..1.4).contains(&high), "{high} m up");
        assert!(last.z < at.z - 0.5 && last.y < 0.1, "at {last}, not beyond {at}");

        let wall = plan.find(|t| t == Thing::Wall).into_iter().find(|&(x, z)| z > 0 && open(x, z + 1) && open(x, z + 2)).unwrap();
        let went = act(&mut app, plan.spot(wall.0, wall.1 + 1), 1.5, |_, i| (i.go, i.jump) = (Vec2::Y, true));
        let high = went.iter().map(|w| w.0.y).fold(0.0, f32::max);
        assert!((0.5..1.3).contains(&high), "{high} m up a wall");
    }

    #[test]
    fn stairs_lead_up() {
        for level in 2..=3 {
            let plan = &plan::get(level - 1).unwrap().plan;
            let mut app = quiet(level);
            for (x, z, thing) in plan.all() {
                let Thing::Stairs(a, b) = thing else { continue };
                let way = Vec3::new(a as f32, 0.0, b as f32);
                for aside in [-0.6, 0.0, 0.6] {
                    let from = plan.spot(x, z) - way * 1.6 + Vec3::new(way.z, 0.0, way.x) * aside;
                    let went = act(&mut app, from, 1.5, |_, i| i.go = Vec2::new(way.x, -way.z));
                    let high = went.iter().map(|w| w.0.y).fold(0.0, f32::max);
                    assert!(high > RAISED - 0.1, "level {level}: only {high} m up the stairs at {x}, {z}, {aside} aside; at {}", went.last().unwrap().0);
                }
            }
        }
    }

    #[test]
    fn a_run_goes_on_as_a_slide() {
        let plan = &plan::get(0).unwrap().plan;
        let mut app = depot();
        // Room to the north of it.
        let (x, z) = plan.find(|t| t == Thing::Open).into_iter().find(|&(x, z)| (0..6).all(|k| matches!(plan.at(x, z - k), Thing::Open))).unwrap();
        let went = act(&mut app, plan.spot(x, z), 2.6, |t, i| (i.go, i.run, i.crouch) = (Vec2::Y, true, t > 0.7));
        let slid: Vec<_> = went.iter().filter(|w| w.2).collect();
        assert!(slid.len() > 20, "{} steps", slid.len());
        let far = slid[0].0.distance(slid.last().unwrap().0);
        assert!((2.0..6.0).contains(&far), "{far} m");
        assert!(went.last().unwrap().1 < 2.5, "crouched at last, {} m/s", went.last().unwrap().1);
    }

    #[test]
    fn the_dead_start_again_at_the_checkpoint_with_what_they_had() {
        let mut app = depot();
        let plan = &plan::get(0).unwrap().plan;
        let check = plan.find(|t| t == Thing::Check)[0];
        let there = plan.spot(check.0, check.1);
        let world = app.world_mut();
        let me = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
        world.resource_mut::<Put>().0 = Some(there + Vec3::Y * 0.95);
        run(&mut app, 0.2);
        let begin = *app.world().resource::<crate::player::Begin>();
        assert!(begin.at.with_y(0.0).distance(there) < 0.1, "{begin:?}, at {:?}", app.world().get::<Transform>(me));
        app.world_mut().get_mut::<crate::guns::Arsenal>(me).unwrap().loaded[PISTOL] = 3;
        app.world_mut().resource_mut::<Put>().0 = Some(there + Vec3::new(4.0, 0.95, 0.0));
        run(&mut app, 0.1);
        app.world_mut().write_message(Hurt { body: me, part: me, amount: 5000.0, push: Vec3::ZERO, at: there, by: None, how: How::Blast });
        run(&mut app, 4.0);
        let world = app.world_mut();
        assert_eq!(world.resource::<Mission>().deaths, 1);
        let (player, at, arsenal) = world.query::<(&Player, &Transform, &crate::guns::Arsenal)>().single(world).unwrap();
        assert!(player.dead.is_none() && player.health == 100.0);
        assert!(at.translation.with_y(0.0).distance(there) < 0.3, "at {}, not {there}", at.translation);
        assert_eq!(arsenal.loaded[PISTOL], 3);
        assert!(!arsenal.has[CARBINE]);
    }
}
