//! What is written over the picture: crosshair, rounds, health, hints,
//! the scope, what is to be done and where. The menu is in `menu`.

use bevy::prelude::*;

use crate::{
    controls::{Act, Device},
    foes::{Fallen, Foe},
    guns::{Arsenal, Doing, LIFTER},
    harm::Hurt,
    lift::Lifter,
    mission::{Mission, Offer, Place},
    player::Player,
    props::{Fuse, Kind},
    textures::{fbm, tiling},
    tuning::Tuning,
    yard::Chosen,
};

#[derive(Component, Clone, Copy, PartialEq)]
enum Piece {
    Health,
    /// How many are in the gun, and what else there is.
    Loaded,
    Rounds,
    Hint,
    Shelf,
    Note,
}

/// What is left of health, and of armour: a bar.
#[derive(Component)]
struct Bar(bool);

/// The crosshair's four strokes, by which way they lie.
#[derive(Component)]
struct Stroke(Vec2);

/// Four strokes that say one has hit.
#[derive(Component)]
struct Mark;

#[derive(Component)]
struct Red;

/// Blood at the edges of what one sees.
#[derive(Component)]
struct Rim;

/// Which side the last hit came from, on a ring round the middle.
#[derive(Component)]
struct From;

#[derive(Component)]
struct Arc;

/// Where a grenade lies that is about to go up.
#[derive(Component)]
struct Danger;

#[derive(Component)]
struct Scope;

/// Shows where the next thing to do is.
#[derive(Component)]
struct Pointer;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build).add_systems(Update, (fit, write, cross, cover, (point, warn, sides).after(crate::player::Looking)));
    }
}

fn build(mut commands: Commands, mut fonts: ResMut<Assets<Font>>, mut images: ResMut<Assets<Image>>) {
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(epaint_default_fonts::HACK_REGULAR.to_vec()));
    let full = || Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let font = |size: f32| TextFont { font_size: FontSize::Px(size), ..default() };
    commands.spawn((Red, full(), BackgroundColor(Color::NONE)));
    let rim = images.add(tiling(256, true, |x, y| {
        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / 128.0 - 1.0;
        let wet = fbm(p.x * 4.0 + 9.0, p.y * 4.0 + 9.0, 0, 4, 301) - 0.5;
        let edge = (p.abs().max_element() * 0.55 + p.length() * 0.45 - 0.52 + wet * 0.30) * 2.0;
        [0.30, 0.0, 0.005, edge.clamp(0.0, 1.0).powf(1.4)]
    }));
    commands.spawn((Rim, full(), ImageNode { image: rim, color: Color::NONE, image_mode: NodeImageMode::Stretch, ..default() }));
    commands.spawn(full()).with_children(|c| {
        c.spawn((From, UiTransform::default(), Node { position_type: PositionType::Absolute, width: px(0), height: px(0), ..default() })).with_children(|c| {
            // An arc, as good as three strokes make one.
            for (turn, wide) in [(-0.26f32, 46.0), (0.0, 52.0), (0.26, 46.0)] {
                let (sin, cos) = turn.sin_cos();
                let place = UiTransform { rotation: Rot2::radians(turn), ..default() };
                c.spawn((Arc, place, Node { position_type: PositionType::Absolute, left: px(sin * 190.0 - wide / 2.0), top: px(-cos * 190.0 - 3.0), width: px(wide), height: px(6), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::NONE)));
            }
        });
    });
    // The scope: a ring so thick that it fills the screen around the hole.
    commands.spawn((Scope, Visibility::Hidden, Node { overflow: Overflow::clip(), ..full() })).with_children(|c| {
        let node = |w: Val, h: Val| Node { position_type: PositionType::Absolute, width: w, height: h, ..default() };
        c.spawn((Node { flex_shrink: 0.0, width: px(3600), height: px(3600), border: UiRect::all(px(1480)), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(Color::BLACK)));
        c.spawn((node(px(640), px(1.5)), BackgroundColor(Color::BLACK)));
        c.spawn((node(px(1.5), px(640)), BackgroundColor(Color::BLACK)));
    });
    commands.spawn(full()).with_children(|c| {
        for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let (w, h) = if way.x != 0.0 { (9.0, 2.0) } else { (2.0, 9.0) };
            c.spawn((Stroke(way), Node { position_type: PositionType::Absolute, width: px(w), height: px(h), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85))));
        }
        for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let place = UiTransform { translation: Val2::px(x * 11.0, y * 11.0), rotation: Rot2::radians(std::f32::consts::FRAC_PI_4 * x * y), ..default() };
            c.spawn((Mark, place, Node { position_type: PositionType::Absolute, width: px(11.0), height: px(2.0), ..default() }, BackgroundColor(Color::NONE)));
        }
    });
    let corner = |piece: Piece, node: Node, size: f32| (piece, Text::default(), font(size), TextColor(Color::srgba(1.0, 1.0, 1.0, 0.9)), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) }, Node { position_type: PositionType::Absolute, ..node });
    commands.spawn(corner(Piece::Health, Node { left: px(24), bottom: px(36), ..default() }, 30.0));
    for (armour, bottom, high) in [(false, 26.0, 5.0), (true, 19.0, 3.0)] {
        let color = if armour { Color::srgba(0.45, 0.68, 0.95, 0.9) } else { Color::srgba(1.0, 1.0, 1.0, 0.9) };
        let back = if armour { Color::NONE } else { Color::srgba(0.0, 0.0, 0.0, 0.40) };
        commands
            .spawn((Node { position_type: PositionType::Absolute, left: px(24), bottom: px(bottom), width: px(170), height: px(high), ..default() }, BackgroundColor(back)))
            .with_child((Bar(armour), Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(color)));
    }
    commands.spawn(corner(Piece::Loaded, Node { right: px(24), bottom: px(36), ..default() }, 30.0));
    commands.spawn(corner(Piece::Rounds, Node { right: px(24), bottom: px(18), ..default() }, 13.0));
    commands.spawn(corner(Piece::Shelf, Node { left: px(24), top: px(18), ..default() }, 15.0));
    commands.spawn(full()).with_child(corner(Piece::Hint, Node { top: percent(62), ..default() }, 17.0));
    commands.spawn(full()).with_child(corner(Piece::Note, Node { top: percent(24), ..default() }, 20.0));
    commands.spawn((Danger, Text::default(), font(17.0), TextColor(Color::srgba(1.0, 0.32, 0.20, 0.95)), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.8) }, Visibility::Hidden, Node { position_type: PositionType::Absolute, ..default() }));
    commands.spawn((Pointer, Text::default(), font(15.0), TextColor(Color::srgba(1.0, 0.85, 0.35, 0.9)), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) }, Visibility::Hidden, Node { position_type: PositionType::Absolute, ..default() }));
}

/// All that is written over the picture, the menu too, is as large as the
/// window has room for: for a full screen seen from the sofa, or a small one.
/// Whatever is placed by the window's size has to be divided by it.
fn fit(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let fits = (window.width() / 1280.0).min(window.height() / 720.0);
    // In steps, or every size has letters of its own.
    let fits = ((fits * 20.0).round() / 20.0).clamp(0.4, 4.0);
    if scale.0 != fits {
        scale.0 = fits;
    }
}

fn write(player: Single<(&Player, &Arsenal, &Lifter)>, device: Res<Device>, tuning: Res<Tuning>, chosen: Res<Chosen>, place: Res<Place>, mission: Res<Mission>, time: Res<Time<Virtual>>, kinds: Query<&Kind>, mut texts: Query<(&Piece, &mut Text)>) {
    let (player, arsenal, lifter) = *player;
    for (piece, mut text) in &mut texts {
        let new = match piece {
            Piece::Health => format!("{:.0}", player.health.max(0.0).ceil()),
            Piece::Loaded => arsenal.spec(&tuning).map_or(String::new(), |gun| format!("{} / {}", arsenal.loaded[arsenal.held], arsenal.reserve[arsenal.held].unwrap_or(gun.magazine))),
            Piece::Rounds => match arsenal.spec(&tuning) {
                Some(gun) => {
                    let grenades = arsenal.grenades.filter(|g| *g > 0).map_or(String::new(), |g| format!("   grenades {g}"));
                    format!("{}{grenades}", gun.name)
                }
                None => "Lifter".into(),
            },
            Piece::Note => if mission.note.1 > 0.0 { mission.note.0.clone() } else { String::new() },
            Piece::Shelf if place.0 != 0 => {
                let what = mission.step().map_or("", |s| s.0);
                let left = if mission.left > 1 && mission.step().is_some_and(|s| s.1 != crate::mission::EXIT) { format!("  ({} left)", mission.left) } else { String::new() };
                format!("{what}{left}{}", if time.relative_speed() < 0.99 { "\nslow motion" } else { "" })
            }
            Piece::Shelf => format!("put down: {}{}", chosen.name(), if time.relative_speed() < 0.99 { "\nslow motion" } else { "" }),
            Piece::Hint => {
                let name = |e| kinds.get(e).map_or("it", |k| k.name());
                if player.dead.is_some() {
                    "down".into()
                } else if let Some(Offer::Press(what)) = mission.offer {
                    format!("{}: {what}", device.button(Act::Grab))
                } else if let Some(Offer::Locked(flag)) = mission.offer {
                    if flag.ends_with("key") { format!("needs the {flag}") } else { "locked, for now".into() }
                } else if lifter.carries().is_some() {
                    format!("{}: throw    {}: put down", device.button(Act::Fire), device.button(Act::Grab))
                } else if let Some(e) = lifter.reaching {
                    format!("{}: take {}", device.button(Act::Grab), name(e))
                } else if arsenal.held == LIFTER {
                    format!("{}: pull and hold    {}: throw", device.button(Act::Aim), device.button(Act::Fire))
                } else if arsenal.loaded[arsenal.held] == 0 && arsenal.reserve[arsenal.held] == Some(0) {
                    "no rounds left: take another gun".into()
                } else if arsenal.loaded[arsenal.held] == 0 && !matches!(arsenal.doing, Doing::Reload(..)) {
                    format!("{}: reload", device.button(Act::Reload))
                } else {
                    String::new()
                }
            }
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

fn cross(
    time: Res<Time>,
    scale: Res<UiScale>,
    window: Single<&Window>,
    camera: Single<&Projection, With<Camera3d>>,
    player: Single<(Entity, &Player, &Arsenal, &Lifter)>,
    tuning: Res<Tuning>,
    foes: Query<(), With<Foe>>,
    mut hurts: MessageReader<Hurt>,
    mut strokes: Query<(&Stroke, &mut UiTransform, &mut BackgroundColor)>,
    mut marks: Query<&mut BackgroundColor, (With<Mark>, Without<Stroke>)>,
    mut fallen: MessageReader<Fallen>,
    mut fresh: Local<(f32, f32, Vec<Entity>)>,
) {
    let (me, player, arsenal, lifter) = *player;
    let (hit, kill, mine) = &mut *fresh;
    // White for a hit, red and for longer for the last one.
    for hurt in hurts.read().filter(|h| h.by == Some(me)) {
        if foes.contains(hurt.body) || mine.contains(&hurt.body) {
            *hit = 1.0;
        }
        if mine.last() != Some(&hurt.body) {
            mine.push(hurt.body);
        }
    }
    if fallen.read().any(|f| mine.contains(&f.foe)) {
        *kill = 1.0;
        mine.clear();
    }
    let surplus = mine.len().saturating_sub(16);
    mine.drain(..surplus);
    *hit = (*hit - time.delta_secs() * 4.0).max(0.0);
    *kill = (*kill - time.delta_secs() * 1.6).max(0.0);
    for mut mark in &mut marks {
        mark.0 = if *kill > 0.0 { Color::srgba(1.0, 0.16, 0.08, kill.sqrt()) } else { Color::srgba(1.0, 1.0, 1.0, *hit) };
    }
    let fov = if let Projection::Perspective(p) = *camera { p.fov } else { 1.0 };
    let gap = arsenal.scatter.to_radians() / fov * window.height() / scale.0 + 8.0;
    // Sights at the eye need no crosshair.
    let shown = if player.dead.is_some() || lifter.carries().is_some() { 0.0 } else { 0.85 * (1.0 - arsenal.aimed * 1.4).max(0.0) };
    let shown = if arsenal.spec(&tuning).is_none() { 0.85 } else { shown };
    for (stroke, mut place, mut color) in &mut strokes {
        place.translation = Val2::px(stroke.0.x * gap, stroke.0.y * gap);
        color.0 = Color::srgba(1.0, 1.0, 1.0, shown);
    }
}

fn cover(time: Res<Time>, tuning: Res<Tuning>, player: Single<(&Player, &Arsenal)>, mut rim: Single<&mut ImageNode, With<Rim>>, mut red: Single<&mut BackgroundColor, (With<Red>, Without<Bar>)>, mut bars: Query<(&Bar, &mut Node, &mut BackgroundColor), Without<Red>>, mut scope: Single<&mut Visibility, With<Scope>>) {
    let (player, arsenal) = *player;
    let hurt = player.hit_from.1.powi(2) * 0.16;
    // The worse it is, the further in, and in time with the heart.
    let bad = (1.0 - player.health / 70.0).clamp(0.0, 1.0);
    let beat = (time.elapsed_secs() * 7.0).sin().max(0.0).powi(3) * 0.18 * bad;
    rim.color = Color::srgba(1.0, 1.0, 1.0, (bad * 0.75 + beat + player.hit_from.1 * 0.45).min(1.0));
    red.0 = match player.dead {
        Some(t) => Color::srgba(0.05, 0.0, 0.0, (t / 2.5).min(1.0)),
        None => Color::srgba(0.5, 0.0, 0.0, hurt),
    };
    for (bar, mut node, mut color) in &mut bars {
        let left = if bar.0 { player.armour } else { player.health }.clamp(0.0, 100.0);
        node.width = percent(left);
        if !bar.0 {
            color.0 = if left > 35.0 { Color::srgba(1.0, 1.0, 1.0, 0.9) } else { Color::srgba(0.95, 0.25, 0.15, 0.95) };
        }
    }
    let show = |b: bool| if b { Visibility::Inherited } else { Visibility::Hidden };
    scope.set_if_neq(show(arsenal.scoped(&tuning)));
}

/// The side a hit came from: up is before one.
fn sides(player: Single<&Player>, camera: Single<&Transform, With<Camera3d>>, mut from: Single<&mut UiTransform, With<From>>, mut arcs: Query<&mut BackgroundColor, With<Arc>>) {
    let (at, fresh) = player.hit_from;
    for mut color in &mut arcs {
        color.0 = Color::srgba(1.0, 0.18, 0.10, if player.dead.is_some() { 0.0 } else { (fresh * 1.4).min(0.85) });
    }
    let to = (at - camera.translation).with_y(0.0);
    let ahead = (camera.rotation * Vec3::NEG_Z).with_y(0.0);
    from.rotation = Rot2::radians(ahead.x.mul_add(to.z, -ahead.z * to.x).atan2(ahead.dot(to)));
}

/// Tells of a grenade close by, and which way it lies.
fn warn(window: Single<&Window>, scale: Res<UiScale>, player: Single<Entity, With<Player>>, camera: Single<&Transform, With<Camera3d>>, fuses: Query<(&Fuse, &Transform, &Kind), Without<Camera3d>>, danger: Single<(&mut Node, &mut Text, &mut Visibility), With<Danger>>) {
    let (mut node, mut text, mut shown) = danger.into_inner();
    let near = fuses
        .iter()
        .filter(|(f, _, kind)| **kind == Kind::Grenade && f.left < 2.4)
        .map(|(f, at, _)| (f.by == Some(*player), at.translation - camera.translation))
        // One's own only when it comes back.
        .filter(|(own, to)| to.length() < if *own { 4.0 } else { 9.0 })
        .map(|(_, to)| to)
        .min_by(|a, b| a.length().total_cmp(&b.length()));
    let Some(to) = near else {
        shown.set_if_neq(Visibility::Hidden);
        return;
    };
    shown.set_if_neq(Visibility::Inherited);
    let local = camera.rotation.inverse() * to;
    let way = Vec2::new(local.x, -local.z).normalize_or(Vec2::Y);
    let says = format!("● grenade {:.0} m", to.length());
    if text.0 != says {
        text.0 = says;
    }
    node.left = px(window.width() / scale.0 / 2.0 + way.x * 240.0 - 60.0);
    node.top = px(window.height() / scale.0 / 2.0 - way.y * 240.0 - 10.0);
}

/// The marker over what is to be done next; at the screen's edge if that
/// is out of sight.
fn point(mission: Res<Mission>, window: Single<&Window>, scale: Res<UiScale>, camera: Single<(&Transform, &Projection), With<Camera3d>>, pointer: Single<(&mut Node, &mut Text, &mut Visibility), With<Pointer>>) {
    let (mut node, mut text, mut shown) = pointer.into_inner();
    let (eye, projection) = *camera;
    let (Some(to), Projection::Perspective(lens)) = (mission.marker, projection) else {
        shown.set_if_neq(Visibility::Hidden);
        return;
    };
    shown.set_if_neq(Visibility::Inherited);
    let local = eye.rotation.inverse() * (to + Vec3::Y * 0.6 - eye.translation);
    let half = (lens.fov / 2.0).tan();
    let size = Vec2::new(window.width(), window.height()) / scale.0;
    // 1 is the upper edge; behind the eye it goes to the near side.
    let mut at = Vec2::new(local.x, local.y) / (local.z.abs().max(0.1) * half);
    let edge = Vec2::new(size.x / size.y - 0.22, 0.84);
    if local.z > 0.0 {
        at = Vec2::new(if local.x < 0.0 { -edge.x } else { edge.x }, at.y);
    }
    let at = at.clamp(-edge, edge);
    let far = format!("◆ {:.0} m", local.length());
    if text.0 != far {
        text.0 = far;
    }
    node.left = px(size.x / 2.0 + at.x * size.y / 2.0 - 6.0);
    node.top = px(size.y / 2.0 - at.y * size.y / 2.0 - 10.0);
}
