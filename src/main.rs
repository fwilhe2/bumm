//! bumm: a few levels, and a yard to shoot, throw and blow things up in.

mod armoury;
mod ballistics;
mod bot;
mod check;
mod controls;
mod draft;
mod editor;
mod effects;
mod figure;
mod foes;
mod guns;
mod harm;
mod hud;
mod items;
mod lens;
mod levels;
mod lift;
mod loading;
mod look;
mod menu;
mod mission;
mod people;
mod photo;
mod plan;
mod player;
mod props;
mod scenery;
mod sculpt;
mod settings;
mod shapes;
mod sky;
mod sound;
mod textures;
mod tools;
mod tuning;
mod viewmodel;
mod walker;
mod ways;
mod wits;
mod yard;

use std::time::Duration;

use avian3d::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::{light::{DirectionalLightShadowMap, ShadowFilteringMethod}, prelude::*, render::RenderPlugin, window::WindowResolution};

/// Everything that happens, with or without anybody watching.
struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(60.0))
            .add_plugins(PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()))
            .add_message::<sound::Play>()
            .add_plugins((
                tuning::TuningPlugin(tuning::starting()),
                walker::WalkerPlugin,
                ways::WaysPlugin,
                harm::HarmPlugin,
                guns::GunsPlugin,
                ballistics::BallisticsPlugin,
                props::PropsPlugin,
                lift::LiftPlugin,
                player::PlayerPlugin,
                foes::FoesPlugin,
                yard::YardPlugin,
                items::ItemsPlugin,
                mission::MissionPlugin,
            ))
            .add_systems(PreStartup, |mut commands: Commands, mut time: ResMut<Time<Virtual>>| {
                // A slow computer slows the game down rather than choking.
                // When it only runs for a picture, it had better get there.
                time.set_max_delta(Duration::from_millis(if std::env::var_os("BUMM_SHOT").is_some() { 250 } else { 50 }));
                player::spawn(&mut commands, Transform::from_translation(player::START));
            });
    }
}

/// The game with nobody to see it, step by step.
fn game(place: mission::Place) -> App {
    let mut app = App::new();
    app.insert_resource(place);
    app.add_plugins((MinimalPlugins, TransformPlugin, SimPlugin)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    app.finish();
    app.cleanup();
    // Handing small systems to other threads takes longer than they do.
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    }
    app
}

/// `bumm check level.ron…` says what is wrong with levels, `bumm bot
/// level.ron` lets somebody play it. Whether that was all there was to do.
fn command() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((what, files)) = args.split_first().filter(|a| a.0 == "check" || a.0 == "bot") else { return false };
    let mut fine = true;
    for file in files {
        let level = match plan::read(file.as_ref()) {
            Ok(level) => level,
            Err(e) => {
                println!("{file}: {e}");
                fine = false;
                continue;
            }
        };
        let report = check::check(&level);
        println!("{}: {} m, {} guards, {} of them later", level.name, report.route.len() * 2, report.guards, report.later);
        for note in &report.notes {
            fine &= !note.grave;
            let at = note.at.map_or(String::new(), |(x, z)| format!(" at {x}, {z}"));
            println!("  {}{at}: {}", if note.grave { "WRONG" } else { "hint" }, note.text);
        }
        if what == "bot" && report.playable() {
            plan::set_trial(level);
            // One after the other is chance: three of them, side by side.
            let seeds = match std::env::var("BUMM_BOT").ok().and_then(|n| n.parse().ok()) {
                Some(one) => one..=one,
                None => 1..=3,
            };
            let runs: Vec<_> = seeds.map(|seed| std::thread::spawn(move || bot::play(mission::Place::TRIAL, seed, 1200.0, || true))).collect();
            for out in runs.into_iter().filter_map(|r| r.join().ok()) {
                println!("  the bot {}", out.words());
                // Where it is hard: by squares of ten.
                let mut hard: std::collections::BTreeMap<(i32, i32), f32> = Default::default();
                out.hurts.iter().for_each(|((x, z), much)| *hard.entry((x / 10 * 10, z / 10 * 10)).or_default() += much);
                println!("    died at {:?}; hurt about {}", out.deaths, hard.iter().map(|((x, z), much)| format!("{x},{z}: {much:.0}")).collect::<Vec<_>>().join("  "));
            }
        }
    }
    std::process::exit(if fine { 0 } else { 1 });
}

fn main() {
    if command() {
        return;
    }
    plan::refresh();
    let [w, h] = tools::floats::<2>("BUMM_SIZE").unwrap_or([1280.0, 720.0]);
    let window = Window { title: "bumm".into(), name: Some("bumm".into()), resolution: WindowResolution::new(w as u32, h as u32), ..default() };
    // Behind the first menu lies the yard. A level can also be a file.
    let mut place = mission::Place(tools::floats::<1>("BUMM_LEVEL").map_or(0, |[n]| n as usize));
    if let Some(file) = std::env::var_os("BUMM_LEVEL").filter(|f| f.to_string_lossy().ends_with(".ron")) {
        match plan::read(file.as_ref()) {
            Ok(level) => {
                plan::set_trial(level);
                place = mission::Place::TRIAL;
            }
            Err(e) => eprintln!("could not read {}: {e}", file.display()),
        }
    }
    App::new()
        .insert_resource(place)
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), ..default() })
                // On a picture everything is there from the first frame on.
                .set(RenderPlugin { synchronous_pipeline_compilation: std::env::var_os("BUMM_SHOT").is_some(), ..default() }),
        )
        .insert_resource(DirectionalLightShadowMap { size: 2048 })
        .add_plugins(SimPlugin)
        .add_plugins((
            tools::ToolsPlugin,
            controls::ControlsPlugin,
            tuning::PanelPlugin,
            sky::SkyPlugin,
            look::LookPlugin,
            lens::LensPlugin,
            people::PeoplePlugin,
            player::EyesPlugin,
            viewmodel::ViewmodelPlugin,
            effects::EffectsPlugin,
            sound::SoundPlugin,
            hud::HudPlugin,
            menu::MenuPlugin,
            editor::EditorPlugin,
        ))
        // The settings last: what was kept takes the place of what the
        // others start with.
        .add_plugins((loading::LoadingPlugin, photo::PhotoPlugin, settings::SettingsPlugin))
        // The softer shadow filter hangs some Intel graphics.
        .add_systems(PostStartup, |mut commands: Commands, cameras: Query<Entity, With<Camera3d>>| {
            for camera in &cameras {
                commands.entity(camera).insert(ShadowFilteringMethod::Hardware2x2);
            }
        })
        .run();
}

#[cfg(test)]
mod tests {
    pub(crate) use super::game;
    use super::*;

    fn yard() -> App {
        game(mission::Place(0))
    }

    pub fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            app.update();
        }
    }

    #[test]
    fn the_yard_comes_to_rest_and_the_player_stands() {
        let mut app = yard();
        run(&mut app, 4.0);
        let world = app.world_mut();
        let (_, walker, at) = world.query::<(&player::Player, &walker::Walker, &Transform)>().single(world).unwrap();
        assert!(walker.grounded, "in the air at {}", at.translation);
        assert!(walker.feet(at.translation).y.abs() < 0.1);
        for (kind, at) in world.query::<(&props::Kind, &Transform)>().iter(world) {
            assert!(at.translation.is_finite() && at.translation.y > -0.1, "{kind:?} fell to {}", at.translation);
        }
        assert_eq!(world.query::<&foes::Foe>().iter(world).count(), 5);
    }

    #[test]
    fn nobody_bothers_a_player_who_stays_at_the_start() {
        let mut app = yard();
        for _ in 0..60 {
            run(&mut app, 0.5);
            let world = app.world_mut();
            assert!(world.query::<&foes::Foe>().iter(world).all(|f| f.notice == 0.0));
        }
        let world = app.world_mut();
        assert_eq!(world.query::<&player::Player>().single(world).unwrap().health, 100.0);
    }

    /// Whoever only stands there and looks about is left alone.
    #[test]
    fn a_level_begins_in_peace() {
        for level in 1..mission::Place::count() {
            let mut app = game(mission::Place(level));
            let mut seen = None;
            for k in 0..60 * 12 {
                app.update();
                let world = app.world_mut();
                if let Some(at) = world.query::<(&foes::Foe, &Transform)>().iter(world).find(|f| f.0.notice >= 1.0).map(|f| f.1.translation) {
                    seen = seen.or(Some((k as f32 / 60.0, at)));
                }
            }
            let world = app.world_mut();
            let (player, at) = world.query::<(&player::Player, &Transform)>().single(world).unwrap();
            println!("level {level}: seen {seen:?} from {}, {} left", at.translation, player.health);
            assert!(seen.is_none() && player.health == 100.0, "level {level}: seen after {seen:?}, {} left", player.health);
        }
    }

    #[test]
    fn a_shot_foe_falls_and_stays_whole() {
        let mut app = yard();
        run(&mut app, 0.5);
        let world = app.world_mut();
        let (foe, at) = world.query_filtered::<(Entity, &Transform), With<foes::Foe>>().iter(world).map(|(e, t)| (e, t.translation)).next().unwrap();
        world.write_message(harm::Hurt { body: foe, part: foe, amount: 500.0, push: Vec3::Z * 6.0, at, by: None, how: harm::How::Bullet });
        for k in 0..6 {
            run(&mut app, 0.5);
            let world = app.world_mut();
            let high = world.query_filtered::<(&Mass, &Transform), Without<props::Kind>>().iter(world).map(|(_, at)| at.translation.y).fold(0.0, f32::max);
            let fast = world.query_filtered::<(&Mass, &LinearVelocity), Without<props::Kind>>().iter(world).map(|(_, v)| v.length()).fold(0.0, f32::max);
            println!("{:.1} s: up to {high:.2} m, {fast:.2} m/s", (k + 1) as f32 / 2.0);
            // Down, not up; and then they lie still.
            assert!(high < if k == 0 { 1.9 } else { 1.2 }, "{high} m up after {k}");
            assert!(k < 5 || fast < 0.5, "still {fast} m/s");
        }
        let world = app.world_mut();
        assert!(world.get_entity(foe).is_err());
        let limbs: Vec<Transform> = world.query_filtered::<(&Mass, &Transform), Without<props::Kind>>().iter(world).map(|(_, at)| *at).collect();
        assert_eq!(limbs.len(), 11, "ten limbs and a gun");
        for at in &limbs {
            assert!(at.translation.is_finite() && at.translation.y > -0.2 && at.translation.y < 1.0, "a limb at {}", at.translation);
        }
        // Nothing has come off: from the middle nobody is longer than that.
        let chest = limbs[0].translation;
        assert!(limbs[..10].iter().all(|at| at.translation.distance(chest) < 1.3), "{limbs:?}");
        for (joint, one, two) in world.query::<&RevoluteJoint>().iter(world).map(|j| (j, j.body1, j.body2)).collect::<Vec<_>>().iter().map(|j| (j.0.clone(), j.1, j.2)) {
            let (a, b) = (world.get::<Transform>(one).unwrap(), world.get::<Transform>(two).unwrap());
            let gap = a.transform_point(joint.local_anchor1().unwrap()).distance(b.translation);
            assert!(gap < 0.05, "{gap} m between the bones of a joint");
            let bend = ((a.rotation * joint.local_basis1().unwrap()).inverse() * (b.rotation * joint.local_basis2().unwrap())).to_euler(EulerRot::XYZ);
            let limit = joint.angle_limit.unwrap();
            assert!(bend.1.abs() < 0.5 && bend.2.abs() < 0.5, "a joint turned the wrong way: {bend:?}");
            assert!(bend.0 > limit.min - 0.3 && bend.0 < limit.max + 0.3, "bent by {} of {limit:?}", bend.0);
        }
    }
}
