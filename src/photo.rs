//! Taking pictures: from the pause, with nothing written over the picture
//! and no gun in the way. The camera leaves the player and flies; what is
//! taken is kept in `saves/pictures/`, or where `BUMM_PICTURES` says.

use std::path::{Path, PathBuf};

use bevy::{
    camera::visibility::VisibilitySystems,
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    controls::{Device, stick},
    player::{Eyes, Following},
    tuning::{Panel, Tuning},
    viewmodel::Hands,
};

/// While it is on, the game stands still, and neither the menu nor the
/// numbers are there.
#[derive(Resource, Default)]
pub struct Photo {
    pub on: bool,
    /// Just begun: the press that did it is not for the camera.
    fresh: bool,
    /// Frames until the words are back: they are not to be in the picture.
    wait: u32,
    /// What became of the last one.
    said: String,
    /// Where the camera flew off from.
    home: Option<Vec3>,
    folder: PathBuf,
}

impl Photo {
    pub fn begin() -> Self {
        Self { on: true, fresh: true, folder: std::env::var_os("BUMM_PICTURES").map_or("saves/pictures".into(), PathBuf::from), ..default() }
    }
}

pub fn off(photo: Option<Res<Photo>>) -> bool {
    photo.is_none_or(|p| !p.on)
}

/// From the frame without words to the one with them again: what is drawn
/// comes on the screen a little later.
const BLANK: u32 = 6;
/// How far from where it began the camera goes, m.
const LEASH: f32 = 40.0;

/// What to press.
#[derive(Component)]
struct Words;

pub struct PhotoPlugin;

impl Plugin for PhotoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Photo>()
            .add_systems(Startup, build)
            .add_systems(Update, (take, words).chain())
            .add_systems(PostUpdate, (fly.in_set(Following).before(TransformSystems::Propagate).run_if(not(off)), clear.before(VisibilitySystems::VisibilityPropagate)));
    }
}

/// The first name nothing has yet.
fn free(folder: &Path) -> PathBuf {
    (1..).map(|n| folder.join(format!("bumm-{n:03}.png"))).find(|p| !p.exists()).unwrap()
}

fn take(mut commands: Commands, mut photo: ResMut<Photo>, mut panel: ResMut<Panel>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, pads: Query<&Gamepad>) {
    if !photo.on {
        return;
    }
    panel.open = false;
    if photo.fresh {
        photo.fresh = false;
        return;
    }
    let pad = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    if photo.wait > 0 {
        photo.wait -= 1;
        if photo.wait == BLANK / 2 {
            let path = free(&photo.folder);
            photo.said = match std::fs::create_dir_all(&photo.folder) {
                Ok(()) => format!("saved as {}", path.display()),
                Err(e) => format!("could not be saved: {e}"),
            };
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
    } else if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) || mouse.just_pressed(MouseButton::Right) || pad(GamepadButton::East) || pad(GamepadButton::Start) {
        *photo = Photo::default();
    } else if keys.just_pressed(KeyCode::Enter) || mouse.just_pressed(MouseButton::Left) || pad(GamepadButton::South) {
        photo.wait = BLANK;
    }
}

/// Like walking and looking, but anywhere.
fn fly(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    tuning: Res<Tuning>,
    mut device: ResMut<Device>,
    mut eye: Single<&mut Transform, With<Eyes>>,
    mut photo: ResMut<Photo>,
) {
    let home = *photo.home.get_or_insert(eye.translation);
    let dt = time.delta_secs().min(0.1);
    let feel = &tuning.controls;
    let axis = |a: KeyCode, b: KeyCode| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
    let mut go = Vec3::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyE, KeyCode::KeyQ), axis(KeyCode::KeyS, KeyCode::KeyW));
    let arrows = Vec2::new(axis(KeyCode::ArrowRight, KeyCode::ArrowLeft), axis(KeyCode::ArrowDown, KeyCode::ArrowUp));
    let mut turn = motion.delta * 0.0022 * feel.mouse + arrows * 1.4 * feel.keys * dt;
    if motion.delta.length() > 2.0 {
        *device = Device::Mouse;
    }
    if arrows != Vec2::ZERO {
        *device = Device::Keys;
    }
    for pad in &pads {
        let at = |x: GamepadAxis, y: GamepadAxis| Vec2::new(pad.get(x).unwrap_or(0.0), pad.get(y).unwrap_or(0.0));
        let walk = stick(at(GamepadAxis::LeftStickX, GamepadAxis::LeftStickY), 1.3);
        let head = stick(at(GamepadAxis::RightStickX, GamepadAxis::RightStickY), 1.9);
        let up = pad.pressed(GamepadButton::RightTrigger) as i32 - pad.pressed(GamepadButton::LeftTrigger) as i32;
        go += Vec3::new(walk.x, up as f32, -walk.y);
        turn += Vec2::new(head.x, -head.y) * 1.8 * feel.pad * dt;
        if walk != Vec2::ZERO || head != Vec2::ZERO || pad.get_just_pressed().next().is_some() {
            *device = Device::Pad;
        }
    }
    let (yaw, pitch, _) = eye.rotation.to_euler(EulerRot::YXZ);
    eye.rotation = Quat::from_euler(EulerRot::YXZ, yaw - turn.x, (pitch - turn.y).clamp(-1.5, 1.5), 0.0);
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 9.0 } else { 3.0 };
    let step = eye.rotation * go.with_y(0.0).clamp_length_max(1.0) + Vec3::Y * go.y.clamp(-1.0, 1.0);
    let to = home + (eye.translation + step * speed * dt - home).clamp_length_max(LEASH);
    eye.translation = to.with_y(to.y.max(0.15));
}

/// Takes the numbers and the gun away, and puts them back.
fn clear(photo: Res<Photo>, mut were: Local<bool>, mut all: Query<&mut Visibility, (Or<(With<Hands>, (With<Node>, Without<ChildOf>))>, Without<Words>)>) {
    if photo.on {
        all.iter_mut().for_each(|mut v| {
            v.set_if_neq(Visibility::Hidden);
        });
    } else if *were {
        all.iter_mut().for_each(|mut v| *v = Visibility::Inherited);
    }
    *were = photo.on;
}

fn build(mut commands: Commands) {
    let node = Node { position_type: PositionType::Absolute, bottom: px(16), width: percent(100), justify_content: JustifyContent::Center, ..default() };
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.8) };
    commands.spawn((Words, node, GlobalZIndex(20), Visibility::Hidden)).with_child((Text::default(), TextFont { font_size: FontSize::Px(16.0), ..default() }, TextLayout::justify(Justify::Center), shadow));
}

fn words(photo: Res<Photo>, device: Res<Device>, words: Single<(&mut Visibility, &Children), With<Words>>, mut texts: Query<&mut Text>) {
    let (mut shown, children) = words.into_inner();
    let on = photo.on && photo.wait == 0;
    shown.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    let Some(mut text) = children.first().and_then(|c| texts.get_mut(*c).ok()) else { return };
    let keys = match *device {
        Device::Mouse => "W A S D, Q, E: fly    Shift: faster    mouse: look    left button: take it    right button: back",
        Device::Keys => "W A S D, Q, E: fly    Shift: faster    arrows: look    Enter: take it    Esc: back",
        Device::Pad => "left stick, LB, RB: fly    right stick: look    A: take it    B: back",
    };
    let new = format!("{}\n{keys}", photo.said);
    if on && text.0 != new {
        text.0 = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_picture_takes_the_place_of_another() {
        let folder = std::env::temp_dir().join(format!("bumm-photo-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=3 {
            let path = free(&folder);
            assert!(path.ends_with(format!("bumm-{n:03}.png")));
            std::fs::write(path, "").unwrap();
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_picture_is_taken_without_words_and_the_gun_comes_back() {
        let folder = std::env::temp_dir().join(format!("bumm-photo-taken-{}", std::process::id()));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(Photo { folder: folder.clone(), ..Photo::begin() }).init_resource::<Panel>().init_resource::<Device>().init_resource::<ButtonInput<KeyCode>>().init_resource::<ButtonInput<MouseButton>>();
        app.add_systems(Startup, build).add_systems(Update, (take, words, clear).chain());
        let gun = app.world_mut().spawn((Hands, Visibility::Inherited)).id();
        let seen = |app: &mut App| *app.world_mut().query_filtered::<&Visibility, With<Words>>().single(app.world()).unwrap() == Visibility::Inherited;
        let press = |app: &mut App, key: KeyCode| {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        };
        // The key that began it does nothing more.
        press(&mut app, KeyCode::KeyP);
        assert!(app.world().resource::<Photo>().on && seen(&mut app));
        assert_eq!(*app.world().get::<Visibility>(gun).unwrap(), Visibility::Hidden);
        press(&mut app, KeyCode::Enter);
        let mut taken = 0;
        for _ in 0..BLANK {
            assert!(!seen(&mut app));
            app.update();
            taken = app.world_mut().query::<&Screenshot>().iter(app.world()).count();
        }
        assert!(taken == 1 && seen(&mut app));
        press(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<Photo>().on && !seen(&mut app));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(*app.world().get::<Visibility>(gun).unwrap(), Visibility::Inherited);
    }
}
