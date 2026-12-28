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
    textures::{fbm, noise, tiling},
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
    /// What stands before a muzzle.
    Star,
    /// Bits of what was hit; they fall.
    Chip,
    /// Sparks that go on glowing while they come down.
    Ember,
    /// The air that a blast pushes along.
    Ring,
    /// Dust that hangs in the air and is only seen close by.
    Mote,
}

/// How many steps a puff fades in: everything in the same step is drawn at
/// once.
const STEPS: usize = 7;

#[derive(Component)]
struct Puff {
    stuff: Stuff,
    turn: f32,
    spin: f32,
    step: usize,
    velocity: Vec3,
    age: f32,
    life: f32,
    size: (f32, f32),
    fall: f32,
}

#[derive(Component)]
struct Streak;

/// How long it still lights, of how long, s, and how bright it began.
#[derive(Component)]
struct Flash(f32, f32, f32);

#[derive(Resource)]
struct Kit {
    card: Handle<Mesh>,
    hole: Handle<Mesh>,
    streak: Handle<Mesh>,
    stuff: [[Handle<StandardMaterial>; STEPS]; 10],
    /// In steel, in wood, and in everything else; and what a blast leaves.
    holes: [Handle<StandardMaterial>; 4],
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Eject>()
            .add_systems(Startup, prepare)
            .add_systems(Update, (shots, impacts, blasts, burning, cases, motes, rumble))
            .add_systems(PostUpdate, (drift, streaks, flashes).before(bevy::transform::TransformSystems::Propagate));
    }
}

fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let round = |x: usize, y: usize, n: f32| Vec2::new(x as f32 + 0.5 - n / 2.0, y as f32 + 0.5 - n / 2.0) / (n / 2.0);
    let soft = images.add(tiling(64, true, |x, y| [1.0, 1.0, 1.0, (1.0 - round(x, y, 64.0).length()).clamp(0.0, 1.0).powf(1.4)]));
    // A billow: lumps that thin out toward the rim, lighter on top.
    let billow = images.add(tiling(128, true, |x, y| {
        let p = round(x, y, 128.0);
        // Its outline is drawn out into wisps.
        let bent = p + 0.55 * Vec2::new(noise(p.x * 2.2 + 7.0, p.y * 2.2 + 3.0, 0, 203) - 0.5, noise(p.x * 2.2 + 1.0, p.y * 2.2 + 8.0, 0, 204) - 0.5);
        let lumps = fbm(bent.x * 3.0 + 9.0, bent.y * 3.0 + 9.0, 0, 5, 201);
        let body = (lumps * 1.9 - 0.45 - bent.length() * 1.05).clamp(0.0, 1.0);
        let light = 0.72 + 0.45 * (fbm(p.x * 3.1 + 5.0, p.y * 3.1 + 5.4, 0, 3, 202) - 0.5) - 0.20 * p.y;
        [light, light, light, body.powf(0.9) * (1.0 - p.length()).clamp(0.0, 0.25) * 4.0]
    }));
    // Tongues of fire out of a hot middle.
    let star = images.add(tiling(128, true, |x, y| {
        let p = round(x, y, 128.0);
        let (r, a) = (p.length(), p.y.atan2(p.x));
        let tongue = 0.34 + 0.62 * ((a * 2.5).cos().abs().powi(7) * (0.75 + 0.25 * (a * 3.0).sin())).max(0.45 * ((a + 0.6) * 3.5).cos().abs().powi(9));
        let hot = (1.0 - r / tongue).clamp(0.0, 1.0).powf(0.8);
        [1.0, 0.55 + 0.45 * hot, 0.25 + 0.75 * hot * hot, hot]
    }));
    // Holes: black in the middle, round it what has been chipped off.
    let mut hole = |rim: Vec3, chips: f32, seed: u32| {
        let image = images.add(tiling(64, true, move |x, y| {
            let p = round(x, y, 64.0);
            let a = p.y.atan2(p.x);
            let ragged = 1.0 + chips * (noise(a.cos() * 2.4 + 9.0, a.sin() * 2.4 + 9.0, 0, seed) - 0.5) * 1.5;
            let r = p.length() / ragged;
            let black = ((0.30 - r) * 14.0).clamp(0.0, 1.0);
            let ring = ((0.66 - r) * 6.0).clamp(0.0, 1.0);
            let c = (rim * (0.75 + 0.5 * noise(p.x * 9.0 + 20.0, p.y * 9.0 + 20.0, 0, seed + 1))).lerp(Vec3::splat(0.015), black);
            let soot = (1.0 - p.length()).clamp(0.0, 1.0) * 0.45;
            let c = Vec3::splat(0.05).lerp(c, ring.max(black));
            [c.x, c.y, c.z, ring.max(black).max(soot)]
        }));
        materials.add(StandardMaterial { base_color_texture: Some(image), perceptual_roughness: 0.9, alpha_mode: AlphaMode::Blend, depth_bias: 40.0, ..default() })
    };
    let holes = [hole(Vec3::new(0.70, 0.70, 0.72), 0.15, 211), hole(Vec3::new(0.62, 0.45, 0.28), 0.7, 212), hole(Vec3::new(0.66, 0.63, 0.58), 1.0, 213)];
    let scorch = images.add(tiling(128, true, |x, y| {
        let p = round(x, y, 128.0);
        let a = p.y.atan2(p.x);
        let rays = 0.72 + 0.5 * (noise(a.cos() * 5.0 + 9.0, a.sin() * 5.0 + 9.0, 0, 215) - 0.5) + 0.35 * (fbm(p.x * 5.0 + 9.0, p.y * 5.0 + 9.0, 0, 4, 216) - 0.5);
        let c = 0.012 + 0.05 * p.length();
        [c, c * 0.92, c * 0.85, ((rays - p.length()) * 2.2).clamp(0.0, 0.88) * (1.0 - p.length()).clamp(0.0, 0.2) * 5.0]
    }));
    let scorch = materials.add(StandardMaterial { base_color_texture: Some(scorch), perceptual_roughness: 1.0, reflectance: 0.05, alpha_mode: AlphaMode::Blend, depth_bias: 30.0, ..default() });
    let [steel, wood, stone] = holes;
    let holes = [steel, wood, stone, scorch];
    let ring = images.add(tiling(128, true, |x, y| {
        let r = round(x, y, 128.0).length();
        [1.0, 1.0, 1.0, (1.0 - ((r - 0.84) / 0.13).abs()).clamp(0.0, 1.0).powi(2) * 0.8 + (r * 0.8).powi(4) * ((0.95 - r) * 8.0).clamp(0.0, 1.0) * 0.15]
    }));
    let mut look = |color: LinearRgba, texture: &Handle<Image>, add: bool| {
        std::array::from_fn(|step| {
            // The last steps are nearly nothing.
            let left = 1.0 - step as f32 / STEPS as f32;
            let color = if add { color * left } else { color.with_alpha(color.alpha * left) };
            materials.add(StandardMaterial { base_color: color.into(), base_color_texture: Some(texture.clone()), unlit: true, alpha_mode: if add { AlphaMode::Add } else { AlphaMode::Blend }, cull_mode: None, ..default() })
        })
    };
    let stuff = [
        look(LinearRgba::new(0.60, 0.52, 0.43, 0.75), &billow, false),
        look(LinearRgba::new(0.24, 0.235, 0.23, 0.65), &billow, false),
        look(LinearRgba::new(0.26, 0.010, 0.010, 0.95), &billow, false),
        look(LinearRgba::new(9.0, 3.2, 0.7, 0.8), &billow, true),
        look(LinearRgba::new(14.0, 8.0, 3.0, 1.0), &soft, true),
        look(LinearRgba::new(16.0, 9.0, 3.6, 1.0), &star, true),
        look(LinearRgba::new(0.20, 0.18, 0.15, 1.0), &soft, false),
        look(LinearRgba::new(22.0, 7.5, 1.6, 1.0), &soft, true),
        look(LinearRgba::new(0.9, 0.85, 0.75, 0.55), &ring, false),
        look(LinearRgba::new(0.55, 0.50, 0.42, 0.22), &soft, true),
    ];
    let mut bar = Shape::default();
    bar.cuboid(Transform::IDENTITY, Vec3::ONE, Vec3::ONE);
    let streak = meshes.add(bar.mesh());
    let glow = materials.add(StandardMaterial { base_color: LinearRgba::new(12.0, 7.0, 2.5, 1.0).into(), unlit: true, ..default() });
    for _ in 0..24 {
        commands.spawn((Streak, Mesh3d(streak.clone()), MeshMaterial3d(glow.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
    commands.insert_resource(Kit { card: meshes.add(Rectangle::new(1.0, 1.0)), hole: meshes.add(Rectangle::new(1.0, 1.0)), streak, stuff, holes });
}

impl Kit {
    fn puff(&self, commands: &mut Commands, stuff: Stuff, at: Vec3, velocity: Vec3, size: (f32, f32), life: f32) {
        let fall = match stuff {
            Stuff::Blood | Stuff::Spark | Stuff::Chip => 9.0,
            Stuff::Ember => 6.0,
            Stuff::Ring | Stuff::Mote => 0.0,
            Stuff::Fire | Stuff::Smoke => -1.2,
            Stuff::Dust => 0.6,
            Stuff::Star => 0.0,
        };
        // Each turned some other way, and turning on.
        let any = crate::textures::hash((at.x * 7919.0) as i32 ^ (velocity.y * 104_729.0) as i32, (at.z * 7907.0 + velocity.x * 13_007.0) as i32, 205);
        let (turn, spin) = (any * std::f32::consts::TAU, ((any * 97.0).fract() - 0.5) * 1.6);
        commands.spawn((Puff { stuff, turn, spin, step: 0, velocity, age: 0.0, life, size, fall }, Mesh3d(self.card.clone()), MeshMaterial3d(self.stuff[stuff as usize][0].clone()), Transform::from_translation(at).with_scale(Vec3::splat(size.0)), NotShadowCaster));
    }

    fn flash(&self, commands: &mut Commands, at: Vec3, power: f32, last: f32) {
        commands.spawn((Flash(last, last, power), PointLight { color: Color::srgb(1.0, 0.72, 0.38), intensity: power, range: 30.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at)));
    }
}

fn shots(mut commands: Commands, kit: Res<Kit>, muzzle: Res<Muzzle>, players: Query<(), With<Player>>, mut fired: MessageReader<Fired>, mut dice: Local<Dice>) {
    for shot in fired.read() {
        let mine = players.contains(shot.by);
        let (at, size) = if mine { (muzzle.0.translation + shot.dir * 0.03, 0.12) } else { (shot.from, 0.34) };
        let size = size * (0.8 + 0.4 * dice.unit());
        kit.puff(&mut commands, Stuff::Star, at + shot.dir * size * 0.2, shot.dir * 0.5 + dice.ball() * 0.01, (size * 1.7, size * 2.3), 0.042);
        kit.puff(&mut commands, Stuff::Spark, at, shot.dir * 0.5, (size * 0.9, size * 1.3), 0.045);
        for k in 0..3 {
            let on = k as f32 * 0.6;
            kit.puff(&mut commands, Stuff::Smoke, at + shot.dir * (0.05 + 0.1 * on), shot.dir * (0.6 + 1.5 * on) + dice.ball() * 0.25, (size * 0.6, size * (2.6 + 1.4 * on)), 0.45 + 0.4 * dice.unit());
        }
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
            _ => (Stuff::Dust, 6),
        };
        for _ in 0..n {
            let velocity = (out + dice.ball() * 0.8) * (1.0 + 3.0 * dice.unit());
            let (size, life) = match stuff {
                Stuff::Spark => ((0.03, 0.01), 0.25),
                Stuff::Blood => ((0.05, 0.12), 0.35),
                _ => ((0.10, 0.45 + 0.45 * dice.unit()), 0.5 + 0.7 * dice.unit()),
            };
            kit.puff(&mut commands, stuff, hit.at + out * 0.02, velocity, size, life);
        }
        // What breaks off flies further than the dust.
        if matches!(hit.surface, Surface::Concrete | Surface::Dirt | Surface::Wood) {
            for _ in 0..5 {
                let size = 0.012 + 0.022 * dice.unit();
                kit.puff(&mut commands, Stuff::Chip, hit.at + out * 0.03, (out + dice.ball() * 0.7) * (2.0 + 3.5 * dice.unit()), (size, size * 0.8), 0.5 + 0.5 * dice.unit());
            }
        }
        if hit.surface == Surface::Flesh || hit.kind == Struck::Glance {
            continue;
        }
        let Ok(on) = places.get(hit.on) else { continue };
        let place = Transform::from_translation(hit.at + out * 0.004).looking_to(-out, if out.y.abs() > 0.9 { Vec3::X } else { Vec3::Y });
        let local = GlobalTransform::from(place).reparented_to(on);
        let (which, wide) = match hit.surface {
            Surface::Steel => (0, 0.045),
            Surface::Wood => (1, 0.060),
            _ => (2, 0.085),
        };
        let local = local.with_rotation(local.rotation * Quat::from_rotation_z(dice.unit() * std::f32::consts::TAU));
        let hole = commands.spawn((Mesh3d(kit.hole.clone()), MeshMaterial3d(kit.holes[which].clone()), local.with_scale(Vec3::splat(wide * (0.8 + 0.5 * dice.unit()))), NotShadowCaster, ChildOf(hit.on))).id();
        holes.push_back(hole);
        if holes.len() > 160
            && let Some(old) = holes.pop_front()
        {
            commands.entity(old).try_despawn();
        }
    }
}

fn blasts(mut commands: Commands, kit: Res<Kit>, space: SpatialQuery, mut burnt: Local<VecDeque<Entity>>, mut blasts: MessageReader<Blast>, mut broke: MessageReader<Broke>, mut eyes: Query<(&mut Eyes, &GlobalTransform)>, mut dice: Local<Dice>) {
    for blast in blasts.read() {
        let s = blast.strength.cbrt();
        for _ in 0..26 {
            let dir = (dice.ball() + Vec3::Y * 0.4) * s;
            kit.puff(&mut commands, Stuff::Fire, blast.at + dir * 0.4, dir * 6.0, (0.6 * s, 2.0 * s), 0.25 + 0.3 * dice.unit());
            kit.puff(&mut commands, Stuff::Smoke, blast.at + dir * 0.6, dir * 2.5, (1.0 * s, 3.8 * s), 1.4 + 1.4 * dice.unit());
            kit.puff(&mut commands, Stuff::Spark, blast.at, dir * 16.0, (0.09, 0.02), 0.7 * dice.unit());
        }
        // Clods and embers, thrown up and out.
        for k in 0..46 {
            let dir = (dice.ball() + Vec3::Y * 0.9).normalize_or(Vec3::Y);
            let fast = 5.0 + 11.0 * dice.unit();
            if k % 3 == 0 {
                kit.puff(&mut commands, Stuff::Ember, blast.at + dir * 0.3, dir * fast * s, (0.055, 0.02), 1.0 + 1.6 * dice.unit());
            } else {
                let size = 0.03 + 0.08 * dice.unit();
                kit.puff(&mut commands, Stuff::Chip, blast.at + dir * 0.3, dir * fast * s, (size, size), 0.9 + 0.9 * dice.unit());
            }
        }
        // Dust that runs along the ground.
        for k in 0..18 {
            let out = Quat::from_rotation_y(k as f32 / 18.0 * std::f32::consts::TAU + dice.unit() * 0.3) * Vec3::X;
            kit.puff(&mut commands, Stuff::Dust, blast.at + out * 0.5 * s, out * (5.0 + 4.0 * dice.unit()) * s + Vec3::Y * 0.4, (0.5 * s, 2.6 * s), 0.9 + 0.9 * dice.unit());
        }
        // The column that stays when all is over.
        for k in 0..9 {
            let up = k as f32 / 9.0;
            kit.puff(&mut commands, Stuff::Smoke, blast.at + Vec3::Y * up * 1.2 + dice.ball() * 0.4 * s, Vec3::Y * (0.8 + 2.2 * up) + dice.ball() * 0.4, (1.1 * s, 3.4 * s), 3.0 + 2.5 * dice.unit());
        }
        kit.puff(&mut commands, Stuff::Ring, blast.at + Vec3::Y * 0.2, Vec3::ZERO, (0.6 * s, 11.0 * s), 0.24);
        kit.puff(&mut commands, Stuff::Spark, blast.at + Vec3::Y * 0.3, Vec3::ZERO, (4.5 * s, 2.0 * s), 0.09);
        kit.flash(&mut commands, blast.at + Vec3::Y * 0.5, 4_000_000.0 * s, 0.35);
        // The ground remembers.
        if let Some(hit) = space.cast_ray(blast.at + Vec3::Y * 0.2, Dir3::NEG_Y, 1.6, true, &SpatialQueryFilter::from_mask(Layer::Static)) {
            let at = blast.at + Vec3::Y * (0.2 - hit.distance + 0.012);
            let turn = Quat::from_rotation_y(dice.unit() * std::f32::consts::TAU) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            let size = 3.4 * s * (0.85 + 0.3 * dice.unit());
            burnt.push_back(commands.spawn((crate::props::Loose, Mesh3d(kit.hole.clone()), MeshMaterial3d(kit.holes[3].clone()), Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size)), NotShadowCaster)).id());
            if burnt.len() > 24
                && let Some(old) = burnt.pop_front()
            {
                commands.entity(old).try_despawn();
            }
        }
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

/// The air is never quite empty.
fn motes(mut commands: Commands, time: Res<Time>, kit: Res<Kit>, eyes: Query<&Transform, With<Eyes>>, mut due: Local<f32>, mut dice: Local<Dice>) {
    *due += time.delta_secs();
    let Some(eye) = eyes.iter().next().filter(|_| *due > 0.09) else { return };
    *due = 0.0;
    let at = eye.translation + eye.rotation * Vec3::NEG_Z * 2.6 + dice.ball() * Vec3::new(3.0, 1.4, 3.0);
    kit.puff(&mut commands, Stuff::Mote, at, dice.ball() * 0.10 + Vec3::new(0.07, 0.015, 0.03), (0.005, 0.009), 4.0 + 3.0 * dice.unit());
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

fn drift(mut commands: Commands, time: Res<Time>, kit: Res<Kit>, eyes: Query<&Transform, (With<Eyes>, Without<Puff>)>, mut puffs: Query<(Entity, &mut Puff, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>) {
    let dt = time.delta_secs();
    let Some(eye) = eyes.iter().next() else { return };
    for (entity, mut p, mut at, mut material) in &mut puffs {
        p.age += dt;
        let t = p.age / p.life;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let fall = p.fall;
        p.velocity.y -= fall * dt;
        // Air stops dust sooner than clods.
        let drag = match p.stuff {
            Stuff::Chip | Stuff::Ember => 0.5,
            Stuff::Mote => 0.0,
            _ => 1.8,
        };
        p.velocity *= (-drag * dt).exp();
        at.translation += p.velocity * dt;
        p.turn += p.spin * dt;
        at.rotation = eye.rotation * Quat::from_rotation_z(p.turn);
        // It spreads and thins out; what glows shrinks as well.
        let shrinks = if matches!(p.stuff, Stuff::Spark | Stuff::Fire | Stuff::Ember | Stuff::Chip) { ((1.0 - t) * 3.0).min(1.0) } else { 1.0 };
        at.scale = Vec3::splat(p.size.0.lerp(p.size.1, t.sqrt()) * shrinks);
        // Motes come out of nothing too.
        let t = if matches!(p.stuff, Stuff::Mote) { (t - 0.5).abs() * 2.0 } else { t };
        let step = ((t * 1.25 - 0.25).max(0.0) * STEPS as f32) as usize;
        if step != p.step && step < STEPS {
            p.step = step;
            material.0 = kit.stuff[p.stuff as usize][step].clone();
        }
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

fn flashes(mut commands: Commands, time: Res<Time>, mut flashes: Query<(Entity, &mut Flash, &mut PointLight)>) {
    for (entity, mut flash, mut light) in &mut flashes {
        flash.0 -= time.delta_secs();
        light.intensity = flash.2 * (flash.0 / flash.1).clamp(0.0, 1.0).powf(1.5);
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
