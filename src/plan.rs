//! A level as data: a map with a [`Thing`] on every square of two by two
//! metres, north is up, and what is to be done there. `levels` builds it,
//! `check` judges it, `draft` and `editor` change it.
//!
//! A level is a file: those of the game are in `levels/`, one's own in
//! `saves/levels/`. In it the map is drawn with letters. What a letter stands
//! for is in [`common`], and in the file's `legend` for what only that level
//! has. Everything that has to happen in some order goes by flags, see
//! `mission`.

use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{Mutex, RwLock},
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    guns::{CARBINE, RIFLE, SHOTGUN},
    items::Item,
    look::Finish,
    mission::EXIT,
    props::Kind,
    sky::Mood,
};

/// m: a square's side.
pub const SIDE: f32 = 2.0;
/// How many squares a level may have to a side.
pub const LARGEST: i32 = 96;
pub const SMALLEST: i32 = 8;

pub type Square = (i32, i32);

/// What a letter on a map stands for.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Thing {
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
    Door(#[serde(borrow)] Option<&'static str>, [f32; 3]),
    Start,
    Check,
    /// To enter it raises the flag, and one sees where it is.
    Zone(&'static str),
    /// The same, but nobody sees it: for guards who wait.
    Trip(&'static str),
    Guard(Guard),
    /// One who stays, up on a platform.
    Lookout,
    /// Where guards on a round go, and in what order.
    Way(u8, u8),
    Item(Item),
    /// One that raises a flag.
    Prize(Item, &'static str),
    Prop(Kind),
    Crates,
    /// Drums to blow up; the flag is for all of them.
    Target(&'static str),
    /// The flag, and what pressing it does.
    Switch(&'static str, &'static str),
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Guard {
    /// How far they go from their post, m.
    pub leash: f32,
    /// They come when this flag is up.
    #[serde(borrow)]
    pub waits: Option<&'static str>,
    /// It goes up with the last of the others who have it.
    #[serde(borrow)]
    pub group: Option<&'static str>,
    /// Stands there and looks this way: x east, y south.
    pub faces: Option<(i32, i32)>,
    /// Goes round by the ways of this number.
    pub round: Option<u8>,
}

impl Default for Guard {
    fn default() -> Self {
        Self { leash: 6.0, waits: None, group: None, faces: None, round: None }
    }
}

const fn sentry(x: i32, y: i32) -> Thing {
    Thing::Guard(Guard { leash: 6.0, waits: None, group: None, faces: Some((x, y)), round: None })
}

pub const STEEL: [f32; 3] = [0.35, 0.38, 0.40];

/// What letters mean if the level does not say otherwise.
const COMMON: &[(char, Thing)] = &[
    ('#', Thing::Wall),
    ('w', Thing::Window),
    ('.', Thing::Open),
    (',', Thing::Roofed),
    ('=', Thing::Raised),
    ('^', Thing::Stairs(0, -1)),
    ('v', Thing::Stairs(0, 1)),
    ('<', Thing::Stairs(-1, 0)),
    ('>', Thing::Stairs(1, 0)),
    ('x', Thing::Cover),
    ('o', Thing::Lamp),
    ('*', Thing::Lantern),
    ('D', Thing::Door(None, STEEL)),
    ('S', Thing::Start),
    ('!', Thing::Check),
    ('E', Thing::Zone(EXIT)),
    ('f', Thing::Guard(Guard { leash: 6.0, waits: None, group: None, faces: None, round: None })),
    ('↑', sentry(0, -1)),
    ('↓', sentry(0, 1)),
    ('←', sentry(-1, 0)),
    ('→', sentry(1, 0)),
    ('H', Thing::Lookout),
    ('m', Thing::Item(Item::Health(35.0))),
    ('a', Thing::Item(Item::Armour(50.0))),
    ('n', Thing::Item(Item::Grenades(2))),
    ('2', Thing::Item(Item::Rounds(CARBINE, 30))),
    ('3', Thing::Item(Item::Rounds(SHOTGUN, 7))),
    ('4', Thing::Item(Item::Rounds(RIFLE, 10))),
    ('c', Thing::Prop(Kind::Crate)),
    ('C', Thing::Crates),
    ('b', Thing::Prop(Kind::Fuel)),
    ('g', Thing::Prop(Kind::Gas)),
    ('d', Thing::Prop(Kind::Drum)),
    ('t', Thing::Prop(Kind::Tyre)),
    ('_', Thing::Prop(Kind::Table)),
    ('p', Thing::Prop(Kind::Pallet)),
];

/// Letters for the rest.
const SPARE: &str = "ABFGIJKLMNOPQRTUVWXYZehijklqrsuyz156789$%&@?+~:;ABCÄÖÜäöüßΓΔΘΛΞΠΣΦΨΩαβγδεζηθικλμνξπρστφχψωБГДЖЗИЛПЦЧШЭЮЯбвгджзилпцчшэюя";

pub fn common(letter: char) -> Option<Thing> {
    COMMON.iter().find(|c| c.0 == letter).map(|c| c.1)
}

/// A map: rows from north to south.
#[derive(Clone, PartialEq, Debug)]
pub struct Plan {
    pub wide: i32,
    pub deep: i32,
    pub things: Vec<Thing>,
}

impl Plan {
    /// Outside of the map all is wall.
    pub fn at(&self, x: i32, z: i32) -> Thing {
        if self.has((x, z)) { self.things[(z * self.wide + x) as usize] } else { Thing::Wall }
    }

    pub fn has(&self, (x, z): Square) -> bool {
        (0..self.wide).contains(&x) && (0..self.deep).contains(&z)
    }

    pub fn put(&mut self, (x, z): Square, thing: Thing) {
        if self.has((x, z)) {
            self.things[(z * self.wide + x) as usize] = thing;
        }
    }

    pub fn all(&self) -> impl Iterator<Item = (i32, i32, Thing)> + '_ {
        self.things.iter().enumerate().map(|(i, t)| (i as i32 % self.wide, i as i32 / self.wide, *t))
    }

    pub fn find(&self, wanted: impl Fn(Thing) -> bool) -> Vec<Square> {
        self.all().filter(|(.., t)| wanted(*t)).map(|(x, z, _)| (x, z)).collect()
    }

    /// The middle of a square, on the ground.
    pub fn spot(&self, x: i32, z: i32) -> Vec3 {
        Vec3::new((x as f32 + 0.5 - self.wide as f32 / 2.0) * SIDE, 0.0, (z as f32 + 0.5 - self.deep as f32 / 2.0) * SIDE)
    }

    pub fn square(&self, p: Vec3) -> Square {
        ((p.x / SIDE + self.wide as f32 / 2.0).floor() as i32, (p.z / SIDE + self.deep as f32 / 2.0).floor() as i32)
    }

    /// Which squares have a roof: those that say so, and what stands
    /// beside them that is neither wall nor open. What is walled in has none.
    pub fn roofs(&self) -> Vec<bool> {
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
            if before == roofs {
                break;
            }
        }
        roofs.into_iter().map(|r| r == Some(true)).collect()
    }

    /// The ways of a round, in their order.
    pub fn round(&self, number: u8) -> Vec<Square> {
        let mut ways: Vec<(u8, Square)> = self.all().filter_map(|(x, z, t)| if let Thing::Way(n, k) = t { (n == number).then_some((k, (x, z))) } else { None }).collect();
        ways.sort();
        ways.into_iter().map(|w| w.1).collect()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Level {
    pub name: &'static str,
    pub mood: Mood,
    /// What one starts with, and how many rounds beside those loaded.
    pub arms: Vec<(usize, u32)>,
    /// What to do, and the flag that says it is done; the last is `EXIT`.
    pub steps: Vec<(&'static str, &'static str)>,
    pub walls: (Finish, [f32; 3]),
    pub plan: Plan,
    /// Where it is kept; those of the game have none.
    pub file: Option<PathBuf>,
}

/// How a level is written down.
#[derive(Serialize, Deserialize)]
struct Written {
    name: &'static str,
    #[serde(default)]
    mood: Mood,
    arms: Vec<(usize, u32)>,
    #[serde(borrow)]
    steps: Vec<(&'static str, &'static str)>,
    walls: (Finish, [f32; 3]),
    #[serde(default)]
    legend: BTreeMap<char, Thing>,
    map: &'static str,
}

impl Level {
    /// Four walls, and a way through.
    pub fn empty(wide: i32, deep: i32) -> Self {
        let edge = |x: i32, z: i32| x == 0 || z == 0 || x == wide - 1 || z == deep - 1;
        let things = (0..deep).flat_map(|z| (0..wide).map(move |x| if edge(x, z) { Thing::Wall } else { Thing::Open })).collect();
        let mut plan = Plan { wide, deep, things };
        plan.put((wide / 2, deep - 3), Thing::Start);
        plan.put((wide / 2, 2), Thing::Zone(EXIT));
        Self { name: "My level", mood: Mood::Afternoon, arms: vec![(0, 0), (CARBINE, 60)], steps: vec![("Get out to the north", EXIT)], walls: (Finish::Brick, [0.60, 0.36, 0.28]), plan, file: None }
    }

    /// The text is kept for good: names and flags are parts of it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text: &'static str = String::leak(text.to_owned());
        let w: Written = ron::from_str(text).map_err(|e| e.to_string())?;
        let rows: Vec<Vec<char>> = w.map.trim().lines().map(|r| r.trim().chars().collect()).collect();
        let (wide, deep) = (rows.first().map_or(0, Vec::len) as i32, rows.len() as i32);
        if !(SMALLEST..=LARGEST).contains(&wide) || !(SMALLEST..=LARGEST).contains(&deep) {
            return Err(format!("a map of {wide} by {deep} squares: it has to be {SMALLEST} to {LARGEST}"));
        }
        let mut things = Vec::new();
        for (z, row) in rows.iter().enumerate() {
            if row.len() as i32 != wide {
                return Err(format!("row {z} of the map has {} squares, the first {wide}", row.len()));
            }
            for c in row {
                things.push(w.legend.get(c).copied().or_else(|| common(*c)).ok_or_else(|| format!("row {z} of the map has a {c:?}, which means nothing"))?);
            }
        }
        if w.arms.iter().any(|a| a.0 >= crate::guns::SLOTS) {
            return Err("it starts with a gun there is not".into());
        }
        Ok(Self { name: w.name, mood: w.mood, arms: w.arms, steps: w.steps, walls: w.walls, plan: Plan { wide, deep, things }, file: None })
    }

    pub fn write(&self) -> Result<String, String> {
        let mut legend: BTreeMap<char, Thing> = BTreeMap::new();
        let mut map = String::from("\n");
        for (x, _, thing) in self.plan.all() {
            let known = COMMON.iter().copied().find(|c| c.1 == thing).or_else(|| legend.iter().map(|(c, t)| (*c, *t)).find(|l| l.1 == thing));
            let letter = match known {
                Some((c, _)) => c,
                None => {
                    let c = SPARE.chars().find(|c| common(*c).is_none() && !legend.contains_key(c)).ok_or("there are too many different things on the map")?;
                    legend.insert(c, thing);
                    c
                }
            };
            map.push(letter);
            if x == self.plan.wide - 1 {
                map.push('\n');
            }
        }
        // It lives only until it is written.
        let written = Written { name: self.name, mood: self.mood, arms: self.arms.clone(), steps: self.steps.clone(), walls: self.walls, legend, map: word(&map) };
        let how = ron::ser::PrettyConfig::default().escape_strings(false).depth_limit(2).new_line("\n");
        ron::ser::to_string_pretty(&written, how).map(|t| t + "\n").map_err(|e| e.to_string())
    }

    /// For what is by chance in it, always the same.
    pub fn seed(&self) -> i32 {
        BUILT_IN.iter().position(|b| b.0 == self.name).map_or_else(|| self.name.bytes().fold(7, |h: i32, b| (h * 31 + b as i32) % 997), |i| i as i32)
    }
}

/// The same words for as long as the game runs: what the editor types.
pub fn word(text: &str) -> &'static str {
    static WORDS: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut words = WORDS.lock().unwrap_or_else(|e| e.into_inner());
    let words = words.get_or_insert_default();
    if let Some(known) = words.get(text) {
        return known;
    }
    let new = String::leak(text.to_owned());
    words.insert(new);
    new
}

macro_rules! built_in {
    ($($name:literal: $file:literal),* $(,)?) => {
        const BUILT_IN: &[(&str, &str)] = &[$(($name, include_str!(concat!("../levels/", $file)))),*];
    };
}

built_in! {
    "1  Depot": "1-depot.ron",
    "2  Fuel store": "2-fuel-store.ron",
    "3  Relay station": "3-relay-station.ron",
    "4  Harbour": "4-harbour.ron",
    "5  Barracks": "5-barracks.ron",
    "6  Fortress": "6-fortress.ron",
}

/// How many levels come with the game: they are the first.
pub const OURS: usize = BUILT_IN.len();
pub const FOLDER: &str = "saves/levels";

#[derive(Default)]
struct Shelf {
    levels: Vec<&'static Level>,
    /// What the editor wants to try.
    trial: Option<&'static Level>,
}

/// All levels there are. What once was in it stays in memory: levels are
/// small, and whoever plays one may keep hold of it.
static SHELF: RwLock<Option<Shelf>> = RwLock::new(None);

fn shelf<T>(what: impl FnOnce(&Shelf) -> T) -> T {
    if let Some(shelf) = &*SHELF.read().unwrap_or_else(|e| e.into_inner()) {
        return what(shelf);
    }
    let mut shelf = SHELF.write().unwrap_or_else(|e| e.into_inner());
    what(shelf.get_or_insert_with(|| {
        let ours = |(name, text): &(&str, &str)| {
            let level = Level::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(*name, level.name);
            &*Box::leak(Box::new(level))
        };
        Shelf { levels: BUILT_IN.iter().map(ours).collect(), trial: None }
    }))
}

pub fn count() -> usize {
    shelf(|s| s.levels.len())
}

pub fn get(number: usize) -> Option<&'static Level> {
    shelf(|s| s.levels.get(number).copied())
}

pub fn trial() -> Option<&'static Level> {
    shelf(|s| s.trial)
}

fn change(what: impl FnOnce(&mut Shelf)) {
    shelf(|_| ());
    if let Some(shelf) = &mut *SHELF.write().unwrap_or_else(|e| e.into_inner()) {
        what(shelf);
    }
}

pub fn set_trial(level: Level) {
    change(|s| s.trial = Some(Box::leak(Box::new(level))));
}

pub fn read(path: &Path) -> Result<Level, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    Level::parse(&text).map(|l| Level { file: Some(path.into()), ..l })
}

/// Finds the player's own levels; the game's stay where they are.
pub fn refresh() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(FOLDER).map(|d| d.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "ron")).collect()).unwrap_or_default();
    files.sort();
    let own: Vec<&'static Level> = files
        .iter()
        .filter_map(|path| match read(path) {
            Ok(level) => Some(&*Box::leak(Box::new(level))),
            Err(e) => {
                warn!("{} is left out: {e}", path.display());
                None
            }
        })
        .collect();
    change(|s| {
        s.levels.truncate(OURS);
        s.levels.extend(own);
    });
}

/// The file for a level of that name.
pub fn file(name: &str) -> Option<PathBuf> {
    let clean: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let clean = clean.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    (!clean.is_empty()).then(|| Path::new(FOLDER).join(clean + ".ron"))
}

/// Writes it so that nothing is lost if that goes wrong half way.
pub fn save(level: &Level, path: &Path) -> Result<(), String> {
    let text = level.write()?;
    // What cannot be read again must not take the place of what can.
    Level::parse(&text).map_err(|e| format!("it could not be read again: {e}"))?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let half = path.with_extension("half");
    std::fs::write(&half, text).and_then(|_| std::fs::rename(&half, path)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_come_back_from_their_files_as_they_were() {
        for i in 0..OURS {
            let level = get(i).unwrap();
            let again = Level::parse(&level.write().unwrap()).unwrap();
            assert_eq!(again, *level);
        }
        let mut level = Level::empty(20, 12);
        // What somebody may type.
        level.name = "\"Zoë's\" \\ place #1";
        level.steps.insert(0, ("Say \"hello\"", "red \"key\""));
        level.plan.put((3, 3), Thing::Prize(Item::Key([1.0, 0.0, 0.0]), "red \"key\""));
        level.plan.put((4, 3), Thing::Guard(Guard { round: Some(2), waits: Some("red \"key\""), ..default() }));
        level.plan.put((5, 3), Thing::Way(2, 1));
        assert_eq!(Level::parse(&level.write().unwrap()).unwrap(), level);
    }

    #[test]
    fn a_broken_level_says_what_is_wrong() {
        let good = Level::empty(10, 10).write().unwrap();
        let wrong = |from: &str, to: &str| Level::parse(&good.replacen(from, to, 1)).unwrap_err();
        assert!(wrong("#........#", "#.......#").contains("row 1"));
        assert!(wrong("#........#", "#...¿....#").contains('¿'));
        assert!(Level::parse("(").is_err());
    }

    #[test]
    fn a_file_is_named_after_its_level() {
        assert_eq!(file("  My level: the 2nd! "), Some(Path::new(FOLDER).join("my-level-the-2nd.ron")));
        assert_eq!(file("../../x"), Some(Path::new(FOLDER).join("x.ron")));
        assert_eq!(file("?!"), None);
    }
}
