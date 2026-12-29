//! The level editor, F4: the map from above, what there is to put down on the
//! left, what is chosen on the right. Whatever one does, `check` says at once
//! what is wrong with it, how the guards see the place and which way leads
//! through; a bot can play it, and so can one oneself, from any square.
//!
//! [`show`] is all of it but the game around it, so that a test can click.

mod map;
mod panels;

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::JoinHandle,
    time::Instant,
};

use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use bevy_egui::egui::{self, Color32, Key};

use self::{
    map::canvas,
    panels::{judged, palette, square, steps, top, whole},
};
use crate::{
    bot::{self, Outcome},
    check::{Report, check},
    controls::Playing,
    draft,
    loading::Curtain,
    menu::Menu,
    mission::{Place, Travel},
    photo::Photo,
    plan::{self, Level, Square, Thing},
    tuning::Panel,
};

const DRAFT: &str = "saves/draft.ron";
/// How many steps can be taken back.
const BACK: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Choose,
    Draw,
    Block,
    Room,
    Fill,
}

const TOOLS: [(Tool, &str, Key, &str); 5] = [
    (Tool::Choose, "1 Choose", Key::Num1, "Click something to change it, drag it to move it"),
    (Tool::Draw, "2 Draw", Key::Num2, "Puts down what is chosen on the left"),
    (Tool::Block, "3 Rectangle", Key::Num3, "Drag from corner to corner to fill it"),
    (Tool::Room, "4 Room", Key::Num4, "Drag from corner to corner: walls round it, a roof over it"),
    (Tool::Fill, "5 Fill", Key::Num5, "Changes all that hangs together and is the same"),
];

/// What the mouse has been doing on the map since its button went down.
#[derive(Clone, Copy)]
struct Drag {
    from: Square,
    last: Square,
    wipes: bool,
}

/// Bots at play, or how it went.
#[derive(Default)]
struct Trial {
    stop: Arc<AtomicBool>,
    /// Game seconds played, by all of them.
    spent: Arc<AtomicUsize>,
    runs: Vec<JoinHandle<Outcome>>,
    out: Vec<Outcome>,
}

impl Trial {
    fn of(level: &Level) -> Self {
        plan::set_trial(level.clone());
        let (stop, spent): (Arc<AtomicBool>, Arc<AtomicUsize>) = default();
        let run = |seed| {
            let (stop, spent) = (stop.clone(), spent.clone());
            std::thread::spawn(move || {
                bot::play(Place::TRIAL, seed, 1200.0, || {
                    spent.fetch_add(1, Ordering::Relaxed);
                    !stop.load(Ordering::Relaxed)
                })
            })
        };
        Self { runs: (1..=2).map(run).collect(), stop, spent, out: Vec::new() }
    }

    fn look(&mut self) {
        while let Some(i) = self.runs.iter().position(|r| r.is_finished()) {
            self.out.extend(self.runs.swap_remove(i).join().ok());
        }
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What the game around it is to do.
#[derive(Clone, PartialEq, Debug)]
enum Wish {
    Play(Level),
    Close,
}

#[derive(Resource)]
pub struct Editor {
    pub open: bool,
    level: Level,
    /// As it was when it last counted as a step: what differs from it is the
    /// next one.
    kept: Level,
    undo: Vec<Level>,
    redo: Vec<Level>,
    tool: Tool,
    brush: Thing,
    chosen: Option<Square>,
    drag: Option<Drag>,
    /// What is in the middle, in squares, and how large one is, px; 0: so
    /// that all of it is seen.
    middle: egui::Vec2,
    zoom: f32,
    report: Report,
    /// When it was changed last, if nobody has looked at it since.
    changed: Option<Instant>,
    /// When something was typed or dragged in a panel: it all is one step.
    typed: Option<Instant>,
    /// The draft on disk is not like it any more.
    stale: bool,
    begun: bool,
    seen: bool,
    route: bool,
    said: String,
    /// Saving again puts it in the place of that other level.
    sure: Option<PathBuf>,
    /// The name of a flag being typed.
    naming: (&'static str, String),
    trial: Trial,
    wish: Option<Wish>,
}

impl Default for Editor {
    fn default() -> Self {
        let level = Level::empty(32, 24);
        Self {
            open: false,
            kept: level.clone(),
            report: check(&level),
            level,
            undo: Vec::new(),
            redo: Vec::new(),
            tool: Tool::Draw,
            brush: Thing::Wall,
            chosen: None,
            drag: None,
            middle: egui::Vec2::ZERO,
            zoom: 0.0,
            changed: None,
            typed: None,
            stale: false,
            begun: false,
            seen: false,
            route: true,
            said: String::new(),
            sure: None,
            naming: ("", String::new()),
            trial: Trial::default(),
            wish: None,
        }
    }
}

impl Editor {
    /// Whatever has been done since the last time is one step back; what is
    /// typed at a stretch only one in all.
    fn keep(&mut self, typing: bool) {
        if self.drag.is_some() || self.level == self.kept {
            return;
        }
        let same = typing && self.typed.is_some_and(|t| t.elapsed().as_secs_f32() < 1.0);
        let old = std::mem::replace(&mut self.kept, self.level.clone());
        if !same {
            self.undo.push(old);
            if self.undo.len() > BACK {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.typed = typing.then(Instant::now);
        self.touched();
    }

    fn touched(&mut self) {
        self.changed = Some(Instant::now());
        self.sure = None;
        self.chosen = self.chosen.filter(|s| self.level.plan.has(*s));
    }

    fn step_back(&mut self, again: bool) {
        self.keep(false);
        let (from, to) = if again { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some(level) = from.pop() {
            to.push(std::mem::replace(&mut self.level, level));
            self.kept = self.level.clone();
            self.typed = None;
            self.touched();
        }
    }

    /// Another level instead; this one is a step back.
    fn load(&mut self, level: Level) {
        self.said = format!("{}. Ctrl+Z brings back what was here before.", level.name.trim());
        self.level = level;
        (self.zoom, self.chosen) = (0.0, None);
        self.trial = Trial::default();
    }

    fn save(&mut self) {
        let Some(path) = plan::file(self.level.name) else {
            self.said = "Give it a name first.".into();
            return;
        };
        if path.exists() && self.level.file.as_ref() != Some(&path) && self.sure.as_ref() != Some(&path) {
            self.said = format!("There already is a level in {}. Save again to put this one in its place.", path.display());
            self.sure = Some(path);
            return;
        }
        self.said = match plan::save(&self.level, &path) {
            Ok(()) => {
                plan::refresh();
                self.level.file = Some(path.clone());
                self.kept.file = Some(path.clone());
                format!("Saved as {}. It is in the menu now.", path.display())
            }
            Err(e) => format!("It could not be saved: {e}"),
        };
        self.sure = None;
    }

    /// The same level with its start there, or right beside it.
    fn from(&self, at: Square) -> Level {
        let mut level = self.level.clone();
        let free = |s: &Square| matches!(level.plan.at(s.0, s.1), Thing::Open | Thing::Roofed | Thing::Start);
        let near = [(0, 0), (0, 1), (1, 0), (0, -1), (-1, 0)].iter().map(|d| (at.0 + d.0, at.1 + d.1)).find(free);
        if let Some(s) = near {
            draft::put(&mut level, s, Thing::Start, None);
        }
        level
    }
}

/// All of it, once a frame.
fn show(root: &mut egui::Ui, ed: &mut Editor) {
    ed.trial.look();
    keys(root, ed);
    egui::Panel::top("editor-top").show(root, |ui| top(ui, ed));
    egui::Panel::left("editor-left").exact_size(190.0).resizable(false).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| palette(ui, ed));
    });
    egui::Panel::right("editor-right").exact_size(340.0).resizable(false).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            square(ui, ed);
            judged(ui, ed);
            steps(ui, ed);
            whole(ui, ed);
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(20, 22, 24))).show(root, |ui| canvas(ui, ed));
    let typing = root.ctx().text_edit_focused() || root.input(|i| i.pointer.any_down());
    ed.keep(typing);
    // Not while it is still being changed: a large one takes a moment.
    if ed.drag.is_none() && ed.changed.is_some_and(|c| c.elapsed().as_secs_f32() > 0.15) {
        ed.changed = None;
        ed.stale = true;
        ed.report = check(&ed.level);
    }
}

fn keys(ui: &mut egui::Ui, ed: &mut Editor) {
    let hit = |k: Key| ui.input(|i| i.key_pressed(k));
    let (command, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
    if command && hit(Key::S) {
        ed.save();
    }
    if hit(Key::F5) {
        ed.wish = Some(Wish::Play(ed.level.clone()));
    }
    if ui.ctx().text_edit_focused() {
        return;
    }
    if command {
        if hit(Key::Y) || hit(Key::Z) && shift {
            ed.step_back(true);
        } else if hit(Key::Z) {
            ed.step_back(false);
        }
        return;
    }
    for (tool, _, key, _) in TOOLS {
        if hit(key) {
            ed.tool = tool;
        }
    }
    if hit(Key::Escape) {
        if ed.chosen.is_some() {
            ed.chosen = None;
        } else {
            ed.wish = Some(Wish::Close);
        }
    }
    if let Some(at) = ed.chosen
        && (hit(Key::Delete) || hit(Key::Backspace))
    {
        draft::clear(&mut ed.level, at);
    }
    for (key, way) in [(Key::ArrowUp, (0, -1)), (Key::ArrowRight, (1, 0)), (Key::ArrowDown, (0, 1)), (Key::ArrowLeft, (-1, 0))] {
        if !hit(key) {
            continue;
        }
        if let Some(new) = draft::turned(ed.brush, way).filter(|_| ed.tool != Tool::Choose) {
            ed.brush = new;
        }
        if let Some(at) = ed.chosen
            && let Some(new) = draft::turned(ed.level.plan.at(at.0, at.1), way)
        {
            ed.level.plan.put(at, new);
        }
    }
}

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Editor>()
            .add_systems(PreUpdate, switch.after(bevy::input::InputSystems).after(crate::tools::press).before(crate::controls::pause))
            .add_systems(bevy_egui::EguiPrimaryContextPass, edit);
    }
}

/// Whether the game around it has the keys and the mouse.
pub fn closed(editor: Res<Editor>) -> bool {
    !editor.open
}

/// Opens and closes it; while it is open, or something is typed, no key
/// means anything to the game.
fn switch(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut ed: ResMut<Editor>,
    mut playing: ResMut<Playing>,
    mut time: ResMut<Time<Virtual>>,
    mut panel: ResMut<Panel>,
    mut menu: ResMut<Menu>,
    place: Res<Place>,
    photo: Res<Photo>,
    curtain: Query<(), With<Curtain>>,
    mut cursor: Single<&mut CursorOptions>,
) {
    if keys.just_pressed(KeyCode::F4) && curtain.is_empty() && !photo.on {
        ed.open = !ed.open;
        playing.0 = false;
        // Back in the menu one is where one was, or about to begin.
        if *place != Place(0) {
            menu.chosen = *place;
        }
        panel.open = false;
        if ed.open && !ed.begun {
            ed.begun = true;
            if let Ok(draft) = plan::read(DRAFT.as_ref()) {
                ed.level = Level { file: None, ..draft };
                ed.kept = ed.level.clone();
                ed.touched();
            }
        }
    }
    if ed.open {
        time.pause();
        if cursor.grab_mode != CursorGrabMode::None || !cursor.visible {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
        keys.reset_all();
        mouse.reset_all();
    } else if panel.open && panel.typing && !keys.just_pressed(KeyCode::F1) {
        keys.reset_all();
    }
}

fn edit(mut contexts: bevy_egui::EguiContexts, mut ed: ResMut<Editor>, mut playing: ResMut<Playing>, mut travels: MessageWriter<Travel>) -> Result {
    if !ed.open {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let whole = egui::UiBuilder::new().max_rect(ctx.content_rect()).layer_id(egui::LayerId::background());
    let mut root = egui::Ui::new(ctx.clone(), egui::Id::new("editor"), whole);
    root.painter().rect_filled(root.max_rect(), 0.0, root.visuals().panel_fill);
    show(&mut root, &mut ed);
    let wish = ed.wish.take();
    // Whatever happens to the game, the work is not lost.
    if ed.stale || wish.is_some() {
        ed.stale = false;
        if let Err(e) = plan::save(&ed.level, DRAFT.as_ref()) {
            warn!("the draft could not be saved: {e}");
        }
    }
    match wish {
        Some(Wish::Close) => ed.open = false,
        Some(Wish::Play(level)) if check(&level).route.is_empty() => ed.said = "It needs a start before anybody can play it.".into(),
        Some(Wish::Play(level)) => {
            plan::set_trial(level);
            travels.write(Travel(Place::TRIAL));
            ed.open = false;
            playing.0 = true;
        }
        None => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draft::PALETTE, plan::Guard};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    /// The editor by itself on a screen of a usual size.
    struct Desk {
        ctx: egui::Context,
        ed: Editor,
    }

    impl Desk {
        fn new() -> Self {
            let mut desk = Self { ctx: egui::Context::default(), ed: Editor { open: true, ..default() } };
            desk.frame(Vec::new());
            desk.frame(Vec::new());
            desk
        }

        fn frame(&mut self, events: Vec<Event>) {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
            let mut out = self.ctx.run_ui(RawInput { screen_rect, events, ..default() }, |ui| show(ui, &mut self.ed));
            // Nobody paints it.
            out.textures_delta.clear();
        }

        /// Where a square is: the canvas is what the panels leave.
        fn place(&self, (x, z): Square) -> Pos2 {
            let middle = self.ctx.data(|d| d.get_temp::<Rect>(egui::Id::new("canvas"))).unwrap().center();
            middle + (vec2(x as f32 + 0.5, z as f32 + 0.5) - self.ed.middle) * self.ed.zoom
        }

        fn drag(&mut self, from: Square, to: Square, button: PointerButton) {
            let (a, b) = (self.place(from), self.place(to));
            let press = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(a)]);
            self.frame(vec![press(a, true)]);
            self.frame(vec![Event::PointerMoved(a.lerp(b, 0.5))]);
            self.frame(vec![Event::PointerMoved(b)]);
            self.frame(vec![press(b, false)]);
            self.frame(Vec::new());
        }

        fn click(&mut self, at: Square) {
            self.drag(at, at, PointerButton::Primary);
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            for pressed in [true, false] {
                self.frame(vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
            }
            self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        }

        fn at(&self, x: i32, z: i32) -> Thing {
            self.ed.level.plan.at(x, z)
        }
    }

    #[test]
    fn one_draws_with_the_mouse_and_takes_it_back() {
        let mut desk = Desk::new();
        let empty = desk.ed.level.clone();
        desk.drag((5, 5), (12, 5), PointerButton::Primary);
        assert!((5..=12).all(|x| desk.at(x, 5) == Thing::Wall), "a line without holes");
        desk.drag((7, 5), (8, 5), PointerButton::Secondary);
        assert_eq!([6, 7, 8, 9].map(|x| desk.at(x, 5)), [Thing::Wall, Thing::Open, Thing::Open, Thing::Wall]);
        desk.key(Key::Num4, Modifiers::NONE);
        desk.drag((20, 8), (14, 14), PointerButton::Primary);
        assert_eq!((desk.at(14, 8), desk.at(17, 11)), (Thing::Wall, Thing::Roofed));
        // Three strokes, three steps back, and forward again.
        let done = desk.ed.level.clone();
        for _ in 0..3 {
            desk.key(Key::Z, Modifiers::COMMAND);
        }
        assert!(desk.ed.level == empty && desk.ed.undo.is_empty());
        for _ in 0..3 {
            desk.key(Key::Y, Modifiers::COMMAND);
        }
        assert!(desk.ed.level == done);
    }

    #[test]
    fn a_guard_gets_a_round_is_moved_and_turned() {
        let mut desk = Desk::new();
        desk.ed.brush = PALETTE.iter().flat_map(|g| g.1).find(|e| e.0 == "Guard on a round").unwrap().2;
        for s in [(6, 6), (6, 9), (10, 9)] {
            desk.click(s);
        }
        assert_eq!(desk.ed.level.plan.round(1), [(6, 9), (10, 9)]);
        desk.key(Key::Num1, Modifiers::NONE);
        desk.drag((6, 6), (8, 6), PointerButton::Primary);
        assert_eq!(desk.at(6, 6), Thing::Open);
        assert!(matches!(desk.at(8, 6), Thing::Guard(Guard { round: Some(1), .. })) && desk.ed.chosen == Some((8, 6)));
        desk.ed.brush = Thing::Guard(Guard { faces: Some((0, 1)), ..default() });
        desk.key(Key::Num2, Modifiers::NONE);
        desk.click((12, 12));
        desk.key(Key::ArrowLeft, Modifiers::NONE);
        assert!(matches!(desk.at(12, 12), Thing::Guard(Guard { faces: Some((-1, 0)), .. })));
        desk.key(Key::Delete, Modifiers::NONE);
        assert_eq!(desk.at(12, 12), Thing::Open);
    }

    /// Whatever is chosen has its fields drawn, and looking changes nothing.
    #[test]
    fn everything_can_be_looked_at_in_every_level() {
        for i in 0..plan::OURS {
            let mut desk = Desk::new();
            desk.ed.level = plan::get(i).unwrap().clone();
            desk.frame(Vec::new());
            let level = desk.ed.level.clone();
            (desk.ed.zoom, desk.ed.seen) = (0.0, true);
            let mut kinds = Vec::new();
            for (x, z, t) in level.plan.all() {
                if !kinds.contains(&t) {
                    kinds.push(t);
                    desk.ed.chosen = Some((x, z));
                    desk.frame(Vec::new());
                }
            }
            assert!(desk.ed.level == level, "{}", level.name);
        }
    }

    #[test]
    fn a_trial_begins_where_it_is_told() {
        let mut desk = Desk::new();
        desk.click((9, 9));
        let level = desk.ed.from((9, 9));
        let start = level.plan.find(|t| t == Thing::Start);
        assert!(start.len() == 1 && draft::span((8, 8), (10, 10)).any(|s| s == start[0]));
        assert_eq!(desk.at(9, 9), Thing::Wall);
        desk.key(Key::F5, Modifiers::NONE);
        assert_eq!(desk.ed.wish, Some(Wish::Play(desk.ed.level.clone())));
    }
}
