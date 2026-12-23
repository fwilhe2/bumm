//! What flies about for a moment: flashes, tracers, dust, blood, fire,
//! bullet holes and empty cases. And the gamepad's rumble.

use std::{collections::VecDeque, time::Duration};

use avian3d::prelude::*;
use bevy::{
    input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
    light::NotShadowCaster,
    prelude::*,
};

use crate::{
    ballistics::{Bullets, Impact, Struck},
    controls::Device,
    guns::{Fired, SHOTGUN},
    harm::{Blast, Hurt, Layer, Solid, Surface},
    lift::Lifter,
    look::{Drawn, Finish, Model},
    player::{Eyes, Player},
    props::{Broke, Fades, Fuse, Jet},
    shapes::{Shape, between, srgb},
    sound::{Play, Sound},
    tools::Dice,
    tuning::Tuning,
    viewmodel::Muzzle,
};

/// An empty case leaves the gun.
#[derive(Message, Clone, Copy, Debug)]
pub struct Eject {
    pub gun: usize,
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
}

#[derive(Clone, Copy)]
enum Stuff {
    Dust,
    Smoke,
    Blood,
    Fire,
    Spark,
}

#[derive(Component)]
struct Puff {
    velocity: Vec3,
    age: f32,
    life: f32,
    size: (f32, f32),
    fall: f32,
}

#[derive(Component)]
struct Streak;

#[derive(Component)]
struct Flash(f32);

#[derive(Resource)]
struct Kit {
    card: Handle<Mesh>,
    hole: Handle<Mesh>,
    streak: Handle<Mesh>,
    stuff: [Handle<StandardMaterial>; 5],
    dark: Handle<StandardMaterial>,
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Eject>()
            .add_systems(Startup, prepare)
            .add_systems(Update, (shots, impacts, blasts, burning, cases, rumble))
            .add_systems(PostUpdate, (drift, streaks, flashes).before(bevy::transform::TransformSystems::Propagate));
    }
}

fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let soft = images.add(crate::textures::tiling(64, true, |x, y| {
        let r = (Vec2::new(x as f32, y as f32) - 31.5).length() / 31.5;
        [1.0, 1.0, 1.0, (1.0 - r).clamp(0.0, 1.0).powf(1.4)]
    }));
    let mut look = |color: LinearRgba, add: bool| {
        materials.add(StandardMaterial { base_color: color.into(), base_color_texture: Some(soft.clone()), unlit: true, alpha_mode: if add { AlphaMode::Add } else { AlphaMode::Blend }, cull_mode: None, ..default() })
    };
    let stuff = [
        look(LinearRgba::new(0.42, 0.38, 0.32, 0.5), false),
        look(LinearRgba::new(0.10, 0.10, 0.10, 0.45), false),
        look(LinearRgba::new(0.22, 0.008, 0.008, 0.9), false),
        look(LinearRgba::new(9.0, 3.2, 0.7, 0.8), true),
        look(LinearRgba::new(14.0, 8.0, 3.0, 1.0), true),
    ];
    let dark = look(LinearRgba::new(0.012, 0.011, 0.010, 1.0), false);
    let mut bar = Shape::default();
    bar.cuboid(Transform::IDENTITY, Vec3::ONE, Vec3::ONE);
    let streak = meshes.add(bar.mesh());
    let glow = materials.add(StandardMaterial { base_color: LinearRgba::new(12.0, 7.0, 2.5, 1.0).into(), unlit: true, ..default() });
    for _ in 0..24 {
        commands.spawn((Streak, Mesh3d(streak.clone()), MeshMaterial3d(glow.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
    commands.insert_resource(Kit { card: meshes.add(Rectangle::new(1.0, 1.0)), hole: meshes.add(Rectangle::new(1.0, 1.0)), streak, stuff, dark });
}

impl Kit {
    fn puff(&self, commands: &mut Commands, stuff: Stuff, at: Vec3, velocity: Vec3, size: (f32, f32), life: f32) {
        let fall = match stuff {
            Stuff::Blood | Stuff::Spark => 9.0,
            Stuff::Fire | Stuff::Smoke => -1.2,
            Stuff::Dust => 0.6,
        };
        commands.spawn((Puff { velocity, age: 0.0, life, size, fall }, Mesh3d(self.card.clone()), MeshMaterial3d(self.stuff[stuff as usize].clone()), Transform::from_translation(at).with_scale(Vec3::splat(size.0)), NotShadowCaster));
    }

    fn flash(&self, commands: &mut Commands, at: Vec3, power: f32, last: f32) {
        commands.spawn((Flash(last), PointLight { color: Color::srgb(1.0, 0.72, 0.38), intensity: power, range: 30.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at)));
    }
}

fn shots(mut commands: Commands, kit: Res<Kit>, muzzle: Res<Muzzle>, players: Query<(), With<Player>>, mut fired: MessageReader<Fired>, mut dice: Local<Dice>) {
    for shot in fired.read() {
        let mine = players.contains(shot.by);
        let (at, size) = if mine { (muzzle.0.translation + shot.dir * 0.03, 0.11) } else { (shot.from, 0.4) };
        kit.puff(&mut commands, Stuff::Spark, at, shot.dir * 0.5, (size, size * 1.6), 0.045);
        kit.puff(&mut commands, Stuff::Smoke, at + shot.dir * 0.1, shot.dir * 1.6 + dice.ball() * 0.2, (size * 0.4, size * 2.5), 0.5);
        kit.flash(&mut commands, at + shot.dir * 0.2, 60_000.0, 0.05);
    }
}

fn impacts(mut commands: Commands, kit: Res<Kit>, places: Query<&GlobalTransform>, mut impacts: MessageReader<Impact>, mut plays: MessageWriter<Play>, mut holes: Local<VecDeque<Entity>>, mut dice: Local<Dice>) {
    for hit in impacts.read() {
        let out = hit.normal;
        if hit.kind != Struck::Exit {
            plays.write(Play::at(Sound::Strike(hit.surface), hit.at).gain(0.9).pitch(0.9 + 0.2 * dice.unit()));
        }
        let (stuff, n) = match hit.surface {
            Surface::Flesh | Surface::Fruit => (Stuff::Blood, 6),
            Surface::Steel => (Stuff::Spark, 6),
            _ => (Stuff::Dust, 5),
        };
        for _ in 0..n {
            let velocity = (out + dice.ball() * 0.8) * (1.0 + 3.0 * dice.unit());
            let (size, life) = match stuff {
                Stuff::Spark => ((0.03, 0.01), 0.25),
                Stuff::Blood => ((0.05, 0.12), 0.35),
                _ => ((0.05, 0.38), 0.6),
            };
            kit.puff(&mut commands, stuff, hit.at + out * 0.02, velocity, size, life);
        }
        if hit.surface == Surface::Flesh || hit.kind == Struck::Glance {
            continue;
        }
        let Ok(on) = places.get(hit.on) else { continue };
        let place = Transform::from_translation(hit.at + out * 0.004).looking_to(-out, if out.y.abs() > 0.9 { Vec3::X } else { Vec3::Y });
        let local = GlobalTransform::from(place).reparented_to(on);
        let hole = commands.spawn((Mesh3d(kit.hole.clone()), MeshMaterial3d(kit.dark.clone()), local.with_scale(Vec3::splat(0.055)), NotShadowCaster, ChildOf(hit.on))).id();
        holes.push_back(hole);
        if holes.len() > 160
            && let Some(old) = holes.pop_front()
        {
            commands.entity(old).try_despawn();
        }
    }
}

fn blasts(mut commands: Commands, kit: Res<Kit>, mut blasts: MessageReader<Blast>, mut broke: MessageReader<Broke>, mut eyes: Query<(&mut Eyes, &GlobalTransform)>, mut dice: Local<Dice>) {
    for blast in blasts.read() {
        let s = blast.strength.cbrt();
        for _ in 0..26 {
            let dir = (dice.ball() + Vec3::Y * 0.4) * s;
            kit.puff(&mut commands, Stuff::Fire, blast.at + dir * 0.4, dir * 6.0, (0.6 * s, 2.0 * s), 0.25 + 0.3 * dice.unit());
            kit.puff(&mut commands, Stuff::Smoke, blast.at + dir * 0.6, dir * 2.5, (1.0 * s, 3.8 * s), 1.4 + 1.4 * dice.unit());
            kit.puff(&mut commands, Stuff::Spark, blast.at, dir * 16.0, (0.09, 0.02), 0.7 * dice.unit());
        }
        kit.flash(&mut commands, blast.at + Vec3::Y * 0.5, 2_500_000.0 * s, 0.22);
        for (mut eyes, at) in &mut eyes {
            eyes.shake = (eyes.shake + 1.2 * s / (1.0 + at.translation().distance(blast.at) / 6.0)).min(1.0);
        }
    }
    for b in broke.read() {
        for _ in 0..8 {
            let stuff = if b.surface == Surface::Fruit { Stuff::Blood } else { Stuff::Dust };
            kit.puff(&mut commands, stuff, b.at + dice.ball() * b.size * 0.5, dice.ball() * 2.5, (0.10, 0.15 + b.size * 0.8), 0.6);
        }
    }
}

fn burning(mut commands: Commands, time: Res<Time>, kit: Res<Kit>, fuses: Query<(&Fuse, &GlobalTransform)>, jets: Query<(&Jet, &GlobalTransform)>, lifters: Query<&Lifter>, muzzle: Res<Muzzle>, mut due: Local<f32>, mut dice: Local<Dice>) {
    *due += time.delta_secs();
    if *due < 0.03 {
        return;
    }
    *due = 0.0;
    for (_, at) in fuses.iter().filter(|(f, _)| f.burns) {
        let from = at.translation() + Vec3::Y * 0.4 + dice.ball() * 0.2;
        kit.puff(&mut commands, Stuff::Fire, from, Vec3::Y * 1.8 + dice.ball() * 0.4, (0.35, 0.10), 0.45);
        kit.puff(&mut commands, Stuff::Smoke, from + Vec3::Y * 0.6, Vec3::Y * 1.5, (0.2, 0.9), 1.0);
    }
    for (jet, at) in &jets {
        let out = at.rotation() * jet.out;
        kit.puff(&mut commands, Stuff::Fire, at.transform_point(jet.at), out * 7.0 + dice.ball(), (0.08, 0.35), 0.18);
    }
    for end in lifters.iter().filter_map(|l| l.beam) {
        let t = dice.unit();
        kit.puff(&mut commands, Stuff::Spark, muzzle.0.translation.lerp(end, t), dice.ball() * 0.3, (0.015 + 0.05 * t, 0.01), 0.10);
    }
}

fn cases(mut commands: Commands, mut ejects: MessageReader<Eject>, mut brass: Local<Option<[Drawn; 2]>>, mut dice: Local<Dice>) {
    let brass = brass.get_or_insert_with(|| {
        let mut case = Shape::default();
        case.round(Transform::from_xyz(0.0, -0.02, 0.0), 0.0055, 0.0045, 0.04, 8, srgb(0.85, 0.65, 0.3));
        let mut shell = Shape::default();
        shell.round(Transform::from_xyz(0.0, -0.03, 0.0), 0.010, 0.010, 0.06, 10, srgb(0.7, 0.08, 0.06));
        [Drawn::new(Model::one(Finish::Brass, case)), Drawn::new(Model::one(Finish::Polymer, shell))]
    });
    for e in ejects.read() {
        commands.spawn((
            (brass[(e.gun == SHOTGUN) as usize].clone(), Transform::from_translation(e.at).with_rotation(e.turn * Quat::from_rotation_x(1.57)), Visibility::default(), Fades(8.0)),
            (RigidBody::Dynamic, Collider::capsule(0.006, 0.03), Mass(0.03), Layer::debris(), LinearVelocity(e.velocity), AngularVelocity(dice.ball() * 25.0), Friction::new(0.5), Restitution::new(0.4), Solid::of(Surface::Steel)),
        ));
    }
}

fn drift(mut commands: Commands, time: Res<Time>, eyes: Query<&Transform, (With<Eyes>, Without<Puff>)>, mut puffs: Query<(Entity, &mut Puff, &mut Transform)>) {
    let dt = time.delta_secs();
    let Some(eye) = eyes.iter().next() else { return };
    for (entity, mut p, mut at) in &mut puffs {
        p.age += dt;
        let t = p.age / p.life;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let fall = p.fall;
        p.velocity.y -= fall * dt;
        p.velocity *= (-1.8 * dt).exp();
        at.translation += p.velocity * dt;
        at.rotation = eye.rotation;
        // Grows, then shrinks away in its last third.
        at.scale = Vec3::splat(p.size.0.lerp(p.size.1, t.sqrt()) * ((1.0 - t) * 3.0).min(1.0));
    }
}

fn streaks(bullets: Res<Bullets>, mut streaks: Query<(&mut Transform, &mut Visibility), With<Streak>>) {
    let mut flying = bullets.0.iter().filter(|b| b.tracer && b.flown > 4.0);
    for (mut at, mut visibility) in &mut streaks {
        if let Some(b) = flying.next() {
            let tail = b.at - (b.at - b.before).clamp_length_max(4.0);
            *at = between(tail, b.at).with_scale(Vec3::new(0.014, tail.distance(b.at).max(0.01), 0.014));
            at.translation = (tail + b.at) / 2.0;
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

fn flashes(mut commands: Commands, time: Res<Time>, mut flashes: Query<(Entity, &mut Flash)>) {
    for (entity, mut flash) in &mut flashes {
        flash.0 -= time.delta_secs();
        if flash.0 < 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn rumble(
    device: Res<Device>,
    tuning: Res<Tuning>,
    pads: Query<Entity, With<Gamepad>>,
    players: Query<&Transform, With<Player>>,
    mut fired: MessageReader<Fired>,
    mut hurts: MessageReader<Hurt>,
    mut blasts: MessageReader<Blast>,
    mut requests: MessageWriter<GamepadRumbleRequest>,
) {
    let (mut strong, mut weak) = (0.0f32, 0.0f32);
    for shot in fired.read().filter(|f| players.contains(f.by)) {
        let jolt = tuning.guns.get(shot.gun).map_or(0.0, |g| g.jolt);
        strong = strong.max(0.25 + jolt * 0.12);
        weak = weak.max(0.6);
    }
    for hurt in hurts.read().filter(|h| players.contains(h.body)) {
        strong = strong.max((hurt.amount / 40.0).min(1.0));
    }
    for blast in blasts.read() {
        let far = players.iter().next().map_or(99.0, |p| p.translation.distance(blast.at));
        strong = strong.max(blast.strength / (1.0 + far / 8.0));
    }
    let much = tuning.controls.rumble;
    if *device != Device::Pad || much <= 0.0 || strong.max(weak) < 0.03 {
        return;
    }
    for gamepad in &pads {
        requests.write(GamepadRumbleRequest::Add { gamepad, duration: Duration::from_millis(110), intensity: GamepadRumbleIntensity { strong_motor: (strong * much).min(1.0), weak_motor: (weak * much).min(1.0) } });
    }
}
