//! Where one can walk, and what one can be behind: a grid over the place,
//! read every now and then from what stands there. The guards find their way
//! with it round walls and through doors, and to the next cover.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    mission::{Door, Mission},
    props::Kind,
};

/// m: a cell's side; how far walkers keep from what stands about; and how
/// near a cell is to cover that counts as behind it.
const CELL: f32 = 0.5;
const ROOM: f32 = 0.36;
const BEHIND: f32 = 0.95;

/// s between two looks round: crates get pushed about, doors unlocked.
const EVERY: f32 = 0.7;

/// Steps an A* takes at most before it gives up.
const STEPS: usize = 60_000;

const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

type Cell = (i32, i32);

#[derive(Resource, Default)]
pub struct Ways {
    from: Vec2,
    wide: i32,
    deep: i32,
    /// Where nobody can stand.
    shut: Vec<bool>,
    /// Behind something chest high.
    low: Vec<bool>,
    due: f32,
}

/// The map is up to date after this.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Surveying;

pub struct WaysPlugin;

impl Plugin for WaysPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ways>().add_systems(FixedUpdate, survey.in_set(Surveying));
    }
}

fn survey(time: Res<Time>, mission: Res<Mission>, mut ways: ResMut<Ways>, things: Query<(&ColliderAabb, &RigidBody, Option<&Kind>, Option<&Door>)>) {
    ways.due -= time.delta_secs();
    if ways.due > 0.0 {
        return;
    }
    ways.due = EVERY;
    let mut boxes = Vec::new();
    let (mut from, mut to) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    for (aabb, body, kind, door) in &things {
        let (a, b) = (aabb.min, aabb.max);
        if !(a.is_finite() && b.is_finite()) || (b - a).max_element() > 1e4 {
            continue;
        }
        let counts = match (door, kind, body) {
            // One opens to whoever comes, the other waits for its flag.
            (Some(door), ..) => door.needs.is_some_and(|flag| !mission.up(flag)),
            // What a kick moves is no obstacle.
            (None, Some(kind), _) => matches!(kind, Kind::Crate | Kind::Drum | Kind::Fuel | Kind::Block | Kind::Table | Kind::Pallet),
            (None, None, RigidBody::Static) => true,
            _ => false,
        };
        if !counts {
            continue;
        }
        if *body == RigidBody::Static {
            (from, to) = (from.min(a.xz()), to.max(b.xz()));
        }
        // Not what one steps over, nor what is overhead.
        if b.y > 0.45 && a.y < 1.6 {
            boxes.push((a, b, kind.is_none()));
        }
    }
    if from.x >= to.x || from.y >= to.y {
        *ways = Ways { due: 0.0, ..default() };
        return;
    }
    let (wide, deep) = (((to.x - from.x) / CELL).ceil() as i32, ((to.y - from.y) / CELL).ceil() as i32);
    let cells = (wide * deep) as usize;
    (ways.from, ways.wide, ways.deep) = (from, wide, deep);
    ways.shut.clear();
    ways.shut.resize(cells, false);
    ways.low.clear();
    ways.low.resize(cells, false);
    for (a, b, fixed) in boxes {
        let cover = fixed && (0.9..1.5).contains(&b.y) && a.y < 0.3;
        if cover {
            ways.fill(a, b, BEHIND, |w, i| w.low[i] = true);
        }
        ways.fill(a, b, ROOM, |w, i| w.shut[i] = true);
    }
}

impl Ways {
    fn fill(&mut self, a: Vec3, b: Vec3, more: f32, mut set: impl FnMut(&mut Self, usize)) {
        // Those whose middle is inside.
        let low = ((a.xz() - more - self.from) / CELL - 0.5).ceil().as_ivec2().max(IVec2::ZERO);
        let high = ((b.xz() + more - self.from) / CELL - 0.5).floor().as_ivec2().min(IVec2::new(self.wide - 1, self.deep - 1));
        for z in low.y..=high.y {
            for x in low.x..=high.x {
                set(self, (z * self.wide + x) as usize);
            }
        }
    }

    fn cell(&self, at: Vec3) -> Cell {
        let c = ((at.xz() - self.from) / CELL).floor();
        (c.x as i32, c.y as i32)
    }

    fn spot(&self, (x, z): Cell) -> Vec3 {
        let p = self.from + (Vec2::new(x as f32, z as f32) + 0.5) * CELL;
        Vec3::new(p.x, 0.0, p.y)
    }

    fn index(&self, (x, z): Cell) -> Option<usize> {
        ((0..self.wide).contains(&x) && (0..self.deep).contains(&z)).then_some((z * self.wide + x) as usize)
    }

    fn free(&self, cell: Cell) -> bool {
        self.index(cell).is_some_and(|i| !self.shut[i])
    }

    /// The nearest free cell: people press against things.
    fn near(&self, at: Vec3) -> Option<Cell> {
        let (x, z) = self.cell(at);
        (0..=3i32).find_map(|r| {
            (-r..=r)
                .flat_map(|a| (-r..=r).map(move |b| (a, b)))
                .filter(|(a, b)| a.abs().max(b.abs()) == r)
                .map(|(a, b)| (x + a, z + b))
                .filter(|c| self.free(*c))
                .min_by(|a, b| self.spot(*a).distance_squared(at.with_y(0.0)).total_cmp(&self.spot(*b).distance_squared(at.with_y(0.0))))
        })
    }

    /// Those beside a cell, and how far they are. Not through corners.
    fn beside(&self, cell: Cell) -> impl Iterator<Item = (Cell, u32)> + '_ {
        AROUND.into_iter().filter_map(move |(a, b)| {
            let to = (cell.0 + a, cell.1 + b);
            let slant = a != 0 && b != 0;
            let goes = self.free(to) && (!slant || (self.free((cell.0 + a, cell.1)) && self.free((cell.0, cell.1 + b))));
            goes.then_some((to, if slant { 14 } else { 10 }))
        })
    }

    /// Whether one can walk straight from one place to the other.
    pub fn open(&self, a: Vec3, b: Vec3) -> bool {
        let n = (a.with_y(0.0).distance(b.with_y(0.0)) / (CELL * 0.4)).ceil().max(1.0) as i32;
        (0..=n).all(|i| self.free(self.cell(a.lerp(b, i as f32 / n as f32))))
    }

    /// The way on foot: the corners it goes round, and its end.
    pub fn path(&self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        let (start, goal) = (self.near(from)?, self.near(to)?);
        let guess = |c: Cell| {
            let (a, b) = ((c.0 - goal.0).unsigned_abs(), (c.1 - goal.1).unsigned_abs());
            10 * a.max(b) + 4 * a.min(b)
        };
        // By cell: from where, and how far.
        let index = |c: Cell| (c.1 * self.wide + c.0) as usize;
        let mut came: Vec<(Cell, u32)> = vec![((0, 0), u32::MAX); self.shut.len()];
        came[index(start)] = (start, 0);
        let mut next = BinaryHeap::from([Reverse((guess(start), 0, start))]);
        let mut steps = 0;
        while let Some(Reverse((_, far, cell))) = next.pop() {
            if cell == goal {
                break;
            }
            if came[index(cell)].1 < far {
                continue;
            }
            steps += 1;
            if steps > STEPS {
                return None;
            }
            for (to, more) in self.beside(cell) {
                let far = far + more;
                if far < came[index(to)].1 {
                    came[index(to)] = (cell, far);
                    next.push(Reverse((far + guess(to), far, to)));
                }
            }
        }
        if came[index(goal)].1 == u32::MAX {
            return None;
        }
        let mut cells = vec![goal];
        while *cells.last()? != start {
            cells.push(came[index(*cells.last()?)].0);
        }
        cells.reverse();
        // Straight wherever that goes.
        let spots: Vec<Vec3> = cells.iter().map(|c| self.spot(*c)).collect();
        let mut path = Vec::new();
        let mut at = 0;
        while at + 1 < spots.len() {
            let on = (at + 1..spots.len()).rev().find(|&k| k == at + 1 || self.open(spots[at], spots[k])).unwrap_or(at + 1);
            path.push(spots[on]);
            at = on;
        }
        if path.is_empty() {
            path.push(spots[0]);
        }
        Some(path)
    }

    /// Everywhere one gets to from there within so many metres on foot, how
    /// far that is, and whether it is behind something chest high.
    pub fn about(&self, from: Vec3, far: f32) -> Vec<(Vec3, f32, bool)> {
        let Some(start) = self.near(from) else { return Vec::new() };
        let most = (far / CELL * 10.0) as u32;
        let mut done: HashMap<Cell, u32> = HashMap::from([(start, 0)]);
        let mut next = BinaryHeap::from([Reverse((0u32, start))]);
        let mut all = Vec::new();
        while let Some(Reverse((far, cell))) = next.pop() {
            if done[&cell] < far {
                continue;
            }
            all.push((self.spot(cell), far as f32 / 10.0 * CELL, self.index(cell).is_some_and(|i| self.low[i])));
            for (to, more) in self.beside(cell) {
                let far = far + more;
                if far <= most && done.get(&to).is_none_or(|d| far < *d) {
                    done.insert(to, far);
                    next.push(Reverse((far, to)));
                }
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        foes::Post,
        mission::Place,
        player::Begin,
        tests::{game, run},
        tuning::Tuning,
    };

    /// Whoever stands guard on the ground gets to where the player begins,
    /// as soon as the doors are open; and no way leads through a wall.
    #[test]
    fn every_guard_finds_the_way_to_the_start() {
        for level in 1..Place::count() {
            let mut app = game(Place(level));
            app.world_mut().resource_mut::<Tuning>().foes.blind = true;
            run(&mut app, 0.3);
            let world = app.world_mut();
            let flags: Vec<_> = world.query::<&Door>().iter(world).filter_map(|d| d.needs).collect();
            flags.into_iter().for_each(|f| world.resource_mut::<Mission>().raise(f));
            run(&mut app, 1.0);
            let world = app.world_mut();
            let start = world.resource::<Begin>().at;
            let posts: Vec<Vec3> = world.query_filtered::<&Transform, With<Post>>().iter(world).map(|t| t.translation).filter(|p| p.y < 0.5).collect();
            assert!(posts.len() > 4);
            let ways = world.resource::<Ways>();
            for post in posts {
                let path = ways.path(post, start).unwrap_or_else(|| panic!("level {level}: no way from {post}"));
                assert!(path.last().unwrap().distance(start) < 1.0, "level {level}: from {post} to {:?}", path.last());
                assert!(path.windows(2).all(|w| w[0].distance(w[1]) < 0.75 || ways.open(w[0], w[1])));
            }
            let covers = ways.about(start, 30.0).iter().filter(|a| a.2).count();
            assert!(covers > 20, "level {level}: {covers} places behind something");
        }
    }
}
