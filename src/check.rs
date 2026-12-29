//! Judges a level on paper: whether it can be finished, and whether whoever
//! guards it stands well. The editor shows what it finds, and the tests want
//! the game's own levels to be without fault.
//!
//! What makes a good place for a guard here follows from how they are (see
//! `foes` and `wits`): they see 40 m, whoever sees somebody calls all others
//! within 30 m, and they fight from behind what is chest high. So:
//!
//! - Nobody sees where one starts, or comes back to after dying.
//! - Guards have something to be behind, and so has the player, within a few
//!   steps of wherever they are first seen.
//! - A few at a time: three make a fight, more than four a wall of bullets.
//! - Nobody stands right behind a corner or on top of another one.
//! - Who comes later does not appear out of thin air.
//! - No long way without anybody, and no long row of them without a
//!   checkpoint, or something to mend with.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::{
    items::Item,
    mission::EXIT,
    plan::{Guard, Level, Plan, Square, Thing},
};

/// Squares: how far guards see, and how near to a checkpoint is too near.
const SIGHT: f32 = 20.0;
const PEACE: f32 = 7.0;
/// From how far away one gets into a fight with somebody.
const MEET: f32 = 13.0;
/// How long somebody is a danger after one has met them, in squares gone.
const FIGHT: usize = 8;
const AT_ONCE: usize = 5;
const NAKED: usize = 5;
const QUIET: usize = 42;
const BETWEEN: usize = 11;

pub struct Note {
    /// The level cannot be finished like this; else it is only advice.
    pub grave: bool,
    pub text: String,
    pub at: Option<Square>,
}

#[derive(Default)]
pub struct Report {
    pub notes: Vec<Note>,
    /// By how many guards each square is seen.
    pub seen: Vec<u8>,
    /// The way through it, step by step, if there is one.
    pub route: Vec<Square>,
    /// How many guards, and those who come later among them.
    pub guards: usize,
    pub later: usize,
    /// Which guards are met on the route after how many squares.
    pub met: Vec<(usize, Square)>,
}

impl Report {
    pub fn playable(&self) -> bool {
        self.notes.iter().all(|n| !n.grave)
    }
}

const BESIDE: [Square; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn gap(a: Square, b: Square) -> f32 {
    ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32)
}

fn wall(thing: Thing) -> bool {
    matches!(thing, Thing::Wall | Thing::Window | Thing::Door(..))
}

/// One can stand there, with those flags up.
pub fn free(plan: &Plan, flags: &HashSet<&str>, (x, z): Square) -> bool {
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
pub fn ways(plan: &Plan, flags: &HashSet<&str>, from: Square) -> HashMap<Square, Square> {
    let mut came = HashMap::from([(from, from)]);
    let mut next = VecDeque::from([from]);
    while let Some(s) = next.pop_front() {
        for (a, b) in BESIDE {
            let to = (s.0 + a, s.1 + b);
            if !came.contains_key(&to) && free(plan, flags, to) && passes(plan, s, to) {
                came.insert(to, s);
                next.push_back(to);
            }
        }
    }
    came
}

/// The way to a square, or to one beside it, without where it begins.
fn walk(ways: &HashMap<Square, Square>, to: Square) -> Option<Vec<Square>> {
    let mut at = [(0, 0)].into_iter().chain(BESIDE).map(|d| (to.0 + d.0, to.1 + d.1)).find(|s| ways.contains_key(s))?;
    let mut path = Vec::new();
    while ways[&at] != at {
        path.push(at);
        at = ways[&at];
    }
    path.reverse();
    Some(path)
}

/// The flag that something on the map raises.
pub fn raises(thing: Thing) -> Option<&'static str> {
    match thing {
        Thing::Zone(f) | Thing::Trip(f) | Thing::Prize(_, f) | Thing::Target(f) | Thing::Switch(f, _) => Some(f),
        Thing::Guard(g) => g.group,
        _ => None,
    }
}

/// Whether nothing is between the eyes of two people there.
pub fn sees(plan: &Plan, a: Square, b: Square) -> bool {
    let n = (gap(a, b) * 4.0).ceil() as i32;
    (1..n).all(|i| {
        let t = i as f32 / n as f32;
        let at = |a: i32, b: i32| (a as f32 + 0.5 + (b - a) as f32 * t).floor() as i32;
        let s = (at(a.0, b.0), at(a.1, b.1));
        s == a || s == b || !matches!(plan.at(s.0, s.1), Thing::Wall | Thing::Door(..))
    })
}

/// Whether somebody on guard there notices what is at that square. Those who
/// walk about look everywhere sooner or later.
pub fn watches(plan: &Plan, guard: Square, thing: Thing, to: Square) -> bool {
    let far = gap(guard, to);
    let ahead = match thing {
        Thing::Guard(Guard { faces: Some(f), .. }) => ((to.0 - guard.0) * f.0 + (to.1 - guard.1) * f.1) as f32 > 0.35 * far,
        _ => true,
    };
    far <= SIGHT && (ahead || far < 1.3) && sees(plan, guard, to)
}

pub fn check(level: &Level) -> Report {
    let plan = &level.plan;
    let mut r = Report { seen: vec![0; plan.things.len()], ..Report::default() };
    let mut notes: Vec<Note> = Vec::new();
    let mut say = |grave: bool, at: Option<Square>, text: String| notes.push(Note { grave, text, at });

    let guards: Vec<(Square, Thing)> = plan.all().filter(|(.., t)| matches!(t, Thing::Guard(_) | Thing::Lookout)).map(|(x, z, t)| ((x, z), t)).collect();
    let waits = |t: Thing| if let Thing::Guard(g) = t { g.waits } else { None };
    r.guards = guards.len();
    r.later = guards.iter().filter(|g| waits(g.1).is_some()).count();
    for (at, thing) in &guards {
        for (i, (x, z, t)) in plan.all().enumerate() {
            if !wall(t) && gap(*at, (x, z)) <= SIGHT && watches(plan, *at, *thing, (x, z)) {
                r.seen[i] = r.seen[i].saturating_add(1);
            }
        }
    }

    // What the map itself has to be like.
    let edge = plan.all().find(|&(x, z, t)| (x == 0 || z == 0 || x == plan.wide - 1 || z == plan.deep - 1) && t != Thing::Wall);
    if let Some((x, z, _)) = edge {
        say(true, Some((x, z)), "There is a hole in the outer wall.".into());
    }
    for (x, z, t) in plan.all() {
        let side = |a: i32, b: i32| wall(plan.at(x + a, z + b));
        let at = Some((x, z));
        match t {
            Thing::Door(..) | Thing::Window if !(side(-1, 0) && side(1, 0)) && !(side(0, -1) && side(0, 1)) => say(false, at, "This stands free: a door or window belongs between walls.".into()),
            Thing::Stairs(a, b) if !matches!(plan.at(x + a, z + b), Thing::Raised | Thing::Lookout | Thing::Stairs(..)) => say(false, at, "These stairs lead nowhere: they go up to a platform.".into()),
            _ => {}
        }
        let needs = if let Thing::Door(needs, _) = t { needs } else { waits(t) };
        if let Some(flag) = needs
            && !plan.things.iter().any(|t| raises(*t) == Some(flag))
        {
            say(true, at, format!("This waits for \"{flag}\", but nothing on the map does that."));
        }
    }
    let starts = plan.find(|t| t == Thing::Start);
    if starts.len() != 1 {
        say(true, starts.get(1).copied(), if starts.is_empty() { "There is no start.".into() } else { "There is more than one start.".into() });
        r.notes = notes;
        return r;
    }
    let start = starts[0];

    // Through it, step by step, as the marker leads.
    if level.steps.last().map(|s| s.1) != Some(EXIT) {
        say(true, None, "The last thing to do has to be the exit.".into());
    }
    let mut flags: HashSet<&str> = HashSet::new();
    // When which flag went up, in squares gone.
    let mut up: HashMap<&str, usize> = HashMap::new();
    let mut here = start;
    r.route.push(start);
    let mut whole = true;
    for (i, (text, flag)) in level.steps.iter().enumerate() {
        let what = if text.trim().is_empty() { *flag } else { *text };
        let mut sources = plan.find(|t| raises(t) == Some(flag));
        if sources.is_empty() {
            say(true, None, format!("Nothing on the map does what \"{what}\" asks for."));
            whole = false;
            break;
        }
        // Drums all have to go, guards all to fall; else one will do.
        let every = matches!(plan.at(sources[0].0, sources[0].1), Thing::Target(_) | Thing::Guard(_));
        // Who waits behind a door comes out by themselves.
        let comes = |s: &Square| waits(plan.at(s.0, s.1)).is_some();
        let mut lost = false;
        sources.retain(|s| !comes(s) || !waits(plan.at(s.0, s.1)).is_some_and(|f| flags.contains(f)));
        while !sources.is_empty() {
            let ways = ways(plan, &flags, here);
            let Some((k, path)) = sources.iter().enumerate().filter_map(|(k, s)| Some((k, walk(&ways, *s)?))).min_by_key(|w| w.1.len()) else {
                lost = true;
                break;
            };
            for s in path {
                here = s;
                r.route.push(s);
                if let Thing::Trip(f) | Thing::Zone(f) = plan.at(s.0, s.1)
                    && f != EXIT
                    && flags.insert(f)
                {
                    up.insert(f, r.route.len());
                }
            }
            sources.remove(k);
            if !every {
                break;
            }
        }
        if lost {
            // Perhaps with what the steps do not speak of.
            let mut all = flags.clone();
            loop {
                let ways = ways(plan, &all, here);
                let more: Vec<&str> = plan.all().filter(|(x, z, _)| walk(&ways, (*x, *z)).is_some()).filter_map(|(.., t)| raises(t)).filter(|f| *f != EXIT && !level.steps[i..].iter().any(|s| s.1 == *f) && !all.contains(f)).collect();
                if more.is_empty() {
                    break;
                }
                all.extend(more);
            }
            let ways = ways(plan, &all, here);
            let could = sources.iter().any(|s| walk(&ways, *s).is_some());
            let hidden: Vec<&str> = all.iter().filter(|f| !flags.contains(*f)).copied().collect();
            if could {
                say(false, Some(sources[0]), format!("To \"{what}\" one first needs one of these, which are not among the things to do: {}.", hidden.join(", ")));
            } else {
                say(true, Some(sources[0]), format!("There is no way to where \"{what}\" is done."));
            }
            whole = false;
            break;
        }
        flags.insert(flag);
        up.entry(flag).or_insert(r.route.len());
    }

    // Nothing is put where nobody gets.
    if whole {
        let mut all = flags.clone();
        all.extend(plan.things.iter().filter_map(|t| raises(*t)));
        let reached = ways(plan, &all, start);
        for s in plan.find(|t| matches!(t, Thing::Item(_) | Thing::Prize(..) | Thing::Guard(_) | Thing::Lookout | Thing::Check | Thing::Way(..) | Thing::Trip(_))) {
            if !reached.contains_key(&s) {
                say(false, Some(s), "Nobody gets here.".into());
            }
        }
    }

    // How the guards stand.
    let now: Vec<&(Square, Thing)> = guards.iter().filter(|g| waits(g.1).is_none()).collect();
    for g in now.iter().filter(|g| watches(plan, g.0, g.1, start)) {
        say(false, Some(g.0), "This one sees where the player starts. Put a wall between, or turn them round.".into());
    }
    let checks = plan.find(|t| t == Thing::Check);
    for g in &now {
        if checks.iter().any(|c| gap(g.0, *c) < PEACE && watches(plan, g.0, g.1, *c)) {
            say(false, Some(g.0), "This one looks right at a checkpoint: whoever comes back there is shot at once.".into());
        }
    }
    let open: HashSet<&str> = plan.things.iter().filter_map(|t| raises(*t)).collect();
    let low = |s: Square| BESIDE.iter().any(|d| matches!(plan.at(s.0 + d.0, s.1 + d.1), Thing::Cover | Thing::Window | Thing::Switch(..)));
    for (k, (at, thing)) in guards.iter().enumerate() {
        if guards[..k].iter().any(|o| gap(o.0, *at) < 1.5 && waits(o.1) == waits(*thing)) {
            say(false, Some(*at), "Two stand on top of each other: a grenade or a burst gets both.".into());
        }
        let Thing::Guard(g) = thing else { continue };
        if let Some(n) = g.round {
            if plan.round(n).len() < 2 {
                say(false, Some(*at), format!("Round {n} needs at least two ways to go to."));
            }
            continue;
        }
        let reach = (g.leash.min(12.0) + 8.0) / 2.0;
        let near = ways(plan, &open, *at);
        let covered = near.keys().any(|s| low(*s) && gap(*s, *at) <= reach && walk(&near, *s).is_some_and(|w| w.len() <= 7));
        if !covered {
            say(false, Some(*at), "Nothing chest high within their reach: in a fight they stand in the open.".into());
        }
    }
    for n in plan.things.iter().filter_map(|t| if let Thing::Way(n, _) = t { Some(*n) } else { None }).collect::<HashSet<_>>() {
        if !guards.iter().any(|g| matches!(g.1, Thing::Guard(Guard { round: Some(m), .. }) if m == n)) {
            say(false, plan.round(n).first().copied(), format!("Nobody goes round {n}."));
        }
        for pair in plan.round(n).windows(2) {
            if !ways(plan, &open, pair[0]).contains_key(&pair[1]) {
                say(false, Some(pair[1]), format!("There is no way from the one before to this one of round {n}."));
            }
        }
    }

    // And how one meets them on the way.
    if whole {
        for g in &guards {
            let Some(i) = waits(g.1).and_then(|f| up.get(f)) else { continue };
            let there = r.route[(*i - 1).min(r.route.len() - 1)];
            if gap(g.0, there) <= SIGHT && sees(plan, there, g.0) {
                say(false, Some(g.0), "This one appears before the player's eyes. Put them behind a wall or a door.".into());
            }
        }
        let mut left: Vec<&(Square, Thing)> = guards.iter().collect();
        for (i, s) in r.route.iter().enumerate() {
            left.retain(|g| {
                let there = waits(g.1).is_none_or(|f| up.get(f).is_some_and(|k| *k <= i));
                let meets = there && gap(g.0, *s) <= MEET && sees(plan, g.0, *s);
                if meets {
                    r.met.push((i, g.0));
                    if waits(g.1).is_none() && gap(g.0, *s) < 2.5 && !matches!(g.1, Thing::Guard(Guard { round: Some(_), .. })) {
                        say(false, Some(g.0), "One runs right into this one: there is no time to do anything.".into());
                    }
                }
                !meets
            });
        }
        let crowd = |i: usize| r.met.iter().filter(move |m| m.0 <= i && m.0 + FIGHT > i);
        let worst = (0..r.route.len()).max_by_key(|i| (crowd(*i).count(), usize::MAX - *i));
        if let Some(i) = worst.filter(|i| crowd(*i).count() >= AT_ONCE) {
            say(false, Some(r.route[i]), format!("{} guards are met at once here. Three make a good fight: move some, or let them come later.", crowd(i).count()));
        }
        // In sight of somebody and nowhere to go.
        let shelter = |i: usize| {
            let s = r.route[i];
            let foes: Vec<Square> = crowd(i).map(|m| m.1).filter(|g| sees(plan, *g, s)).collect();
            foes.is_empty() || (-3..=3).flat_map(|a| (-3..=3).map(move |b| (s.0 + a, s.1 + b))).any(|t| free(plan, &open, t) && (BESIDE.iter().any(|d| matches!(plan.at(t.0 + d.0, t.1 + d.1), Thing::Cover | Thing::Crates | Thing::Prop(crate::props::Kind::Crate))) || foes.iter().all(|f| !sees(plan, *f, t))))
        };
        let mut run = 0;
        for i in 0..r.route.len() {
            run = if shelter(i) { 0 } else { run + 1 };
            if run == NAKED {
                say(false, Some(r.route[i]), "In sight of guards and nothing near to get behind.".into());
            }
        }
        let mut last = 0;
        for i in r.met.iter().map(|m| m.0).chain([r.route.len()]) {
            if i - last > QUIET {
                say(false, Some(r.route[(i + last) / 2]), format!("{} m on the way without meeting anybody.", (i - last) * 2));
            }
            last = i;
        }
        let mut many = 0;
        for (i, s) in r.route.iter().enumerate() {
            // They count when they are in the way, checkpoints within a few steps.
            let before = many;
            many += r.met.iter().filter(|m| m.0 == i).count();
            if plan.all().any(|(x, z, t)| t == Thing::Check && gap((x, z), *s) < 1.5) {
                many = 0;
            }
            if before < BETWEEN && many >= BETWEEN {
                say(false, Some(*s), format!("{BETWEEN} guards since the last checkpoint: put one here."));
            }
        }
        let mends = plan.things.iter().filter(|t| matches!(t, Thing::Item(Item::Health(_) | Item::Armour(_)))).count();
        if guards.len() > 5 + 5 * mends {
            say(false, None, format!("{} guards, and only {mends} things to mend with: one for every five is about right.", guards.len()));
        }
    }
    notes.sort_by_key(|n| !n.grave);
    r.notes = notes;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan;

    #[test]
    fn our_levels_are_without_fault() {
        let mut wrong = 0;
        for i in 0..plan::OURS {
            let level = plan::get(i).unwrap();
            let r = check(level);
            println!("{}: {} m, {} guards, {} of them later, {} met", level.name, r.route.len() * 2, r.guards, r.later, r.met.len());
            for n in &r.notes {
                wrong += 1;
                println!("  {:?}: {}", n.at, n.text);
            }
        }
        assert_eq!(wrong, 0);
    }

    fn noted(change: impl Fn(&mut Level)) -> Vec<String> {
        let mut level = Level::empty(24, 24);
        change(&mut level);
        check(&level).notes.into_iter().map(|n| n.text).collect()
    }

    #[test]
    fn it_finds_what_is_wrong() {
        let has = |notes: &[String], what: &str| assert!(notes.iter().any(|n| n.contains(what)), "{what}: {notes:?}");
        assert!(noted(|_| ()).is_empty(), "{:?}", noted(|_| ()));
        // A wall across, and then a door in it that nothing opens.
        let across = |l: &mut Level| (0..24).for_each(|x| l.plan.put((x, 10), Thing::Wall));
        has(&noted(across), "no way");
        let shut = |l: &mut Level| {
            across(l);
            l.plan.put((5, 10), Thing::Door(Some("key"), plan::STEEL));
        };
        has(&noted(shut), "waits for \"key\"");
        // The key is there, but nobody says so; then somebody does.
        let key = |l: &mut Level| {
            shut(l);
            l.plan.put((8, 15), Thing::Prize(Item::Key([1.0; 3]), "key"));
        };
        has(&noted(key), "not among the things to do");
        assert!(noted(|l| {
            key(l);
            l.steps.insert(0, ("Take the key", "key"));
        })
        .is_empty());
        let guard = |g: Guard| move |l: &mut Level| l.plan.put((12, 12), Thing::Guard(g));
        has(&noted(guard(Guard::default())), "sees where the player starts");
        has(&noted(guard(Guard::default())), "Nothing chest high");
        let away = noted(guard(Guard { faces: Some((0, -1)), ..Guard::default() }));
        assert!(!away.iter().any(|n| n.contains("player starts")), "{away:?}");
        has(&noted(guard(Guard { round: Some(1), ..Guard::default() })), "at least two ways");
        has(&noted(|l| (6..12).for_each(|x| l.plan.put((x * 2 - 4, 5), Thing::Guard(Guard::default())))), "met at once");
        has(&noted(|l| l.plan.put((3, 0), Thing::Open)), "hole");
        has(&noted(|l| l.plan.put((12, 21), Thing::Open)), "no start");
    }
}
