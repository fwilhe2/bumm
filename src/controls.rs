//! Mouse and keys, keys alone, or a gamepad, turned into what the player
//! means to do ([`Intent`]). The simulation only knows the intent, so a
//! test or a script can play, too.
//!
//! All three work at any moment; whichever was used last ([`Device`])
//! decides what the hints on screen say and whether aiming gets help.
//! Keys alone matter on a laptop: most touchpads go dead while one types,
//! and holding W is typing.

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};

use crate::{
    loading::Curtain,
    menu::Menu,
    mission::{Mission, Place, Travel},
    photo::Photo,
    player::Player,
    tuning::{Panel, Tuning},
};

/// Held things are as they are now; pressed ones stay until a step of the
/// simulation has seen them.
#[derive(Component, Default, Debug, Clone)]
pub struct Intent {
    /// x right, y forward, up to length 1.
    pub go: Vec2,
    pub run: bool,
    pub crouch: bool,
    pub aim: bool,
    pub trigger: bool,

    pub pulled: bool,
    pub aimed: bool,
    pub jump: bool,
    pub reload: bool,
    /// Pick up, put down.
    pub grab: bool,
    pub grenade: bool,
    /// Which gun to take, or how many further on.
    pub choose: Option<usize>,
    pub cycle: i32,
}

impl Intent {
    /// Forgets what was pressed, keeps what is held.
    pub fn spend(&mut self) {
        (self.pulled, self.aimed, self.jump, self.reload, self.grab, self.grenade) = (false, false, false, false, false, false);
        self.choose = None;
        self.cycle = 0;
    }
}

/// How far the head is to turn in this frame, rad: right and down.
#[derive(Resource, Default)]
pub struct Look(pub Vec2);

/// What the player looked or fired with last.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Device {
    #[default]
    Mouse,
    Keys,
    Pad,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Fire,
    Aim,
    Grab,
    Reload,
}

impl Device {
    /// What to press for it.
    pub fn button(self, act: Act) -> &'static str {
        match (self, act) {
            (Device::Mouse, Act::Fire) => "left button",
            (Device::Mouse, Act::Aim) => "right button",
            (Device::Keys, Act::Fire) => "F",
            (Device::Keys, Act::Aim) => "Q",
            (Device::Pad, Act::Fire) => "RT",
            (Device::Pad, Act::Aim) => "LT",
            (Device::Pad, Act::Grab) => "RB",
            (Device::Pad, Act::Reload) => "X",
            (_, Act::Grab) => "E",
            (_, Act::Reload) => "R",
        }
    }
}

/// Whether the game runs; paused, it shows the menu. Escape or Start.
#[derive(Resource)]
pub struct Playing(pub bool);

/// What acts on the yard rather than on the player.
#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// Put the chosen thing where one looks.
    Place,
    /// Choose the next thing to put down.
    Next,
    SlowMotion,
    Reset,
}

pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Look>()
            .init_resource::<Device>()
            .insert_resource(Playing(crate::tools::scripted() || std::env::var_os("BUMM_LEVEL").is_some()))
            .add_systems(PreUpdate, (pause.run_if(not(any_with_component::<Curtain>).and_then(crate::editor::closed)), read, order).chain().after(bevy::input::InputSystems).after(crate::tools::press))
            .add_systems(Update, full_screen);
    }
}

pub fn pause(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    panel: Res<Panel>,
    mut time: ResMut<Time<Virtual>>,
    mut cursor: Single<(&mut CursorOptions, &Window)>,
    mut playing: ResMut<Playing>,
    place: Res<Place>,
    mission: Res<Mission>,
    mut menu: ResMut<Menu>,
    mut travels: MessageWriter<Travel>,
    mut focused: Local<bool>,
    mut since: Local<f32>,
    real: Res<Time<Real>>,
    scroll: Res<AccumulatedMouseScroll>,
    mut photo: ResMut<Photo>,
) {
    if crate::tools::scripted() {
        return;
    }
    let pad = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    let toggled = keys.just_pressed(KeyCode::Escape) || pad(GamepadButton::Start);
    // Someone going to another window comes back to a game that waited.
    let left = *focused && !cursor.1.focused;
    *focused = cursor.1.focused;
    if photo.on {
        // Its own keys, see `photo`; the game stays as it is.
        *since = 0.0;
    } else if playing.0 {
        playing.0 = !(toggled || left || mission.over);
        if !playing.0 {
            menu.chosen = if mission.over { place.next() } else { *place };
            *since = 0.0;
        }
    } else {
        *since += real.delta_secs();
        let by = (keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) || pad(GamepadButton::DPadDown)) as i32 - (keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) || pad(GamepadButton::DPadUp)) as i32;
        // The wheel too, so that a mouse alone will do.
        let by = by - if panel.open || scroll.delta.y == 0.0 { 0 } else { scroll.delta.y.signum() as i32 };
        if by != 0 {
            menu.step(by);
        }
        // Whoever was still shooting when the level ended has not chosen.
        let chosen = *since > 0.6 && (keys.just_pressed(KeyCode::Enter) || pad(GamepadButton::South) || mouse.just_pressed(MouseButton::Left));
        let begun = mission.time > 0.0 && !mission.over;
        if menu.credits {
            menu.credits = !(chosen || toggled || keys.just_pressed(KeyCode::KeyL) || pad(GamepadButton::West));
        } else if keys.just_pressed(KeyCode::KeyL) || pad(GamepadButton::West) {
            menu.credits = !panel.open;
        } else if mission.time > 0.0 && !panel.open && (keys.just_pressed(KeyCode::KeyP) || pad(GamepadButton::North)) {
            *photo = Photo::begin();
        } else if chosen {
            if menu.chosen != *place || !begun {
                travels.write(Travel(menu.chosen));
            }
            playing.0 = true;
        } else if toggled && begun {
            playing.0 = true;
        }
    }
    if playing.0 == time.is_paused() {
        if playing.0 { time.unpause() } else { time.pause() }
    }
    let locked = (playing.0 || photo.on) && !panel.open && cursor.1.focused;
    let mode = if locked { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.0.grab_mode != mode {
        cursor.0.grab_mode = mode;
        cursor.0.visible = !locked;
    }
}

/// What stays on until it is switched off again.
#[derive(Default)]
struct Kept {
    playing: bool,
    aim: bool,
    crouch: bool,
    run: bool,
    /// Down out of a run: seconds until one may be up and running again.
    slides: f32,
    /// How long the arrow keys have been turning the head, s.
    turning: f32,
}

/// A stick past its dead middle: slow near it, quick at the rim.
pub fn stick(raw: Vec2, bend: f32) -> Vec2 {
    let out = ((raw.length() - 0.18) / (0.97 - 0.18)).clamp(0.0, 1.0);
    raw.normalize_or_zero() * out.powf(bend)
}

fn read(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    playing: Res<Playing>,
    panel: Res<Panel>,
    tuning: Res<Tuning>,
    mut kept: Local<Kept>,
    mut look: ResMut<Look>,
    mut device: ResMut<Device>,
    mut players: Query<&mut Intent, With<Player>>,
) {
    look.0 = Vec2::ZERO;
    let Ok(mut intent) = players.single_mut() else { return };
    // The press that ended the pause is not meant for the gun.
    let fresh = !kept.playing && !crate::tools::scripted();
    kept.playing = playing.0;
    if !playing.0 {
        *intent = Intent::default();
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let feel = &tuning.controls;

    // Over the tuning panel the mouse is the panel's, and so are the keys
    // while a name is typed; everything else goes on, to try what a slider
    // does without closing it.
    let typing = panel.open && panel.typing;
    let key = |k: KeyCode| !typing && keys.pressed(k);
    let hit = |k: KeyCode| !typing && keys.just_pressed(k);
    let axis = |a: KeyCode, b: KeyCode| key(a) as i32 as f32 - key(b) as i32 as f32;
    let button = |b: MouseButton| !panel.open && !fresh && mouse.pressed(b);
    let click = |b: MouseButton| !panel.open && !fresh && mouse.just_pressed(b);

    let mut go = Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS)).clamp_length_max(1.0);
    let mut run = key(KeyCode::ShiftLeft);
    let mut trigger = button(MouseButton::Left);
    let mut pulled = click(MouseButton::Left);
    let mut aim = button(MouseButton::Right) || key(KeyCode::ShiftRight);
    let mut aimed = click(MouseButton::Right) || hit(KeyCode::ShiftRight);
    if !panel.open && motion.delta != Vec2::ZERO {
        look.0 = motion.delta * 0.0022 * feel.mouse;
    }
    if look.0.length() > 0.004 || trigger {
        *device = Device::Mouse;
    }

    // Keys alone: the arrows turn the head, slowly at first so that a tap
    // is a small correction.
    let arrows = Vec2::new(axis(KeyCode::ArrowRight, KeyCode::ArrowLeft), axis(KeyCode::ArrowDown, KeyCode::ArrowUp));
    kept.turning = if arrows == Vec2::ZERO { 0.0 } else { kept.turning + dt };
    if arrows != Vec2::ZERO {
        let ramp = (0.22 + kept.turning / 0.45).min(1.0);
        look.0 += arrows * Vec2::new(2.9, 1.8) * feel.keys * ramp * dt;
        *device = Device::Keys;
    }
    for k in [KeyCode::KeyF, KeyCode::Enter, KeyCode::ControlRight] {
        if !fresh && key(k) {
            trigger = true;
            pulled |= hit(k);
            *device = Device::Keys;
        }
    }
    if hit(KeyCode::KeyQ) {
        kept.aim = !kept.aim;
        aimed = true;
        *device = Device::Keys;
    }
    if hit(KeyCode::KeyC) {
        kept.crouch = !kept.crouch;
    }

    // A gamepad: any that is connected.
    for pad in &pads {
        let at = |x: GamepadAxis, y: GamepadAxis| Vec2::new(pad.get(x).unwrap_or(0.0), pad.get(y).unwrap_or(0.0));
        let walk = stick(at(GamepadAxis::LeftStickX, GamepadAxis::LeftStickY), 1.3);
        let head = stick(at(GamepadAxis::RightStickX, GamepadAxis::RightStickY), 1.9);
        go = (go + walk).clamp_length_max(1.0);
        look.0 += Vec2::new(head.x * 3.6, -head.y * 2.3) * feel.pad * dt;
        let pull = |b: GamepadButton| pad.get(b).unwrap_or(0.0) > 0.35 || pad.pressed(b);
        if pull(GamepadButton::RightTrigger2) && !fresh {
            pulled |= !intent.trigger;
            trigger = true;
        }
        if pull(GamepadButton::LeftTrigger2) {
            aimed |= !intent.aim;
            aim = true;
        }
        if pad.just_pressed(GamepadButton::LeftThumb) {
            kept.run = !kept.run;
        }
        if pad.just_pressed(GamepadButton::East) || pad.just_pressed(GamepadButton::RightThumb) {
            kept.crouch = !kept.crouch;
        }
        intent.jump |= pad.just_pressed(GamepadButton::South) && !fresh;
        intent.reload |= pad.just_pressed(GamepadButton::West);
        intent.grab |= pad.just_pressed(GamepadButton::RightTrigger);
        intent.grenade |= pad.just_pressed(GamepadButton::LeftTrigger);
        intent.cycle += (pad.just_pressed(GamepadButton::North) || pad.just_pressed(GamepadButton::DPadRight)) as i32 - pad.just_pressed(GamepadButton::DPadLeft) as i32;
        if walk != Vec2::ZERO || head != Vec2::ZERO || pad.get_just_pressed().next().is_some() {
            *device = Device::Pad;
        }
    }
    // Running stops with the stick, and nobody runs on their knees.
    kept.run &= go.length() > 0.3;
    run |= kept.run;
    kept.slides -= dt;
    let down = hit(KeyCode::KeyC) || pads.iter().any(|p| p.just_pressed(GamepadButton::East) || p.just_pressed(GamepadButton::RightThumb));
    if run && go.y > 0.3 && down {
        kept.slides = 0.85;
    }
    if intent.jump || hit(KeyCode::Space) {
        kept.slides = 0.0;
    }
    if (run && go.length() > 0.3) || intent.jump || hit(KeyCode::Space) {
        kept.crouch = false;
    }

    intent.go = go;
    intent.run = run;
    intent.crouch = kept.crouch || kept.slides > 0.0 || key(KeyCode::ControlLeft);
    intent.aim = aim || kept.aim;
    intent.trigger = trigger;
    intent.pulled |= pulled;
    intent.aimed |= aimed;
    intent.jump |= hit(KeyCode::Space);
    intent.reload |= hit(KeyCode::KeyR);
    intent.grab |= hit(KeyCode::KeyE);
    intent.grenade |= hit(KeyCode::KeyG);
    for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5].into_iter().enumerate() {
        if hit(k) {
            intent.choose = Some(i);
        }
    }
    intent.cycle += (hit(KeyCode::KeyX) || hit(KeyCode::Tab)) as i32 - hit(KeyCode::KeyZ) as i32;
    if !panel.open && scroll.delta.y != 0.0 {
        intent.cycle -= scroll.delta.y.signum() as i32;
    }
}

fn order(keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, playing: Res<Playing>, panel: Res<Panel>, mut orders: MessageWriter<Order>) {
    if !playing.0 || (panel.open && panel.typing) {
        return;
    }
    for (key, button, order) in [
        (KeyCode::KeyB, Some(GamepadButton::DPadUp), Order::Place),
        (KeyCode::KeyV, Some(GamepadButton::DPadDown), Order::Next),
        (KeyCode::KeyT, Some(GamepadButton::Select), Order::SlowMotion),
        (KeyCode::F5, None, Order::Reset),
    ] {
        if keys.just_pressed(key) || button.is_some_and(|b| pads.iter().any(|p| p.just_pressed(b))) {
            orders.write(order);
        }
    }
}

fn full_screen(keys: Res<ButtonInput<KeyCode>>, mut window: Single<&mut Window>) {
    use bevy::window::{MonitorSelection, WindowMode};
    if keys.just_pressed(KeyCode::F11) {
        window.mode = if window.mode == WindowMode::Windowed { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_rests_in_the_middle_and_reaches_the_rim() {
        assert_eq!(stick(Vec2::new(0.1, -0.1), 1.9), Vec2::ZERO);
        assert!((stick(Vec2::new(0.0, 1.0), 1.9).length() - 1.0).abs() < 1e-5);
        assert!(stick(Vec2::new(0.5, 0.0), 1.9).x < 0.25);
    }

    #[test]
    fn a_press_is_spent_and_a_hold_is_not() {
        let mut intent = Intent { trigger: true, pulled: true, choose: Some(2), cycle: 1, ..default() };
        intent.spend();
        assert!(intent.trigger && !intent.pulled && intent.choose.is_none() && intent.cycle == 0);
    }
}
