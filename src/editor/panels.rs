//! What is round the map: the tools above, what there is to put down on the
//! left, and on the right what is chosen, what is wrong and what to do.

use std::sync::atomic::Ordering;

use bevy_egui::egui::{self, Align2, Color32, FontId, Rect, Sense, vec2};

use super::{
    Editor, TOOLS, Tool, Trial, Wish,
    map::{floor, symbol},
};
use crate::{
    check::raises,
    draft::{self, PALETTE},
    guns::{CARBINE, LIFTER, PISTOL, RIFLE, SHOTGUN},
    items::Item,
    look::Finish,
    mission::EXIT,
    plan::{self, Guard, Level, Thing, word},
    props::Kind,
    sky::Mood,
};

/// A box to pick one of a few from.
fn pick<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, value: &mut T, all: &[(T, &str)]) {
    let now = all.iter().find(|a| a.0 == *value).map_or("?", |a| a.1);
    egui::ComboBox::from_id_salt(id).selected_text(now).width(if id == "step" { 118.0 } else { 165.0 }).show_ui(ui, |ui| {
        for (v, name) in all {
            ui.selectable_value(value, *v, *name);
        }
    });
}

fn pick_flag(ui: &mut egui::Ui, id: &str, value: &mut &'static str, all: &[&'static str]) {
    let names: Vec<_> = all.iter().map(|f| (*f, *f)).collect();
    pick(ui, id, value, &names);
}

fn write(ui: &mut egui::Ui, text: &mut &'static str, wide: f32) {
    let mut new = text.to_string();
    if ui.add(egui::TextEdit::singleline(&mut new).desired_width(wide)).changed() {
        *text = word(&new);
    }
}

/// Whether it was changed: only to show it already bends the numbers.
fn colour(ui: &mut egui::Ui, value: &mut [f32; 3]) -> bool {
    let mut new = *value;
    let changed = ui.color_edit_button_rgb(&mut new).changed();
    if changed {
        *value = new;
    }
    changed
}

fn small(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.5).color(Color32::from_gray(160)));
}

const WAYS: [((i32, i32), &str); 4] = [((0, -1), "north, up"), ((1, 0), "east, right"), ((0, 1), "south, down"), ((-1, 0), "west, left")];

pub fn top(ui: &mut egui::Ui, ed: &mut Editor) {
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.menu_button("New", |ui| {
            for (name, w, d) in [("small, 48 by 36 m", 24, 18), ("middle, 80 by 60 m", 40, 30), ("large, 140 by 100 m", 70, 50)] {
                if ui.button(name).clicked() {
                    ed.load(Level::empty(w, d));
                    ui.close();
                }
            }
        });
        ui.menu_button("Open", |ui| {
            let mut own = false;
            for level in (0..plan::count()).filter_map(plan::get) {
                if level.file.is_some() && !own {
                    own = true;
                    ui.separator();
                }
                let name = level.name.trim_start_matches(|c: char| c.is_ascii_digit()).trim();
                let label = if own { level.name.to_owned() } else { format!("A copy of {name}") };
                if ui.button(label).clicked() {
                    let copy = if own { level.clone() } else { Level { name: word(&format!("My {}", name.to_lowercase())), ..level.clone() } };
                    ed.load(copy);
                    ui.close();
                }
            }
        });
        if ui.button("Save").on_hover_text("Ctrl+S").clicked() {
            ed.save();
        }
        ui.separator();
        if ui.add_enabled(!ed.undo.is_empty(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
            ed.step_back(false);
        }
        if ui.add_enabled(!ed.redo.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Y").clicked() {
            ed.step_back(true);
        }
        ui.separator();
        for (tool, name, _, what) in TOOLS {
            if ui.selectable_label(ed.tool == tool, name).on_hover_text(what).clicked() {
                ed.tool = tool;
            }
        }
        ui.separator();
        ui.checkbox(&mut ed.route, "way through").on_hover_text("The shortest way that does all there is to do, in its order.");
        ui.checkbox(&mut ed.seen, "what guards see").on_hover_text("The redder a square, the more of them see it. Nobody should see the start or a checkpoint.");
        if ui.button("Show all").clicked() {
            ed.zoom = 0.0;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Close").on_hover_text("Esc or F4. What you did is kept.").clicked() {
                ed.wish = Some(Wish::Close);
            }
            if ui.button(egui::RichText::new("Play").strong()).on_hover_text("F5. F4 brings you back here.").clicked() {
                ed.wish = Some(Wish::Play(ed.level.clone()));
            }
        });
    });
    let tip = TOOLS.iter().find(|t| t.0 == ed.tool).map_or("", |t| t.3);
    let said = if ed.said.is_empty() { format!("{tip}. Right button: take away. Wheel: nearer. Middle button, or Space and drag: move the map.") } else { ed.said.clone() };
    ui.label(egui::RichText::new(said).size(12.0));
    ui.add_space(2.0);
}

pub fn palette(ui: &mut egui::Ui, ed: &mut Editor) {
    for (group, things) in PALETTE {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(*group).strong());
        for (name, what, thing) in *things {
            // One that was turned is still the same one.
            let on = ed.tool != Tool::Choose && (ed.brush == *thing || draft::turned(*thing, (0, 1)).is_some_and(|t| Some(t) == draft::turned(ed.brush, (0, 1))) && draft::name(ed.brush) == name.trim());
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::click());
            if on || response.hovered() {
                ui.painter().rect_filled(rect, 3.0, if on { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.hovered.weak_bg_fill });
            }
            let icon = Rect::from_min_size(rect.min + vec2(3.0, 2.0), vec2(17.0, 17.0));
            let shown = if on { ed.brush } else { *thing };
            ui.painter().rect_filled(icon, 0.0, floor(shown, false));
            symbol(ui.painter(), icon, shown);
            ui.painter().text(rect.left_center() + vec2(27.0, 0.0), Align2::LEFT_CENTER, name.trim(), FontId::proportional(13.0), if on { Color32::WHITE } else { ui.visuals().text_color() });
            let response = if what.is_empty() { response } else { response.on_hover_text(*what) };
            if response.clicked() {
                ed.brush = *thing;
                ed.said.clear();
                if ed.tool == Tool::Choose || !draft::paints(*thing) {
                    ed.tool = Tool::Draw;
                }
            }
        }
    }
}

/// What is on the chosen square, and all that can be said about it.
pub fn square(ui: &mut egui::Ui, ed: &mut Editor) {
    let Some(at) = ed.chosen else {
        ui.add_space(4.0);
        small(ui, "Nothing is chosen. Click something with the tool \"Choose\".");
        return;
    };
    let mut thing = ed.level.plan.at(at.0, at.1);
    let flags = draft::flags(&ed.level);
    ui.heading(draft::name(thing));
    small(ui, &format!("square {}, {}", at.0, at.1));
    // What one can wait for: only what really happens.
    let happens: Vec<&'static str> = flags.iter().copied().filter(|f| *f != EXIT && ed.level.plan.things.iter().any(|t| raises(*t) == Some(*f))).collect();
    let mut named = None;
    egui::Grid::new("square").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
        match &mut thing {
            Thing::Door(needs, paint) => {
                ui.label("opens");
                let mut locked = needs.is_some();
                ui.vertical(|ui| {
                    ui.radio_value(&mut locked, false, "when somebody comes");
                    ui.add_enabled(!happens.is_empty(), egui::RadioButton::new(locked, "for this:")).clicked().then(|| locked = true);
                    *needs = if locked { needs.or(happens.last().copied()) } else { None };
                    if let Some(flag) = needs {
                        pick_flag(ui, "needs", flag, &happens);
                    }
                });
                ui.end_row();
                ui.label("colour");
                colour(ui, paint);
                ui.end_row();
            }
            Thing::Stairs(x, z) => {
                let mut way = (*x, *z);
                ui.label("lead up to the");
                pick(ui, "stairs", &mut way, &WAYS);
                (*x, *z) = way;
                ui.end_row();
            }
            Thing::Guard(g) => guard(ui, g, &happens),
            Thing::Way(round, order) => {
                ui.label("round");
                ui.add(egui::DragValue::new(round).range(1..=250));
                ui.end_row();
                ui.label("comes as number");
                ui.add(egui::DragValue::new(order).range(1..=250));
                ui.end_row();
            }
            Thing::Item(item) | Thing::Prize(item, _) => {
                match item {
                    Item::Health(much) | Item::Armour(much) => {
                        ui.label("how much");
                        ui.add(egui::DragValue::new(much).range(5.0..=100.0));
                        ui.end_row();
                    }
                    Item::Rounds(_, much) | Item::Grenades(much) => {
                        ui.label("how many");
                        ui.add(egui::DragValue::new(much).range(1..=180));
                        ui.end_row();
                    }
                    Item::Key(paint) => {
                        ui.label("colour");
                        if colour(ui, paint) {
                            named = Some(*paint);
                        }
                        ui.end_row();
                    }
                    Item::Gun(gun) => {
                        ui.label("which");
                        pick(ui, "gun", gun, &GUNS);
                        ui.end_row();
                    }
                }
            }
            Thing::Prop(kind) => {
                ui.label("what");
                let names: Vec<(Kind, String)> = KINDS.iter().map(|k| (*k, format!("{k:?}").to_lowercase())).collect();
                pick(ui, "kind", kind, &names.iter().map(|k| (k.0, k.1.as_str())).collect::<Vec<_>>());
                ui.end_row();
            }
            Thing::Switch(_, label) => {
                ui.label("pressing it is to");
                write(ui, label, 165.0);
                ui.end_row();
            }
            _ => {}
        }
        // The name that others wait for.
        let was = raises(thing).filter(|f| *f != EXIT);
        if let Some(flag) = was {
            ui.label("its name");
            if ed.naming.0 != flag {
                ed.naming = (flag, flag.to_owned());
            }
            let field = ui.add(egui::TextEdit::singleline(&mut ed.naming.1).desired_width(165.0)).on_hover_text("Doors, guards and the list of what to do know it by this name.");
            let done = field.lost_focus();
            ui.end_row();
            if done && ed.naming.1.trim() != flag {
                let to = ed.naming.1.clone();
                ed.level.plan.put(at, thing);
                if draft::rename(&mut ed.level, flag, &to) {
                    thing = ed.level.plan.at(at.0, at.1);
                } else {
                    ed.said = format!("\"{}\" cannot be its name: something else has it, or it is empty.", to.trim());
                }
                ed.naming.0 = "";
            }
            let there = ed.level.steps.iter().any(|s| s.1 == flag);
            ui.label("");
            let mut wanted = there;
            ui.checkbox(&mut wanted, "is something to do").on_hover_text("Then it is on the list below, and a marker leads there.");
            if wanted && !there {
                draft::to_do(&mut ed.level, word(&format!("Find the {flag}")), flag);
            } else if there && !wanted {
                ed.level.steps.retain(|s| s.1 != flag);
            }
            ui.end_row();
        }
    });
    if thing != ed.level.plan.at(at.0, at.1) {
        ed.level.plan.put(at, thing);
    }
    if let (Some(paint), Thing::Prize(_, key)) = (named, thing) {
        // The doors of a key have its colour.
        for t in &mut ed.level.plan.things {
            if let Thing::Door(Some(f), p) = t
                && *f == key
            {
                *p = paint;
            }
        }
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Take away").on_hover_text("Del, or the right button on the map").clicked() {
            draft::clear(&mut ed.level, at);
        }
        if ui.button("Play from here").clicked() {
            ed.wish = Some(Wish::Play(ed.from(at)));
        }
    });
    ui.horizontal(|ui| {
        small(ui, "here one more, one less:");
        for (column, name) in [(false, "row"), (true, "column")] {
            ui.label(name);
            let k = if column { at.0 } else { at.1 };
            if ui.small_button("+").clicked() {
                draft::insert(&mut ed.level, column, k.max(1));
            }
            if ui.small_button("−").clicked() {
                draft::remove(&mut ed.level, column, k);
            }
        }
    });
    ui.separator();
}

const GUNS: [(usize, &str); 5] = [(PISTOL, "pistol"), (CARBINE, "carbine"), (SHOTGUN, "shotgun"), (RIFLE, "rifle"), (LIFTER, "lifter")];
const KINDS: [Kind; 15] = [Kind::Crate, Kind::Drum, Kind::Fuel, Kind::Gas, Kind::Block, Kind::Cinder, Kind::Plank, Kind::Pallet, Kind::Tyre, Kind::Melon, Kind::Bottle, Kind::Can, Kind::Ball, Kind::Cone, Kind::Table];

/// How they stand guard, and when.
fn guard(ui: &mut egui::Ui, g: &mut Guard, happens: &[&'static str]) {
    ui.label("until they see you");
    ui.vertical(|ui| {
        let mut how = if g.round.is_some() { 2 } else { g.faces.is_some() as u8 };
        ui.radio_value(&mut how, 0, "walk about their post");
        ui.radio_value(&mut how, 1, "stand and look one way");
        ui.radio_value(&mut how, 2, "go round by the ways of a round");
        g.faces = (how == 1).then(|| g.faces.unwrap_or((0, 1)));
        g.round = (how == 2).then(|| g.round.unwrap_or(1));
    });
    ui.end_row();
    if let Some(way) = &mut g.faces {
        ui.label("look to the");
        pick(ui, "faces", way, &WAYS);
        ui.end_row();
    }
    if let Some(round) = &mut g.round {
        ui.label("which round");
        ui.add(egui::DragValue::new(round).range(1..=250));
        ui.end_row();
    }
    ui.label("in a fight go");
    ui.add(egui::Slider::new(&mut g.leash, 2.0..=40.0).step_by(1.0).suffix(" m")).on_hover_text("How far from their post they follow you, or look for cover.");
    ui.end_row();
    ui.label("are there");
    ui.vertical(|ui| {
        let mut later = g.waits.is_some();
        ui.radio_value(&mut later, false, "from the beginning");
        ui.add_enabled(!happens.is_empty(), egui::RadioButton::new(later, "only after this:")).clicked().then(|| later = true);
        g.waits = if later { g.waits.or(happens.last().copied()) } else { None };
        if let Some(flag) = &mut g.waits {
            pick_flag(ui, "waits", flag, happens);
        }
    });
    ui.end_row();
    ui.label("belong together");
    let mut group = g.group.is_some();
    ui.checkbox(&mut group, "with others").on_hover_text("When the last of those with the same name has fallen, that counts as done: a door can open for it.");
    let known = || happens.iter().copied().find(|f| f.starts_with("squad")).unwrap_or("squad");
    g.group = if group { g.group.or_else(|| Some(known())) } else { None };
    ui.end_row();
}

/// What `check` says, and the bot.
pub fn judged(ui: &mut egui::Ui, ed: &mut Editor) {
    let r = &ed.report;
    let (color, head) = if !r.playable() {
        (Color32::from_rgb(255, 110, 90), "Cannot be finished yet")
    } else if r.notes.is_empty() {
        (Color32::from_rgb(120, 220, 130), "Good to play")
    } else {
        (Color32::from_rgb(240, 200, 90), "Can be finished, could be better")
    };
    ui.label(egui::RichText::new(head).heading().color(color));
    small(ui, &format!("{} m to go, {} guards, {} of them come later", r.route.len() * 2, r.guards, r.later));
    let mut to = None;
    for note in &r.notes {
        let text = egui::RichText::new(&note.text).color(if note.grave { Color32::from_rgb(255, 130, 110) } else { Color32::from_rgb(225, 205, 150) });
        let label = ui.add(egui::Label::new(text).wrap().sense(Sense::click()));
        if let Some(at) = note.at
            && label.on_hover_text("Click to see where").clicked()
        {
            to = Some(at);
        }
    }
    if let Some(at) = to {
        ed.chosen = Some(at);
        ed.tool = Tool::Choose;
        ed.middle = vec2(at.0 as f32 + 0.5, at.1 as f32 + 0.5);
        ed.zoom = ed.zoom.max(16.0);
    }
    ui.add_space(4.0);
    if ed.trial.runs.is_empty() {
        let ready = ed.report.playable() && ed.changed.is_none();
        if ui.add_enabled(ready, egui::Button::new("Let a bot play it")).on_hover_text("Twice, and faster than you could. It aims so-so and never hides cleverly: then you see where it is hard.").clicked() {
            ed.trial = Trial::of(&ed.level);
        }
    } else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!("{} still playing, {} so far", ed.trial.runs.len(), crate::settings::clock(ed.trial.spent.load(Ordering::Relaxed) as f32)));
            if ui.button("Stop").clicked() {
                ed.trial = Trial::default();
            }
        });
    }
    for out in &ed.trial.out {
        ui.add(egui::Label::new(format!("It {}.", out.words())).wrap());
    }
    if !ed.trial.out.is_empty() {
        small(ui, "On the map: red spots where it was hit, crosses where it died.");
    }
    ui.separator();
}

/// What is to be done, in its order.
pub fn steps(ui: &mut egui::Ui, ed: &mut Editor) {
    ui.heading("What to do");
    let flags: Vec<&'static str> = draft::flags(&ed.level).into_iter().filter(|f| *f != EXIT).collect();
    let (mut swap, mut gone) = (None, None);
    let last = ed.level.steps.len().saturating_sub(1);
    for (i, (text, flag)) in ed.level.steps.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            write(ui, text, 300.0);
            ui.horizontal(|ui| {
                if *flag == EXIT {
                    small(ui, "done at the exit");
                    return;
                }
                small(ui, "done with");
                pick_flag(ui, "step", flag, &flags);
                if ui.add_enabled(i > 0, egui::Button::new("up").small()).clicked() {
                    swap = Some(i - 1);
                }
                if ui.add_enabled(i + 1 < last, egui::Button::new("down").small()).clicked() {
                    swap = Some(i);
                }
                if ui.small_button("off").on_hover_text("Off the list").clicked() {
                    gone = Some(i);
                }
            });
        });
    }
    if let Some(i) = swap {
        ed.level.steps.swap(i, i + 1);
    }
    if let Some(i) = gone {
        ed.level.steps.remove(i);
    }
    let missing: Vec<&'static str> = flags.into_iter().filter(|f| !ed.level.steps.iter().any(|s| s.1 == *f)).collect();
    if !missing.is_empty() {
        ui.menu_button("One more", |ui| {
            for flag in missing {
                if ui.button(flag).clicked() {
                    draft::to_do(&mut ed.level, word(&format!("Find the {flag}")), flag);
                    ui.close();
                }
            }
        });
    }
    if !ed.level.steps.iter().any(|s| s.1 == EXIT) {
        ed.level.steps.push(("Get out", EXIT));
    }
    ui.separator();
}

/// What the level is like as a whole.
pub fn whole(ui: &mut egui::Ui, ed: &mut Editor) {
    let level = &mut ed.level;
    ui.heading("The level");
    egui::Grid::new("whole").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
        ui.label("name");
        write(ui, &mut level.name, 190.0);
        ui.end_row();
        ui.label("light");
        pick(ui, "mood", &mut level.mood, &[(Mood::Afternoon, "afternoon"), (Mood::Sunset, "sunset"), (Mood::Overcast, "clouds"), (Mood::Night, "night")]);
        ui.end_row();
        ui.label("walls");
        ui.horizontal(|ui| {
            pick(ui, "walls", &mut level.walls.0, &[(Finish::Brick, "brick"), (Finish::Concrete, "concrete"), (Finish::Wood, "wood"), (Finish::Paint, "painted metal")]);
            colour(ui, &mut level.walls.1);
        });
        ui.end_row();
        ui.label("begins with");
        ui.vertical(|ui| {
            for (gun, name) in GUNS {
                ui.horizontal(|ui| {
                    let mut there = level.arms.iter().position(|a| a.0 == gun);
                    let mut has = there.is_some();
                    if ui.checkbox(&mut has, name).changed() {
                        match there.take() {
                            Some(i) => drop(level.arms.remove(i)),
                            None => level.arms.push((gun, [0, 60, 14, 10, 0][gun])),
                        }
                    }
                    if let Some(i) = there
                        && ![PISTOL, LIFTER].contains(&gun)
                    {
                        ui.add(egui::DragValue::new(&mut level.arms[i].1).range(0..=180).suffix(" rounds"));
                    }
                });
            }
        });
        ui.end_row();
        ui.label("size");
        ui.label(format!("{} by {} squares, {} by {} m", level.plan.wide, level.plan.deep, level.plan.wide * 2, level.plan.deep * 2));
        ui.end_row();
        for (name, column, far) in [("north", false, false), ("south", false, true), ("west", true, false), ("east", true, true)] {
            ui.label(format!("  in the {name}"));
            ui.horizontal(|ui| {
                for (label, by) in [("−4", -4), ("−1", -1), ("+1", 1), ("+4", 4)] {
                    if ui.small_button(label).clicked() {
                        for _ in 0..i32::abs(by) {
                            let long = if column { level.plan.wide } else { level.plan.deep };
                            // Inside of the outer wall, which stays.
                            if by > 0 {
                                draft::insert(level, column, if far { long - 1 } else { 1 });
                            } else {
                                draft::remove(level, column, if far { long - 2 } else { 1 });
                            }
                        }
                    }
                }
            });
            ui.end_row();
        }
    });
}
