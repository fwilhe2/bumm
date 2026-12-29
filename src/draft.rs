//! What the editor does to a level, without the window: putting things down
//! so that the rest still fits, walls round a room, rows more or less, names
//! that change everywhere at once.

use crate::{
    check::raises,
    guns::{CARBINE, LIFTER, RIFLE, SHOTGUN},
    items::Item,
    mission::EXIT,
    plan::{Guard, LARGEST, Level, Plan, SMALLEST, STEEL, Square, Thing, word},
    props::Kind,
};

/// Stands in a brush for a flag that is found when it is put down.
const ANY: &str = "";

const fn guard(faces: Option<(i32, i32)>, waits: Option<&'static str>, leash: f32, round: Option<u8>) -> Thing {
    Thing::Guard(Guard { leash, waits, group: None, faces, round })
}

/// What there is to put down, by what it is for: its name, what it does.
pub const PALETTE: &[(&str, &[(&str, &str, Thing)])] = &[
    (
        "Building",
        &[
            ("Wall", "Nobody sees or gets through.", Thing::Wall),
            ("Floor, roofed", "Inside.", Thing::Roofed),
            ("Ground", "Outside, under the sky.", Thing::Open),
            ("Window", "To see and shoot through. Between walls.", Thing::Window),
            ("Door", "Opens when somebody comes. Between walls.", Thing::Door(None, STEEL)),
            ("Locked door", "Opens for a key, a switch, or whatever else you choose.", Thing::Door(Some(ANY), [0.8, 0.12, 0.1])),
            ("Platform", "One metre up, reached by stairs.", Thing::Raised),
            ("Stairs", "Lead up to a platform. The arrow keys turn them.", Thing::Stairs(0, -1)),
            ("Lamp", "On the ceiling.", Thing::Lamp),
            ("Lantern", "On a pole, outside.", Thing::Lantern),
        ],
    ),
    (
        "To get behind",
        &[
            ("Concrete block", "Chest high. Guards need these to fight well.", Thing::Cover),
            ("Stack of crates", "Higher than a person.", Thing::Crates),
            ("Crate", "Can be pushed and carried.", Thing::Prop(Kind::Crate)),
            ("Table", "", Thing::Prop(Kind::Table)),
            ("Pallet", "", Thing::Prop(Kind::Pallet)),
            ("Tyre", "", Thing::Prop(Kind::Tyre)),
            ("Drum", "", Thing::Prop(Kind::Drum)),
            ("Petrol drum", "Blows up when it is shot.", Thing::Prop(Kind::Fuel)),
            ("Gas bottle", "Flies off when it is shot.", Thing::Prop(Kind::Gas)),
        ],
    ),
    (
        "The way through",
        &[
            ("Start", "Where the player begins. There is one.", Thing::Start),
            ("Checkpoint", "Whoever dies comes back to the last one.", Thing::Check),
            ("Key", "Opens the doors that need it.", Thing::Prize(Item::Key([0.8, 0.12, 0.1]), ANY)),
            ("Switch", "Opens doors or calls guards, as you choose. On or by a wall.", Thing::Switch(ANY, "press it")),
            ("Drums to blow up", "All of them have to go.", Thing::Target(ANY)),
            ("Trap line", "Nobody sees it. Guards can wait for somebody to cross it.", Thing::Trip(ANY)),
            ("Exit", "Here the level ends.", Thing::Zone(EXIT)),
        ],
    ),
    (
        "Opponents",
        &[
            ("Guard, walks about", "Stays within a few metres.", guard(None, None, 6.0, None)),
            ("Guard, stands", "Looks one way: the arrow keys turn them.", guard(Some((0, 1)), None, 6.0, None)),
            ("Guard on a round", "Then put down the ways they go by, one after the other.", guard(None, None, 6.0, Some(0))),
            ("  Way of a round", "Belongs to the guard chosen last.", Thing::Way(0, 0)),
            ("Guard who comes later", "When a door opens, a key is taken, a trap line is crossed.", guard(None, Some(ANY), 16.0, None)),
            ("Lookout", "Stays up on a platform.", Thing::Lookout),
        ],
    ),
    (
        "To pick up",
        &[
            ("Health", "", Thing::Item(Item::Health(35.0))),
            ("Armour", "", Thing::Item(Item::Armour(50.0))),
            ("Grenades", "", Thing::Item(Item::Grenades(2))),
            ("Carbine rounds", "", Thing::Item(Item::Rounds(CARBINE, 30))),
            ("Shotgun rounds", "", Thing::Item(Item::Rounds(SHOTGUN, 7))),
            ("Rifle rounds", "", Thing::Item(Item::Rounds(RIFLE, 10))),
            ("Carbine", "", Thing::Item(Item::Gun(CARBINE))),
            ("Shotgun", "", Thing::Item(Item::Gun(SHOTGUN))),
            ("Rifle", "", Thing::Item(Item::Gun(RIFLE))),
            ("Lifter", "Pulls, holds and throws things.", Thing::Item(Item::Gun(LIFTER))),
        ],
    ),
];

/// What it is called in the palette, or something like it.
pub fn name(thing: Thing) -> &'static str {
    let all = || PALETTE.iter().flat_map(|g| g.1);
    if let Some(entry) = all().find(|e| e.2 == thing) {
        return entry.0.trim();
    }
    match thing {
        Thing::Door(..) => "Locked door",
        Thing::Stairs(..) => "Stairs",
        Thing::Zone(_) => "Zone to reach",
        Thing::Trip(_) => "Trap line",
        Thing::Guard(g) if g.waits.is_some() => "Guard who comes later",
        Thing::Guard(g) if g.round.is_some() => "Guard on a round",
        Thing::Guard(g) if g.faces.is_some() => "Guard, stands",
        Thing::Guard(_) => "Guard, walks about",
        Thing::Way(..) => "Way of a round",
        Thing::Prize(Item::Key(_), _) => "Key",
        Thing::Prize(..) => "Something to find",
        Thing::Item(item) => all().find(|e| matches!(e.2, Thing::Item(i) if std::mem::discriminant(&i) == std::mem::discriminant(&item))).map_or("Something to pick up", |e| e.0),
        Thing::Prop(_) => "Something loose",
        Thing::Target(_) => "Drums to blow up",
        Thing::Switch(..) => "Switch",
        _ => "?",
    }
}

/// What makes sense by the dozen: painted along the way of the mouse.
pub fn paints(thing: Thing) -> bool {
    matches!(thing, Thing::Wall | Thing::Window | Thing::Open | Thing::Roofed | Thing::Raised | Thing::Cover | Thing::Crates | Thing::Stairs(..) | Thing::Trip(_) | Thing::Target(_) | Thing::Zone(_))
}

fn bare(thing: Thing) -> bool {
    matches!(thing, Thing::Open | Thing::Roofed | Thing::Raised)
}

fn edge(plan: &Plan, (x, z): Square) -> bool {
    x == 0 || z == 0 || x == plan.wide - 1 || z == plan.deep - 1
}

/// What is left when whatever is there is taken away.
pub fn ground(plan: &Plan, (x, z): Square) -> Thing {
    match plan.at(x, z) {
        Thing::Lookout | Thing::Raised => return Thing::Raised,
        Thing::Lamp | Thing::Roofed => return Thing::Roofed,
        Thing::Open | Thing::Lantern => return Thing::Open,
        Thing::Wall | Thing::Window | Thing::Door(..) => {}
        _ => {
            let roofed = plan.roofs()[(z * plan.wide + x) as usize];
            return if roofed { Thing::Roofed } else { Thing::Open };
        }
    }
    // Out of a wall: as most of what is beside it.
    let roofs = plan.roofs();
    let solid = |t: Thing| matches!(t, Thing::Wall | Thing::Window | Thing::Door(..));
    let (mut roofed, mut open) = (0, 0);
    for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        let s = (x + a, z + b);
        if plan.has(s) && !solid(plan.at(s.0, s.1)) {
            if roofs[(s.1 * plan.wide + s.0) as usize] { roofed += 1 } else { open += 1 }
        }
    }
    if roofed > open { Thing::Roofed } else { Thing::Open }
}

/// All flags something raises or somebody waits for, the exit last.
pub fn flags(level: &Level) -> Vec<&'static str> {
    let waits = |t: &Thing| match t {
        Thing::Door(needs, _) => *needs,
        Thing::Guard(g) => g.waits,
        _ => None,
    };
    let mut all: Vec<&'static str> = level.plan.things.iter().filter_map(|t| raises(*t)).chain(level.plan.things.iter().filter_map(waits)).chain(level.steps.iter().map(|s| s.1)).filter(|f| *f != EXIT).collect();
    all.sort();
    all.dedup();
    all.push(EXIT);
    all
}

/// A name nothing has yet.
pub fn fresh(level: &Level, stem: &str) -> &'static str {
    let taken = flags(level);
    (1..).map(|n| if n == 1 { stem.to_owned() } else { format!("{stem} {n}") }).find(|name| !taken.contains(&name.as_str())).map(|name| word(&name)).unwrap()
}

/// Everything that goes by one name goes by another. False if that is
/// already something else's, or no name.
pub fn rename(level: &mut Level, from: &'static str, to: &str) -> bool {
    let to = word(to.trim());
    if to.is_empty() || from == EXIT || flags(level).contains(&to) {
        return false;
    }
    let change = |f: &mut &'static str| {
        if *f == from {
            *f = to;
        }
    };
    for thing in &mut level.plan.things {
        match thing {
            Thing::Door(Some(f), _) | Thing::Zone(f) | Thing::Trip(f) | Thing::Prize(_, f) | Thing::Target(f) | Thing::Switch(f, _) => change(f),
            Thing::Guard(g) => {
                g.waits.iter_mut().for_each(change);
                g.group.iter_mut().for_each(change);
            }
            _ => {}
        }
    }
    level.steps.iter_mut().for_each(|s| change(&mut s.1));
    true
}

/// Puts it on the list of what is to be done, before the way out.
pub fn to_do(level: &mut Level, text: &'static str, flag: &'static str) {
    if !level.steps.iter().any(|s| s.1 == flag) {
        let end = level.steps.iter().position(|s| s.1 == EXIT).unwrap_or(level.steps.len());
        level.steps.insert(end, (text, flag));
    }
}

/// What a new door is locked with, or a new guard waits for: what is done
/// last, so far.
fn latest(level: &Level) -> Option<&'static str> {
    let there = |f: &&'static str| *f != EXIT && level.plan.things.iter().any(|t| raises(*t) == Some(*f));
    level.steps.iter().rev().map(|s| s.1).find(there).or_else(|| flags(level).into_iter().find(there))
}

/// Puts something down as it is meant: with a name of its own, at the end of
/// the round of the guard who was chosen, and only one start. What a level
/// must have round it stays. Gives what it has become.
pub fn put(level: &mut Level, at: Square, brush: Thing, chosen: Option<Square>) -> Option<Thing> {
    if !level.plan.has(at) || (edge(&level.plan, at) && brush != Thing::Wall) {
        return None;
    }
    let rounds = |level: &Level| level.plan.things.iter().filter_map(|t| if let Thing::Guard(Guard { round: Some(n), .. }) | Thing::Way(n, _) = t { Some(*n) } else { None }).max().unwrap_or(0);
    let thing = match brush {
        Thing::Start => {
            for s in level.plan.find(|t| t == Thing::Start) {
                let under = ground(&level.plan, s);
                level.plan.put(s, under);
            }
            brush
        }
        Thing::Prize(item, ANY) => {
            let flag = fresh(level, if matches!(item, Item::Key(_)) { "key" } else { "find" });
            to_do(level, word(&format!("Find the {flag}")), flag);
            Thing::Prize(item, flag)
        }
        Thing::Switch(ANY, label) => {
            let flag = fresh(level, "switch");
            to_do(level, word(&format!("Press the {flag}")), flag);
            Thing::Switch(flag, label)
        }
        Thing::Target(ANY) => {
            let flag = level.plan.things.iter().find_map(|t| if let Thing::Target(f) = t { Some(*f) } else { None }).unwrap_or_else(|| fresh(level, "drums"));
            to_do(level, "Blow up the drums", flag);
            Thing::Target(flag)
        }
        Thing::Trip(ANY) => {
            // One line is one trap: what is beside it is the same.
            let beside = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().find_map(|d| if let Thing::Trip(f) = level.plan.at(at.0 + d.0, at.1 + d.1) { Some(f) } else { None });
            Thing::Trip(beside.unwrap_or_else(|| fresh(level, "trap")))
        }
        Thing::Door(Some(ANY), paint) => {
            let flag = latest(level);
            let key = level.plan.things.iter().find_map(|t| if let Thing::Prize(Item::Key(c), f) = t { (Some(*f) == flag).then_some(*c) } else { None });
            Thing::Door(Some(flag.unwrap_or("key")), key.unwrap_or(paint))
        }
        Thing::Guard(g) if g.waits == Some(ANY) => {
            let trap = level.plan.things.iter().rev().find_map(|t| if let Thing::Trip(f) = t { Some(*f) } else { None });
            Thing::Guard(Guard { waits: Some(trap.or_else(|| latest(level)).unwrap_or("trap")), ..g })
        }
        Thing::Guard(g) if g.round == Some(0) => Thing::Guard(Guard { round: Some(rounds(level).saturating_add(1)), ..g }),
        Thing::Way(0, _) => {
            let of = |s: Square| if let Thing::Guard(Guard { round: Some(n), .. }) | Thing::Way(n, _) = level.plan.at(s.0, s.1) { Some(n) } else { None };
            let n = chosen.and_then(of).unwrap_or_else(|| rounds(level).max(1));
            let last = level.plan.things.iter().filter_map(|t| if let Thing::Way(m, k) = t { (*m == n).then_some(*k) } else { None }).max().unwrap_or(0);
            Thing::Way(n, last.saturating_add(1))
        }
        _ => brush,
    };
    level.plan.put(at, thing);
    Some(thing)
}

/// Takes away what is there; from bare ground nothing.
pub fn clear(level: &mut Level, at: Square) {
    if level.plan.has(at) && !edge(&level.plan, at) {
        let under = ground(&level.plan, at);
        level.plan.put(at, under);
    }
}

/// From one square to another, whichever is first.
pub fn span(a: Square, b: Square) -> impl Iterator<Item = Square> {
    let (x0, x1, z0, z1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
}

/// Walls round it, a roof over it; what stands in it stays.
pub fn room(level: &mut Level, a: Square, b: Square) {
    let (x0, x1, z0, z1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
    for (x, z) in span(a, b) {
        let rim = x == x0 || x == x1 || z == z0 || z == z1;
        let old = level.plan.at(x, z);
        // Rooms side by side share their wall, with the doors in it.
        if rim && !matches!(old, Thing::Window | Thing::Door(..)) {
            put(level, (x, z), Thing::Wall, None);
        } else if !rim && matches!(old, Thing::Open | Thing::Wall) {
            put(level, (x, z), Thing::Roofed, None);
        }
    }
}

/// All that hangs together and is the same becomes this.
pub fn fill(level: &mut Level, at: Square, brush: Thing) {
    let old = level.plan.at(at.0, at.1);
    if !level.plan.has(at) || old == brush || !paints(brush) {
        return;
    }
    let mut next = vec![at];
    let mut been = std::collections::HashSet::new();
    while let Some(s) = next.pop() {
        if level.plan.has(s) && !edge(&level.plan, s) && level.plan.at(s.0, s.1) == old && been.insert(s) {
            next.extend([(-1, 0), (1, 0), (0, -1), (0, 1)].map(|d| (s.0 + d.0, s.1 + d.1)));
        }
    }
    for s in been {
        put(level, s, brush, None);
    }
}

/// Moves a thing, and leaves the ground it stood on.
pub fn shift(level: &mut Level, from: Square, to: Square) -> bool {
    let thing = level.plan.at(from.0, from.1);
    if from == to || !level.plan.has(to) || edge(&level.plan, from) || edge(&level.plan, to) || bare(thing) || !bare(level.plan.at(to.0, to.1)) {
        return false;
    }
    let under = ground(&level.plan, from);
    level.plan.put(from, under);
    level.plan.put(to, thing);
    true
}

/// One row (or column) more before this one: walls go on through it, else it
/// is empty.
pub fn insert(level: &mut Level, column: bool, at: i32) -> bool {
    let plan = &level.plan;
    let (wide, deep) = if column { (plan.wide + 1, plan.deep) } else { (plan.wide, plan.deep + 1) };
    if wide > LARGEST || deep > LARGEST {
        return false;
    }
    let roofs = plan.roofs();
    let new = |s: Square| {
        let solid = |s: Square| matches!(plan.at(s.0, s.1), Thing::Wall | Thing::Window | Thing::Door(..));
        let along = if column { [(s.0, s.1 - 1), (s.0, s.1 + 1)] } else { [(s.0 - 1, s.1), (s.0 + 1, s.1)] };
        match plan.at(s.0, s.1) {
            Thing::Wall => Thing::Wall,
            // In a wall that is crossed, wall; in one that is doubled, the
            // way through stays.
            Thing::Window | Thing::Door(..) if !along.iter().all(|s| solid(*s)) => Thing::Wall,
            Thing::Window | Thing::Door(..) => ground(plan, s),
            Thing::Raised | Thing::Lookout => Thing::Raised,
            Thing::Trip(f) => Thing::Trip(f),
            _ if roofs[(s.1 * plan.wide + s.0) as usize] => Thing::Roofed,
            _ => Thing::Open,
        }
    };
    let things = (0..deep)
        .flat_map(|z| (0..wide).map(move |x| (x, z)))
        .map(|(x, z)| {
            let k = if column { x } else { z };
            let back = |by: i32| if column { (x - by, z) } else { (x, z - by) };
            match k.cmp(&at) {
                std::cmp::Ordering::Less => plan.at(x, z),
                std::cmp::Ordering::Equal => new((x, z)),
                std::cmp::Ordering::Greater => plan.at(back(1).0, back(1).1),
            }
        })
        .collect();
    level.plan = Plan { wide, deep, things };
    true
}

/// One row (or column) less, with all that is on it; never the outer walls.
pub fn remove(level: &mut Level, column: bool, at: i32) -> bool {
    let plan = &level.plan;
    let long = if column { plan.wide } else { plan.deep };
    if long <= SMALLEST || at < 1 || at > long - 2 {
        return false;
    }
    let things = plan.all().filter(|(x, z, _)| if column { *x != at } else { *z != at }).map(|t| t.2).collect();
    level.plan = if column { Plan { wide: plan.wide - 1, deep: plan.deep, things } } else { Plan { wide: plan.wide, deep: plan.deep - 1, things } };
    true
}

/// The next way round, for guards who stand and for stairs.
pub fn turned(thing: Thing, way: (i32, i32)) -> Option<Thing> {
    match thing {
        Thing::Guard(g) if g.round.is_none() => Some(Thing::Guard(Guard { faces: Some(way), ..g })),
        Thing::Stairs(..) => Some(Thing::Stairs(way.0, way.1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::check;

    fn at(level: &Level, x: i32, z: i32) -> Thing {
        level.plan.at(x, z)
    }

    #[test]
    fn a_small_level_is_soon_made() {
        let mut l = Level::empty(20, 20);
        assert!(check(&l).playable());
        room(&mut l, (4, 6), (12, 12));
        assert_eq!((at(&l, 4, 6), at(&l, 8, 9)), (Thing::Wall, Thing::Roofed));
        put(&mut l, (3, 3), Thing::Prize(Item::Key([0.0, 0.0, 1.0]), ANY), None);
        put(&mut l, (8, 12), Thing::Door(Some(ANY), STEEL), None);
        assert_eq!(at(&l, 8, 12), Thing::Door(Some("key"), [0.0, 0.0, 1.0]));
        put(&mut l, (8, 8), Thing::Switch(ANY, "press it"), None);
        assert_eq!(l.steps.iter().map(|s| s.1).collect::<Vec<_>>(), ["key", "switch", EXIT]);
        put(&mut l, (14, 14), guard(None, Some(ANY), 16.0, None), None);
        assert!(matches!(at(&l, 14, 14), Thing::Guard(Guard { waits: Some("switch"), .. })));
        let r = check(&l);
        assert!(r.playable(), "{:?}", r.notes.iter().map(|n| &n.text).collect::<Vec<_>>());
        // A second key has a name of its own.
        put(&mut l, (4, 3), Thing::Prize(Item::Key([1.0, 0.0, 0.0]), ANY), None);
        assert!(matches!(at(&l, 4, 3), Thing::Prize(_, "key 2")));
    }

    #[test]
    fn there_is_one_start_and_a_wall_round_it_all() {
        let mut l = Level::empty(20, 20);
        put(&mut l, (5, 5), Thing::Start, None);
        assert_eq!(l.plan.find(|t| t == Thing::Start), [(5, 5)]);
        assert_eq!(put(&mut l, (0, 5), Thing::Open, None), None);
        clear(&mut l, (19, 5));
        fill(&mut l, (0, 0), Thing::Open);
        assert!(check(&l).playable());
    }

    #[test]
    fn a_round_goes_on_where_it_ended() {
        let mut l = Level::empty(20, 20);
        let patrol = guard(None, None, 6.0, Some(0));
        put(&mut l, (5, 5), patrol, None);
        put(&mut l, (9, 9), patrol, None);
        for (s, chosen) in [((5, 6), (5, 5)), ((5, 8), (5, 6)), ((9, 8), (9, 9))] {
            put(&mut l, s, Thing::Way(0, 0), Some(chosen));
        }
        assert_eq!(l.plan.round(1), [(5, 6), (5, 8)]);
        assert_eq!(l.plan.round(2), [(9, 8)]);
    }

    #[test]
    fn a_name_changes_everywhere_or_not_at_all() {
        let mut l = crate::plan::get(0).unwrap().clone();
        let before = flags(&l).len();
        assert!(rename(&mut l, "red key", "blue key"));
        assert!(!flags(&l).contains(&"red key") && flags(&l).len() == before);
        assert!(check(&l).playable());
        assert!(!rename(&mut l, "blue key", "carbine") && !rename(&mut l, "blue key", " ") && !rename(&mut l, EXIT, "out"));
    }

    #[test]
    fn rows_come_and_go_and_the_level_still_works() {
        for i in 0..crate::plan::OURS {
            let whole = crate::plan::get(i).unwrap();
            let mut l = whole.clone();
            for (column, at) in [(true, 1), (false, 1), (true, l.plan.wide - 1), (false, l.plan.deep - 1), (true, l.plan.wide / 2), (false, l.plan.deep / 2)] {
                let size = (l.plan.wide, l.plan.deep);
                assert!(insert(&mut l, column, at));
                assert_eq!((l.plan.wide, l.plan.deep), if column { (size.0 + 1, size.1) } else { (size.0, size.1 + 1) });
                assert_eq!(l.plan.things.len() as i32, l.plan.wide * l.plan.deep);
                let r = check(&l);
                assert!(r.playable(), "{} {column} {at}: {:?}", l.name, r.notes.iter().filter(|n| n.grave).map(|n| (&n.text, n.at)).collect::<Vec<_>>());
            }
            // And back, the other way round.
            for (column, at) in [(false, whole.plan.deep / 2), (true, whole.plan.wide / 2)] {
                assert!(remove(&mut l, column, at));
            }
            assert!(!remove(&mut l, true, 0));
        }
    }

    #[test]
    fn what_is_taken_away_leaves_the_ground_it_stood_on() {
        let mut l = Level::empty(20, 20);
        room(&mut l, (4, 4), (10, 10));
        put(&mut l, (6, 6), Thing::Lamp, None);
        put(&mut l, (7, 7), Thing::Start, None);
        put(&mut l, (15, 15), Thing::Lantern, None);
        assert!(shift(&mut l, (7, 7), (8, 8)) && !shift(&mut l, (8, 8), (4, 4)));
        for s in [(6, 6), (15, 15), (8, 8)] {
            clear(&mut l, s);
        }
        assert_eq!([at(&l, 6, 6), at(&l, 7, 7), at(&l, 8, 8), at(&l, 15, 15)], [Thing::Roofed, Thing::Roofed, Thing::Roofed, Thing::Open]);
    }
}
