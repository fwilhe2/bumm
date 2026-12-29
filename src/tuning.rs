//! Every number worth turning, in one resource; the panel to turn them on
//! (`F1`); and presets, saved as RON in `presets/`. `presets/default.ron`
//! is loaded at the start if it is there, or the one named on the command
//! line.

use std::{ops::RangeInclusive, path::PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::guns::GunSpec;

const DIR: &str = "presets";

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Tuning {
    pub guns: [GunSpec; 4],
    pub walk: WalkSpec,
    pub lift: LiftSpec,
    pub world: WorldSpec,
    pub foes: FoeSpec,
    pub controls: ControlSpec,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { guns: GunSpec::all(), walk: WalkSpec::default(), lift: LiftSpec::default(), world: WorldSpec::default(), foes: FoeSpec::default(), controls: ControlSpec::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct WalkSpec {
    /// m/s.
    pub pace: f32,
    pub run: f32,
    pub crouch: f32,
    pub jump: f32,
    /// How quickly the feet change one's way, m/s²: on the ground, and in
    /// the air, where in truth they could not at all.
    pub grip: f32,
    pub air_grip: f32,
    /// How fast a slide starts at least, m/s, and what it loses, m/s².
    pub slide: f32,
    pub drag: f32,
    /// The highest edge one can climb, m; 0: none.
    pub climb: f32,
    /// Gravity on people, over that on things: jumps feel floaty at 1.
    pub weight: f32,
    /// How hard somebody can shove, N.
    pub shove: f32,
}

impl Default for WalkSpec {
    fn default() -> Self {
        Self { pace: 3.9, run: 6.6, crouch: 1.9, jump: 5.0, grip: 34.0, air_grip: 10.0, slide: 7.8, drag: 6.5, climb: 1.65, weight: 1.35, shove: 650.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct LiftSpec {
    /// How far it pulls from, m, and the heaviest it takes, kg.
    pub reach: f32,
    pub most: f32,
    /// N while it holds, N s when it kicks, and the fastest that gets, m/s.
    pub force: f32,
    pub punch: f32,
    pub throw: f32,
}

impl Default for LiftSpec {
    fn default() -> Self {
        Self { reach: 24.0, most: 650.0, force: 9000.0, punch: 1900.0, throw: 28.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct WorldSpec {
    pub gravity: f32,
    /// How fast time goes in slow motion.
    pub slow: f32,
    /// How hard blasts push, and bullets: at 1 a bullet hardly moves a
    /// crate, which is right and no fun.
    pub blast: f32,
    pub bullet_push: f32,
    /// What the player takes of each hit; and nothing at all.
    pub harm_to_player: f32,
    pub unhurt: bool,
}

impl Default for WorldSpec {
    fn default() -> Self {
        Self { gravity: 9.81, slow: 0.22, blast: 1.0, bullet_push: 3.5, harm_to_player: 0.26, unhurt: false }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct FoeSpec {
    /// They mind their own business whatever happens.
    pub blind: bool,
    pub health: f32,
    /// How far they see, m, and how long until they are sure, s.
    pub sight: f32,
    pub reaction: f32,
    /// How badly they aim at first, degrees, and how fast it gets better,
    /// 1/s.
    pub error: f32,
    pub settle: f32,
    /// How badly they still aim in the end, degrees.
    pub best: f32,
    /// Seconds from being sure to the first shot, and between bursts.
    pub hold: f32,
    pub pause: f32,
    /// Rounds in a burst, at most.
    pub burst: u32,
    /// How many of them shoot at the same time, at most.
    pub at_once: u32,
    /// Whether they throw any.
    pub grenades: bool,
    /// How well they hear: 1 is as far as a noise carries.
    pub hearing: f32,
    /// How far from their post they go, m.
    pub leash: f32,
    /// m/s, walking and in a hurry.
    pub pace: f32,
    pub run: f32,
    /// How much they like to be behind something, 0 to 1.
    pub care: f32,
    /// Seconds until the next one takes a dead one's place; 0: never.
    pub relief: f32,
}

impl Default for FoeSpec {
    fn default() -> Self {
        Self { blind: false, health: 100.0, sight: 40.0, reaction: 1.2, error: 7.0, settle: 0.35, best: 1.8, hold: 1.0, pause: 2.0, burst: 4, at_once: 2, grenades: true, hearing: 0.4, leash: 12.0, pace: 1.5, run: 3.2, care: 0.7, relief: 25.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct ControlSpec {
    /// How fast the head turns, by what turns it.
    pub mouse: f32,
    pub keys: f32,
    pub pad: f32,
    /// How much keys and sticks are helped to aim; the mouse never is.
    pub help: f32,
    pub rumble: f32,
    /// The picture's angle from top to bottom, degrees.
    pub fov: f32,
    /// How much hits and blasts shake the view, and steps move it.
    pub shake: f32,
    pub bob: f32,
    pub volume: f32,
}

impl Default for ControlSpec {
    fn default() -> Self {
        Self { mouse: 1.0, keys: 1.0, pad: 1.0, help: 0.8, rumble: 1.0, fov: 60.0, shake: 1.0, bob: 1.0, volume: 0.7 }
    }
}

/// Whether the panel is open, and somebody is typing in it.
#[derive(Resource, Default)]
pub struct Panel {
    pub open: bool,
    pub typing: bool,
    name: String,
    message: String,
}

pub fn load(path: &std::path::Path) -> Result<Tuning, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    ron::from_str(&text).map_err(|e| e.to_string())
}

/// Whether a preset was asked for by name.
pub fn named() -> bool {
    std::env::args().skip(1).any(|a| a.ends_with(".ron"))
}

/// What the game starts with.
pub fn starting() -> Tuning {
    let named = std::env::args().skip(1).find(|a| a.ends_with(".ron"));
    let path = named.as_ref().map_or_else(|| PathBuf::from(DIR).join("default.ron"), PathBuf::from);
    if named.is_none() && !path.exists() {
        return Tuning::default();
    }
    load(&path).unwrap_or_else(|e| {
        eprintln!("could not load {}: {e}; using defaults", path.display());
        Tuning::default()
    })
}

fn save(name: &str, tuning: &Tuning) -> Result<PathBuf, String> {
    let clean: String = name.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
    if clean.is_empty() {
        return Err("give the preset a name".into());
    }
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let path = PathBuf::from(DIR).join(format!("{clean}.ron"));
    let text = ron::ser::to_string_pretty(tuning, ron::ser::PrettyConfig::default()).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

/// The numbers at work: the simulation needs these with or without a panel.
pub struct TuningPlugin(pub Tuning);

impl Plugin for TuningPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone()).add_systems(Update, apply.run_if(resource_changed::<Tuning>));
    }
}

fn apply(tuning: Res<Tuning>, mut gravity: ResMut<avian3d::prelude::Gravity>) {
    gravity.0 = Vec3::NEG_Y * tuning.world.gravity;
}

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(bevy_egui::EguiPlugin::default())
            .insert_resource(Panel { open: std::env::var_os("BUMM_PANEL").is_some(), name: "my-preset".into(), ..default() })
            .add_systems(Update, |keys: Res<ButtonInput<KeyCode>>, mut panel: ResMut<Panel>| {
                if keys.just_pressed(KeyCode::F1) {
                    panel.open = !panel.open;
                }
            })
            .add_systems(bevy_egui::EguiPrimaryContextPass, show);
    }
}

fn show(mut contexts: bevy_egui::EguiContexts, mut panel: ResMut<Panel>, mut tuning: ResMut<Tuning>, arsenals: Query<&crate::guns::Arsenal>) -> Result {
    use bevy_egui::egui;
    if !panel.open {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    // Edit a copy, so that it only counts as changed when a value did.
    let mut t = tuning.clone();
    let slider = |ui: &mut egui::Ui, value: &mut f32, range: RangeInclusive<f32>, label: &str| {
        ui.add(egui::Slider::new(value, range).text(label));
    };
    egui::Window::new("Tuning").default_pos([10.0, 10.0]).default_width(330.0).default_height(660.0).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut files: Vec<PathBuf> = std::fs::read_dir(DIR).map(|d| d.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "ron")).collect()).unwrap_or_default();
                files.sort();
                for path in files {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                    if ui.button(&name).clicked() {
                        match load(&path) {
                            Ok(loaded) => {
                                t = loaded;
                                panel.message = format!("loaded {name}");
                            }
                            Err(e) => panel.message = e,
                        }
                    }
                }
                if ui.button("defaults").clicked() {
                    t = Tuning::default();
                    panel.message = "defaults".into();
                }
            });
            ui.horizontal(|ui| {
                let typed = ui.text_edit_singleline(&mut panel.name);
                panel.typing = typed.has_focus();
                if ui.button("save").clicked() {
                    panel.message = match save(&panel.name, &t) {
                        Ok(path) => format!("saved {}", path.display()),
                        Err(e) => e,
                    };
                }
            });
            if !panel.message.is_empty() {
                ui.label(&panel.message);
            }
            ui.label(egui::RichText::new("WASD, arrows, F and the gamepad still play.").small());

            egui::CollapsingHeader::new("World").default_open(true).show(ui, |ui| {
                let w = &mut t.world;
                ui.checkbox(&mut w.unhurt, "nothing hurts me");
                slider(ui, &mut w.harm_to_player, 0.0..=1.0, "harm to me");
                slider(ui, &mut w.gravity, 0.0..=25.0, "gravity (m/s²)");
                slider(ui, &mut w.slow, 0.02..=1.0, "slow motion");
                slider(ui, &mut w.blast, 0.0..=4.0, "blasts push");
                slider(ui, &mut w.bullet_push, 0.0..=20.0, "bullets push");
            });
            egui::CollapsingHeader::new("Opponents").default_open(true).show(ui, |ui| {
                let f = &mut t.foes;
                ui.checkbox(&mut f.blind, "they ignore me");
                slider(ui, &mut f.health, 10.0..=500.0, "health");
                slider(ui, &mut f.sight, 5.0..=150.0, "sight (m)");
                slider(ui, &mut f.reaction, 0.0..=3.0, "reaction (s)");
                slider(ui, &mut f.error, 0.0..=15.0, "aim off by (°)");
                slider(ui, &mut f.settle, 0.1..=5.0, "aim settles (1/s)");
                slider(ui, &mut f.best, 0.0..=8.0, "aim off by, at best (°)");
                slider(ui, &mut f.hold, 0.0..=5.0, "first shot after (s)");
                slider(ui, &mut f.pause, 0.1..=8.0, "between bursts (s)");
                ui.add(egui::Slider::new(&mut f.burst, 1..=15).text("rounds in a burst"));
                ui.add(egui::Slider::new(&mut f.at_once, 1..=10).text("shoot at the same time"));
                ui.checkbox(&mut f.grenades, "throw grenades");
                slider(ui, &mut f.hearing, 0.0..=1.5, "hearing");
                slider(ui, &mut f.leash, 2.0..=100.0, "leaves the post by (m)");
                slider(ui, &mut f.pace, 0.5..=4.0, "walk (m/s)");
                slider(ui, &mut f.run, 1.0..=8.0, "run (m/s)");
                slider(ui, &mut f.care, 0.0..=1.0, "likes cover");
                slider(ui, &mut f.relief, 0.0..=120.0, "replaced after (s), 0 never");
            });
            let held = arsenals.iter().next().map_or(0, |a| a.held);
            if let Some(g) = t.guns.get_mut(held) {
                egui::CollapsingHeader::new(format!("In hand: {}", g.name)).id_salt("gun").default_open(true).show(ui, |ui| {
                    slider(ui, &mut g.speed, 20.0..=1500.0, "muzzle velocity (m/s)");
                    slider(ui, &mut g.grams, 0.5..=60.0, "bullet (g)");
                    slider(ui, &mut g.drag, 0.0..=0.02, "drag (1/m)");
                    ui.add(egui::Slider::new(&mut g.pellets, 1..=40).text("pellets"));
                    ui.label(format!("{:.0} J at the muzzle", g.energy() * g.pellets as f32));
                    slider(ui, &mut g.rpm, 20.0..=2000.0, "rounds a minute");
                    ui.checkbox(&mut g.automatic, "automatic");
                    ui.add(egui::Slider::new(&mut g.magazine, 1..=200).text("magazine"));
                    slider(ui, &mut g.reload, 0.1..=5.0, "reload (s)");
                    slider(ui, &mut g.reload_empty, 0.1..=5.0, "reload empty (s)");
                    slider(ui, &mut g.hip, 0.0..=8.0, "scatter, hip (°)");
                    slider(ui, &mut g.aimed, 0.0..=4.0, "scatter, aimed (°)");
                    slider(ui, &mut g.bloom, 0.0..=2.0, "scatter per shot (°)");
                    slider(ui, &mut g.climb, 0.0..=12.0, "recoil up (°)");
                    slider(ui, &mut g.sway, 0.0..=5.0, "recoil aside (°)");
                    slider(ui, &mut g.settle, 0.5..=20.0, "recoil settles (1/s)");
                    slider(ui, &mut g.jolt, 0.0..=15.0, "jolt (cm)");
                    slider(ui, &mut g.aim_time, 0.02..=1.0, "time to aim (s)");
                    slider(ui, &mut g.zoom, 1.0..=12.0, "zoom");
                });
            }
            egui::CollapsingHeader::new("Lifter").show(ui, |ui| {
                let l = &mut t.lift;
                slider(ui, &mut l.reach, 2.0..=80.0, "reach (m)");
                slider(ui, &mut l.most, 10.0..=3000.0, "heaviest (kg)");
                slider(ui, &mut l.force, 500.0..=40000.0, "force (N)");
                slider(ui, &mut l.punch, 100.0..=20000.0, "kick (N s)");
                slider(ui, &mut l.throw, 5.0..=80.0, "fastest (m/s)");
            });
            egui::CollapsingHeader::new("Walking").show(ui, |ui| {
                let w = &mut t.walk;
                slider(ui, &mut w.pace, 1.0..=10.0, "walk (m/s)");
                slider(ui, &mut w.run, 2.0..=20.0, "run (m/s)");
                slider(ui, &mut w.crouch, 0.5..=5.0, "crouched (m/s)");
                slider(ui, &mut w.jump, 1.0..=15.0, "jump (m/s)");
                slider(ui, &mut w.climb, 0.0..=3.0, "climbs up to (m)");
                slider(ui, &mut w.slide, 3.0..=15.0, "slide (m/s)");
                slider(ui, &mut w.drag, 1.0..=20.0, "a slide loses (m/s²)");
                slider(ui, &mut w.grip, 5.0..=200.0, "grip (m/s²)");
                slider(ui, &mut w.air_grip, 0.0..=100.0, "grip in the air (m/s²)");
                slider(ui, &mut w.weight, 0.2..=3.0, "gravity on people ×");
                slider(ui, &mut w.shove, 0.0..=5000.0, "shove (N)");
            });
            egui::CollapsingHeader::new("Controls and view").show(ui, |ui| {
                let c = &mut t.controls;
                slider(ui, &mut c.mouse, 0.1..=4.0, "mouse speed");
                slider(ui, &mut c.keys, 0.2..=3.0, "arrow keys' speed");
                slider(ui, &mut c.pad, 0.2..=3.0, "stick speed");
                slider(ui, &mut c.help, 0.0..=2.0, "aiming help (keys, stick)");
                slider(ui, &mut c.rumble, 0.0..=2.0, "rumble");
                slider(ui, &mut c.fov, 40.0..=100.0, "field of view (°)");
                slider(ui, &mut c.shake, 0.0..=2.0, "shaking");
                slider(ui, &mut c.bob, 0.0..=2.0, "bobbing with the steps");
                slider(ui, &mut c.volume, 0.0..=1.5, "volume (M mutes)");
            });
        });
    });
    if t != *tuning {
        *tuning = t;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_comes_back_as_it_was_and_may_leave_things_out() {
        let mut tuning = Tuning::default();
        tuning.guns[1].rpm = 1234.0;
        let text = ron::ser::to_string_pretty(&tuning, ron::ser::PrettyConfig::default()).unwrap();
        assert_eq!(ron::from_str::<Tuning>(&text).unwrap(), tuning);
        let sparse: Tuning = ron::from_str("(world: (gravity: 1.6))").unwrap();
        assert_eq!(sparse.world.gravity, 1.6);
        assert_eq!(sparse.guns, GunSpec::all());
    }
}
