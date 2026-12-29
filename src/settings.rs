//! What the player chose, kept in `saves/settings.ron`: how well it is drawn,
//! full screen, sound, how the controls feel; and the best time in each level.

use std::{collections::BTreeMap, path::Path};

use bevy::{
    prelude::*,
    window::{MonitorSelection, WindowMode},
};
use serde::{Deserialize, Serialize};

use crate::{
    lens::Quality,
    mission::{Mission, Place},
    sound::Muted,
    tuning::{ControlSpec, Tuning},
};

const FILE: &str = "saves/settings.ron";

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    quality: Quality,
    fullscreen: bool,
    muted: bool,
    controls: ControlSpec,
    /// Seconds, by the level's name.
    best: BTreeMap<String, f32>,
}

/// The best times.
#[derive(Resource, Default)]
pub struct Best {
    times: BTreeMap<String, f32>,
    /// Whether the level just finished was one.
    pub fresh: bool,
}

impl Best {
    pub fn of(&self, place: Place) -> Option<f32> {
        self.times.get(place.level()?.name).copied()
    }

    fn enter(&mut self, place: Place, time: f32) {
        // What is only tried may begin anywhere.
        let Some(level) = place.level().filter(|_| place != Place::TRIAL) else { return };
        self.fresh = self.of(place).is_none_or(|best| time < best);
        if self.fresh {
            self.times.insert(level.name.into(), time);
        }
    }
}

/// Minutes and seconds.
pub fn clock(time: f32) -> String {
    format!("{}:{:02}", time as u32 / 60, time as u32 % 60)
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Best>().add_systems(Update, record);
        // Pictures and measuring are the same whatever somebody chose, and
        // leave that alone.
        if !crate::tools::scripted() {
            app.add_systems(PreStartup, load).add_systems(Last, keep);
        }
    }
}

fn read(path: &Path) -> Saved {
    let Ok(text) = std::fs::read_to_string(path) else { return Saved::default() };
    ron::from_str(&text).unwrap_or_else(|e| {
        // It will be written anew: whoever changed it by hand gets it back.
        warn!("could not read {}: {e}; using defaults", path.display());
        let _ = std::fs::rename(path, path.with_extension("ron.broken"));
        Saved::default()
    })
}

fn load(mut quality: ResMut<Quality>, mut muted: ResMut<Muted>, mut tuning: ResMut<Tuning>, mut best: ResMut<Best>, mut window: Single<&mut Window>) {
    // From nothing it is not to undo the controls of presets/default.ron.
    if !Path::new(FILE).exists() {
        return;
    }
    let saved = read(Path::new(FILE));
    if std::env::var_os("BUMM_QUALITY").is_none() {
        *quality = saved.quality;
    }
    if !crate::tuning::named() {
        tuning.controls = saved.controls;
    }
    if saved.fullscreen {
        window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
    }
    muted.0 = saved.muted;
    best.times = saved.best;
}

fn keep(quality: Res<Quality>, muted: Res<Muted>, tuning: Res<Tuning>, best: Res<Best>, windows: Query<&Window>, mouse: Res<ButtonInput<MouseButton>>, mut last: Local<Option<Saved>>) {
    // Not at every step of a slider, and not when the window is gone.
    let Ok(window) = windows.single() else { return };
    if last.is_some() && mouse.pressed(MouseButton::Left) {
        return;
    }
    let now = Saved { quality: *quality, fullscreen: window.mode != WindowMode::Windowed, muted: muted.0, controls: tuning.controls.clone(), best: best.times.clone() };
    if last.as_ref() == Some(&now) {
        return;
    }
    if last.is_some() {
        let text = ron::ser::to_string_pretty(&now, ron::ser::PrettyConfig::default()).unwrap_or_default();
        if let Err(e) = std::fs::create_dir_all("saves").and_then(|_| std::fs::write(FILE, text)) {
            warn!("could not save the settings: {e}");
        }
    }
    *last = Some(now);
}

/// Whether the game is as it was made: how it feels in the hand is up to
/// everybody, but with other guns or guards a time says nothing.
fn plain(tuning: &Tuning) -> bool {
    *tuning == Tuning { controls: tuning.controls.clone(), ..default() }
}

fn record(mission: Res<Mission>, place: Res<Place>, tuning: Res<Tuning>, mut best: ResMut<Best>, mut fair: Local<bool>, mut told: Local<bool>) {
    if mission.time == 0.0 {
        *fair = true;
    }
    *fair &= plain(&tuning);
    if !mission.over {
        *told = false;
    } else if !*told {
        *told = true;
        best.fresh = false;
        if *fair {
            best.enter(*place, mission.time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_and_old_ones_still_count() {
        let saved = Saved { quality: Quality::High, muted: true, best: [("1  Depot".to_string(), 61.5)].into(), ..default() };
        let text = ron::ser::to_string_pretty(&saved, ron::ser::PrettyConfig::default()).unwrap();
        assert_eq!(ron::from_str::<Saved>(&text).unwrap(), saved);
        let sparse: Saved = ron::from_str("(quality: Low)").unwrap();
        assert_eq!(sparse, Saved { quality: Quality::Low, ..default() });
    }

    #[test]
    fn a_broken_file_is_put_aside() {
        let path = std::env::temp_dir().join(format!("bumm-settings-{}.ron", std::process::id()));
        std::fs::write(&path, "(quality: Lovely)").unwrap();
        assert_eq!(read(&path), Saved::default());
        let aside = path.with_extension("ron.broken");
        assert!(!path.exists() && aside.exists());
        std::fs::remove_file(aside).unwrap();
    }

    #[test]
    fn only_a_better_time_in_the_game_as_it_is_counts() {
        let mut app = App::new();
        app.insert_resource(Place(1)).init_resource::<Mission>().init_resource::<Best>().insert_resource(Tuning::default()).add_systems(Update, record);
        let mut play = |time: f32, health: f32| {
            *app.world_mut().resource_mut::<Mission>() = Mission::default();
            app.world_mut().resource_mut::<Tuning>().foes.health = health;
            app.update();
            // Put back before the end, it still was another game.
            app.world_mut().resource_mut::<Tuning>().foes.health = 100.0;
            let mut mission = app.world_mut().resource_mut::<Mission>();
            (mission.time, mission.over) = (time, true);
            app.update();
            app.update();
            let best = app.world().resource::<Best>();
            (best.of(Place(1)), best.fresh)
        };
        assert_eq!(play(50.0, 1.0), (None, false));
        assert_eq!(play(90.0, 100.0), (Some(90.0), true));
        assert_eq!(play(95.0, 100.0), (Some(90.0), false));
        assert_eq!(play(80.0, 100.0), (Some(80.0), true));
        assert_eq!(app.world().resource::<Best>().of(Place(0)), None);
        assert_eq!(clock(80.9), "1:20");
    }
}
