//! The levels, drawn as maps: a letter is a square of two by two metres,
//! north is up. What a letter stands for is in [`common`], and beside each
//! map for what only that level has. Everything that has to happen in some
//! order goes by flags, see `mission`.
//!
//! The tests walk through every level: one that cannot be finished fails.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    foes::Post,
    guns::{CARBINE, LIFTER, PISTOL, RIFLE, SHOTGUN},
    harm::{Layer, Solid, Surface},
    items::{self, Item},
    look::{Drawn, Finish, Model},
    mission::{Checkpoint, Door, EXIT, Raises, Scenery, Switch, Target, Zone},
    props::{self, Kind},
    shapes::{Shape, srgb},
    sky::Mood,
    textures::hash,
    yard::fixed,
};

pub struct Level {
    pub name: &'static str,
    pub mood: Mood,
    /// What one starts with, and how many rounds beside those loaded.
    pub arms: &'static [(usize, u32)],
    /// What to do, and the flag that says it is done; the last is `EXIT`.
    pub steps: &'static [(&'static str, &'static str)],
    walls: (Finish, [f32; 3]),
    legend: &'static [(char, Thing)],
    map: &'static str,
}

const RED: [f32; 3] = [0.90, 0.12, 0.08];

pub static LEVELS: [Level; 3] = [
    Level {
        name: "1  Depot",
        mood: Mood::Afternoon,
        arms: &[(PISTOL, 0)],
        steps: &[("Take the carbine", "carbine"), ("Find the red key in the office", "red key"), ("Leave through the red gate", EXIT)],
        walls: (Finish::Brick, [0.60, 0.36, 0.28]),
        legend: &[('G', Thing::Prize(Item::Gun(CARBINE), "carbine")), ('K', Thing::Prize(Item::Key(RED), "red key")), ('R', Thing::Door(Some("red key"), RED))],
        map: "
##########################
#....bb....EE....bb.....m#
#...x......EE......x.....#
#......f.........f.......#
#..c......x..x......c....#
#..C.........f......C..2.#
############RR############
#.2.C......!!......#,,K,,#
#...c...x......x...#,o,,,#
#....f.............D,,f,,#
#.......x..f...x...#,,,o,#
#.b................#a,,c,#
#.bb....x......x...#######
#..........f..........n..#
######D############w######
#,,,,,,,,#,,,,,,,,,,,,,,,#
#,o,c,,,o#,,o,,c,,,,o,,2,#
#,,,C,g,,D,,,f,C,,,,,,,m,#
#,,,,,,,,#,,,,,,,,,,f,,,,#
#,,o,,o,,#,o,,,,,,,o,,,,,#
##########,,,,C,,,,,,,,,,#
#........###D#############
#..d..........x......c...#
#.....t.....G.........C..#
#....S.......x........n..#
##########################",
    },
    Level {
        name: "2  Fuel store",
        mood: Mood::Night,
        arms: &[(PISTOL, 0), (CARBINE, 60)],
        steps: &[("Blow up the fuel", "fuel"), ("They are awake: get out by the south gate", EXIT)],
        walls: (Finish::Concrete, [0.62, 0.60, 0.55]),
        legend: &[
            ('T', Thing::Target("fuel")),
            ('Y', Thing::Door(Some("fuel"), [0.85, 0.60, 0.10])),
            ('r', Thing::Guard { leash: 20.0, waits: Some("fuel"), group: None }),
            ('s', Thing::Item(Item::Gun(SHOTGUN))),
        ],
        map: "
##############################
#*..T..b.#,,,,,,,,,,#.b..T..*#
#.x......#,o,,,T,,o,#......x.#
#....f...D,,,,,,,,,,D...f....#
#..c.....#,,f,,,,,,,#.....c..#
#.C...x..#,,,C,,C,f,#..x...C.#
#........#,o,,,,,,o,#........#
#b......*####DD######*......b#
#..............!.............#
#...=H.....x.....x.....H=....#
#...==<...........m...>==....#
#........................f...#
#*...x....c...*....x........*#
##w####...C........C...####w##
#,,,,,,#....f......f..#,,,,,,#
#,o,2,,D..x.......x...D,,o,3,#
#,,,a,,#......b.b.....#,m,,c,#
#,n,C,,#..............#,,,,,,#
########*.x...S.s.x..*########
#,,,,,,#..............#,,,,,,#
#,r,,r,Y....x...x.....Y,r,,r,#
#,,,,,,#..............#,,,,,,#
##############YY##############
#...........*EEEE*...........#
##############################",
    },
    Level {
        name: "3  Relay station",
        mood: Mood::Overcast,
        arms: &[(PISTOL, 0), (SHOTGUN, 14), (CARBINE, 90), (RIFLE, 15)],
        steps: &[
            ("Start the west generator", "west power"),
            ("Start the east generator", "east power"),
            ("Send the signal from the station", "signal"),
            ("Hold the station", "attack"),
            ("Leave to the north", EXIT),
        ],
        walls: (Finish::Concrete, [0.50, 0.54, 0.56]),
        legend: &[
            ('L', Thing::Switch("west power", "start the west generator")),
            ('R', Thing::Switch("east power", "start the east generator")),
            ('P', Thing::Switch("signal", "send the signal")),
            ('W', Thing::Door(Some("west power"), [0.15, 0.45, 0.75])),
            ('U', Thing::Door(Some("east power"), [0.15, 0.45, 0.75])),
            ('Q', Thing::Door(Some("signal"), [0.85, 0.60, 0.10])),
            ('Z', Thing::Door(Some("attack"), [0.15, 0.60, 0.25])),
            ('q', Thing::Guard { leash: 25.0, waits: Some("signal"), group: Some("attack") }),
            ('l', Thing::Item(Item::Gun(LIFTER))),
        ],
        map: "
################################
#....x.......EEEE.......x......#
#..c....x..............x....c..#
#..............................#
###############ZZ###############
#,,,,,,#,,,,,,,,,,,,,,,,#,,,,,,#
#,q,,,,Q,o,,,c,,,,c,,o,,Q,,,,q,#
#,,,,q,#,,,,,,,,P,,,,,,,#,q,,,,#
#,o,,,,#,,C,,,,,,,,,,C,,#,,,,o,#
#,,,,,,Q,,,,c,,,,,,c,,,,Q,,,,,,#
#,,,,,,#,m,,,,,l,,,,,,3,#,,,,,,#
########,,,,,C,,,,C,,,,,########
#......#,o,,,,,,,,,,,,o,#......#
#..f...#,,a,,,,!!,,,,2,,#...f..#
#......########WW########......#
#..x...########,,########...x..#
#......########UU########......#
#..........x........x..........#
#.x..........................x.#
#....==H.....x....x.....H==....#
#....===<..............>===....#
#..............................#
#####D####....b.....b....###D###
#,,,,,,,o#..x..........x.#,,o,,#
#,f,,c,,,#.....c....C....#,,f,,#
#,,,,,,,,w...x....x......wc,,,,#
#,,,,,,2,#......f........#,,,,,#
#,,,,L,,,#...............#a,R,,#
##########...x......x....#######
#.n..........................4.#
#.....x........S........x......#
################################",
    },
];

/// Health comes back by itself only up to here; the rest is lying about.
pub const MENDS: f32 = 35.0;

/// m: a square's side, the walls' height, a door's, a platform's.
const SIDE: f32 = 2.0;
const HIGH: f32 = 3.2;
const DOOR: f32 = 2.3;
const RAISED: f32 = 1.5;

/// What a letter on a map stands for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Thing {
    Wall,
    Window,
    /// Outside; under a roof; on a platform.
    Open,
    Roofed,
    Raised,
    /// Up to a platform, this way on the map: x east, y south.
    Stairs(i32, i32),
    /// Chest high concrete, to be behind.
    Cover,
    Lamp,
    /// Outside, on a pole.
    Lantern,
    /// Opens by itself, or when the flag is up; its colour.
    Door(Option<&'static str>, [f32; 3]),
    Start,
    Check,
    /// To enter it raises the flag.
    Zone(&'static str),
    /// Goes no further than the leash; comes when `waits` is up; raises
    /// `group` with the last of the others in it.
    Guard { leash: f32, waits: Option<&'static str>, group: Option<&'static str> },
    /// The same, up on a platform.
    Lookout,
    Item(Item),
    /// One that raises a flag.
    Prize(Item, &'static str),
    Prop(Kind),
    Crates,
    /// Drums to blow up; the flag is for all of them.
    Target(&'static str),
    Switch(&'static str, &'static str),
}

fn common(letter: char) -> Option<Thing> {
    Some(match letter {
        '#' => Thing::Wall,
        'w' => Thing::Window,
        '.' => Thing::Open,
        ',' => Thing::Roofed,
        '=' => Thing::Raised,
        '^' => Thing::Stairs(0, -1),
        'v' => Thing::Stairs(0, 1),
        '<' => Thing::Stairs(-1, 0),
        '>' => Thing::Stairs(1, 0),
        'x' => Thing::Cover,
        'o' => Thing::Lamp,
        '*' => Thing::Lantern,
        'D' => Thing::Door(None, [0.35, 0.38, 0.40]),
        'S' => Thing::Start,
        '!' => Thing::Check,
        'E' => Thing::Zone(EXIT),
        'f' => Thing::Guard { leash: 6.0, waits: None, group: None },
        'H' => Thing::Lookout,
        'm' => Thing::Item(Item::Health(35.0)),
        'a' => Thing::Item(Item::Armour(50.0)),
        'n' => Thing::Item(Item::Grenades(2)),
        '2' => Thing::Item(Item::Rounds(CARBINE, 30)),
        '3' => Thing::Item(Item::Rounds(SHOTGUN, 7)),
        '4' => Thing::Item(Item::Rounds(RIFLE, 10)),
        'c' => Thing::Prop(Kind::Crate),
        'C' => Thing::Crates,
        'b' => Thing::Prop(Kind::Fuel),
        'g' => Thing::Prop(Kind::Gas),
        'd' => Thing::Prop(Kind::Drum),
        't' => Thing::Prop(Kind::Tyre),
        _ => return None,
    })
}

/// A map, read.
struct Plan {
    wide: i32,
    deep: i32,
    things: Vec<Thing>,
}

impl Plan {
    fn read(level: &Level) -> Self {
        let rows: Vec<&str> = level.map.trim().lines().collect();
        let wide = rows[0].len();
        let things = rows
            .iter()
            .enumerate()
            .flat_map(|(z, row)| {
                assert_eq!(row.len(), wide, "{}: row {z} is not as wide as the first", level.name);
                row.chars().map(move |c| level.legend.iter().find(|l| l.0 == c).map(|l| l.1).or_else(|| common(c)).unwrap_or_else(|| panic!("{}: row {z} has a {c:?}, which means nothing", level.name)))
            })
            .collect();
        Self { wide: wide as i32, deep: rows.len() as i32, things }
    }

    /// Outside of the map all is wall.
    fn at(&self, x: i32, z: i32) -> Thing {
        if (0..self.wide).contains(&x) && (0..self.deep).contains(&z) { self.things[(z * self.wide + x) as usize] } else { Thing::Wall }
    }

    fn all(&self) -> impl Iterator<Item = (i32, i32, Thing)> + '_ {
        self.things.iter().enumerate().map(|(i, t)| (i as i32 % self.wide, i as i32 / self.wide, *t))
    }

    /// The middle of a square, on the ground.
    fn spot(&self, x: i32, z: i32) -> Vec3 {
        Vec3::new((x as f32 + 0.5 - self.wide as f32 / 2.0) * SIDE, 0.0, (z as f32 + 0.5 - self.deep as f32 / 2.0) * SIDE)
    }

    /// Which squares have a roof: those that say so, and what stands
    /// beside them that is neither wall nor open.
    fn roofs(&self) -> Vec<bool> {
        let mut roofs: Vec<Option<bool>> = self
            .things
            .iter()
            .map(|t| match t {
                Thing::Roofed | Thing::Lamp => Some(true),
                Thing::Open | Thing::Lantern | Thing::Raised | Thing::Lookout | Thing::Stairs(..) | Thing::Wall | Thing::Window | Thing::Door(..) => Some(false),
                _ => None,
            })
            .collect();
        while roofs.contains(&None) {
            let before = roofs.clone();
            for (i, roof) in roofs.iter_mut().enumerate().filter(|(_, r)| r.is_none()) {
                let (x, z) = (i as i32 % self.wide, i as i32 / self.wide);
                let beside = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(a, b)| (x + a, z + b));
                let known = |p: &(i32, i32)| !matches!(self.at(p.0, p.1), Thing::Wall | Thing::Window | Thing::Door(..));
                *roof = beside.iter().filter(|p| known(p)).find_map(|p| before[(p.1 * self.wide + p.0) as usize]);
            }
            assert!(before != roofs, "a thing is walled in");
        }
        roofs.into_iter().map(|r| r == Some(true)).collect()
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
    let plan = Plan::read(level);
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
    fixed(c, at(up(-0.5)), Vec3::new(wide + 80.0, 1.0, deep + 80.0), 0.0, Finish::Sand, sand, Surface::Dirt);
    for square in plan.boxes(|x, z| plan.at(x, z) == Thing::Wall) {
        let (place, size) = over(square, 0.0, HIGH);
        fixed(c, place, size, 0.0, finish, color, Surface::Concrete);
        // A foot and a coping, or it is only a slab.
        let (foot, wider) = (over(square, 0.0, 0.32), Vec3::new(0.07, 0.0, 0.07));
        let top = over(square, HIGH, HIGH + 0.14);
        for (at, size) in [(foot.0, foot.1 + wider), (top.0, top.1 + wider * 2.0)] {
            let mut shape = Shape::default();
            shape.block(Transform::IDENTITY, size, 0.02, grey * 0.8);
            c.spawn((Scenery, Drawn::new(Model::one(Finish::Concrete, shape)), at, Visibility::default()));
        }
    }
    let roofs = plan.roofs();
    let roofed = |x: i32, z: i32| roofs[(z * plan.wide + x) as usize];
    for square in plan.boxes(roofed) {
        let (place, size) = over(square, HIGH - 0.2, HIGH);
        fixed(c, place, size, 0.0, Finish::Concrete, grey, Surface::Concrete);
    }
    for square in plan.boxes(|x, z| roofed(x, z) || matches!(plan.at(x, z), Thing::Door(..) | Thing::Window)) {
        let (place, size) = over(square, -0.5, 0.015);
        fixed(c, place, size, 0.0, Finish::Concrete, grey, Surface::Concrete);
    }
    for square in plan.boxes(|x, z| matches!(plan.at(x, z), Thing::Raised | Thing::Lookout)) {
        let (place, size) = over(square, 0.0, RAISED);
        fixed(c, place, size, 0.03, Finish::Concrete, grey, Surface::Concrete);
    }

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
            Thing::Wall | Thing::Open | Thing::Roofed | Thing::Raised => {}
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
                let mut m = Model::default();
                m.of(Finish::Paint).block(Transform::IDENTITY, Vec3::new(SIDE - 0.02, DOOR, 0.12), 0.01, srgb(r, g, b));
                for y in [-0.7, 0.0, 0.7] {
                    m.of(Finish::Steel).block(at(up(y)), Vec3::new(SIDE - 0.2, 0.06, 0.15), 0.01, Vec3::splat(0.4));
                }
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
            Thing::Guard { leash, waits, group } => {
                let mut post = c.spawn((Post { leash, waits, once: true, ..default() }, Scenery, at(spot)));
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
    use std::collections::{HashMap, HashSet, VecDeque};

    use super::*;
    use crate::{
        controls::Intent,
        foes::Foe,
        harm::{How, Hurt},
        mission::{Mission, Place, Travel},
        player::Player,
        tests::{game, run},
        tuning::Tuning,
        walker::Walker,
    };

    type Square = (i32, i32);

    /// One can stand there, with those flags up.
    fn free(plan: &Plan, flags: &HashSet<&str>, (x, z): Square) -> bool {
        match plan.at(x, z) {
            Thing::Wall | Thing::Window | Thing::Cover | Thing::Lantern | Thing::Crates | Thing::Prop(_) | Thing::Target(_) | Thing::Switch(..) => false,
            Thing::Door(needs, _) => needs.is_none_or(|f| flags.contains(f)),
            _ => true,
        }
    }

    /// From one square to the next: up only by the stairs.
    fn passes(plan: &Plan, from: Square, to: Square) -> bool {
        let way = (to.0 - from.0, to.1 - from.1);
        let high = |s: Square| matches!(plan.at(s.0, s.1), Thing::Raised | Thing::Lookout);
        let along = |s: Square| if let Thing::Stairs(x, z) = plan.at(s.0, s.1) { Some((x, z) == way || (-x, -z) == way) } else { None };
        match (along(from), along(to)) {
            (None, None) => high(from) == high(to),
            (a, b) => a.unwrap_or(true) && b.unwrap_or(true),
        }
    }

    /// Everywhere one gets to, and from where.
    fn ways(plan: &Plan, flags: &HashSet<&str>, from: Square) -> HashMap<Square, Square> {
        let mut came = HashMap::from([(from, from)]);
        let mut next = VecDeque::from([from]);
        while let Some(s) = next.pop_front() {
            for (a, b) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let to = (s.0 + a, s.1 + b);
                if !came.contains_key(&to) && free(plan, flags, to) && passes(plan, s, to) {
                    came.insert(to, s);
                    next.push_back(to);
                }
            }
        }
        came
    }

    fn find(plan: &Plan, wanted: impl Fn(Thing) -> bool) -> Vec<Square> {
        plan.all().filter(|(.., t)| wanted(*t)).map(|(x, z, _)| (x, z)).collect()
    }

    /// Where to go for a flag: any square on or beside what raises it.
    fn sources(plan: &Plan, flag: &str) -> Vec<Square> {
        find(plan, |t| match t {
            Thing::Zone(f) | Thing::Prize(_, f) | Thing::Target(f) | Thing::Switch(f, _) => f == flag,
            Thing::Guard { group, .. } => group == Some(flag),
            _ => false,
        })
    }

    #[test]
    fn every_level_can_be_finished_on_paper() {
        for level in &LEVELS {
            let plan = Plan::read(level);
            let starts = find(&plan, |t| t == Thing::Start);
            assert_eq!(starts.len(), 1, "{}", level.name);
            assert_eq!(level.steps.last().unwrap().1, EXIT);
            for i in 0..plan.wide.max(plan.deep) {
                for (x, z) in [(i.min(plan.wide - 1), 0), (i.min(plan.wide - 1), plan.deep - 1), (0, i.min(plan.deep - 1)), (plan.wide - 1, i.min(plan.deep - 1))] {
                    assert_eq!(plan.at(x, z), Thing::Wall, "{}: a hole at {x}, {z}", level.name);
                }
            }
            let mut flags = HashSet::new();
            for (_, flag) in level.steps {
                let reached = ways(&plan, &flags, starts[0]);
                let sources = sources(&plan, flag);
                assert!(!sources.is_empty(), "{}: nothing raises {flag}", level.name);
                // Who waits for a flag comes out by themselves.
                flags.insert(*flag);
                let after = ways(&plan, &flags, starts[0]);
                let waits = |s: &Square| matches!(plan.at(s.0, s.1), Thing::Guard { .. });
                for s in &sources {
                    let near = |ways: &HashMap<Square, Square>| [(0, 0), (0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|d| ways.contains_key(&(s.0 + d.0, s.1 + d.1)));
                    assert!(near(&reached) || (waits(s) && near(&after)), "{}: no way to {flag} at {s:?}", level.name);
                }
            }
            // And nothing is put where nobody can get it.
            let reached = ways(&plan, &flags, starts[0]);
            for s in find(&plan, |t| matches!(t, Thing::Item(_) | Thing::Guard { .. } | Thing::Lookout | Thing::Check)) {
                assert!(reached.contains_key(&s), "{}: no way to {:?} at {s:?}", level.name, plan.at(s.0, s.1));
            }
        }
    }

    /// Walks where the map says, presses and takes what the steps ask for.
    /// Guards are blind and fall when met: this is about the way.
    fn play(number: usize) {
        let level = &LEVELS[number - 1];
        let plan = Plan::read(level);
        let mut app = game(Place(number));
        {
            let mut tuning = app.world_mut().resource_mut::<Tuning>();
            (tuning.foes.blind, tuning.world.unhurt) = (true, true);
        }
        run(&mut app, 0.5);
        for (text, flag) in level.steps {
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
                let square = |p: Vec3| ((p.x / SIDE + plan.wide as f32 / 2.0).floor() as i32, (p.z / SIDE + plan.deep as f32 / 2.0).floor() as i32);
                let from = square(here);
                let mut go = Vec3::ZERO;
                let mut look = Vec3::NEG_Z;
                if let Some(to) = marker {
                    look = to - here;
                    let ways = ways(&plan, &flags, from);
                    let goal = square(to);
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
        let expected = if next.0 == 0 { 0 } else { find(&Plan::read(&LEVELS[next.0 - 1]), |t| matches!(t, Thing::Door(..))).len() };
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

    /// Moves the player, inside a step of the simulation: anywhere else it
    /// would be taken for a jerk and smoothed away.
    #[derive(Resource, Default)]
    struct Put(Option<Vec3>);

    #[test]
    fn the_dead_start_again_at_the_checkpoint_with_what_they_had() {
        let mut app = game(Place(1));
        app.init_resource::<Put>().add_systems(FixedUpdate, |mut put: ResMut<Put>, mut players: Query<&mut Transform, With<Player>>| {
            if let (Some(to), Ok(mut at)) = (put.0.take(), players.single_mut()) {
                at.translation = to;
            }
        });
        run(&mut app, 0.5);
        let plan = Plan::read(&LEVELS[0]);
        let check = find(&plan, |t| t == Thing::Check)[0];
        let there = plan.spot(check.0, check.1);
        let world = app.world_mut();
        world.resource_mut::<Tuning>().foes.blind = true;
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
