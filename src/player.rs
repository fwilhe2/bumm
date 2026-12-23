//! The player: a head on a [`Walker`], and what happens to it.

use avian3d::prelude::*;
use bevy::{core_pipeline::tonemapping::Tonemapping, prelude::*, transform::TransformSystems};

use crate::{
    controls::{Device, Intent, Look},
    foes::Foe,
    guns::Arsenal,
    harm::{Blast, Harming, How, Hurt, Layer, Noise, Solid, Surface},
    sound::{Play, Sound},
    tools,
    tuning::Tuning,
    walker::{Walker, Walking},
};

/// Where one starts, looking north (−z) over the yard.
pub const START: Vec3 = Vec3::new(0.0, 0.0, 20.0);

/// Where one starts again after dying: the place's start, or the last
/// checkpoint.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Begin {
    pub at: Vec3,
    pub yaw: f32,
}

impl Default for Begin {
    fn default() -> Self {
        Self { at: START, yaw: 0.0 }
    }
}

/// Up and down, further than this the neck does not go, rad.
const NECK: f32 = 1.5;

#[derive(Component, Debug)]
#[require(Intent)]
pub struct Player {
    /// Where the head is turned, rad; yaw 0 looks north, left is positive.
    pub yaw: f32,
    pub pitch: f32,
    /// What the last shots have thrown the aim up and aside, rad: added to
    /// where one looks, and coming back by itself.
    pub kick: Vec2,
    /// …and how fast it still climbs.
    pub climb: Vec2,
    pub health: f32,
    /// Takes the most of each hit until it is used up.
    pub armour: f32,
    /// Health comes back by itself up to here.
    pub mends: f32,
    /// Seconds since the last hit; health comes back after a while.
    pub calm: f32,
    /// Seconds since dying.
    pub dead: Option<f32>,
    /// The eye over the feet, following steps gently.
    eye: f32,
    /// How far the last landing has pushed the head down, m.
    dip: f32,
    /// Strides since the last footstep, m.
    steps: f32,
    /// Where the last hit came from, and how fresh it is, 1 to 0.
    pub hit_from: (Vec3, f32),
}

impl Default for Player {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: 0.0, kick: Vec2::ZERO, climb: Vec2::ZERO, health: 100.0, armour: 0.0, mends: 100.0, calm: 0.0, dead: None, eye: 1.68, dip: 0.0, steps: 0.0, hit_from: (Vec3::ZERO, 0.0) }
    }
}

impl Player {
    /// Alive and well, looking this way.
    pub fn fresh(yaw: f32, pitch: f32, mends: f32) -> Self {
        Self { yaw, pitch, mends, ..default() }
    }

    /// Where shots go: the head and what the recoil adds.
    pub fn aim(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw + self.kick.x, (self.pitch + self.kick.y).clamp(-NECK, NECK), 0.0)
    }

    /// The eye, by the simulation's reckoning.
    pub fn eye(&self, walker: &Walker, middle: Vec3) -> Vec3 {
        walker.feet(middle) + Vec3::Y * eye_height(walker)
    }
}

fn eye_height(walker: &Walker) -> f32 {
    walker.height - 0.12
}

/// The camera, which is the player's eyes.
#[derive(Component, Default)]
pub struct Eyes {
    /// How much blasts and hits shake them, 0 to 1.
    pub shake: f32,
}

/// The simulation's half.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Begin>().add_systems(FixedUpdate, (steer.before(Walking), (footsteps, suffer, recover).chain().after(Walking).after(Harming)));
        app.add_systems(FixedLast, |mut intents: Query<&mut Intent>| intents.iter_mut().for_each(|mut i| i.spend()));
    }
}

/// The view's half.
pub struct EyesPlugin;

impl Plugin for EyesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, open)
            .add_systems(Update, (look, rattle).chain().in_set(Looking))
            .add_systems(PostUpdate, follow.in_set(Following).before(TransformSystems::Propagate));
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Looking;

/// The camera goes to its place.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Following;

pub fn spawn(commands: &mut Commands, at: Transform) -> Entity {
    let walker = Walker::new(1.8, 1.15, 0.32);
    let yaw = at.rotation.to_euler(EulerRot::YXZ).0;
    commands
        .spawn((
            Name::new("Player"),
            Player { yaw, ..default() },
            Arsenal::default(),
            crate::lift::Lifter::default(),
            walker.collider(),
            Transform::from_translation(at.translation + Vec3::Y * (walker.height / 2.0 + 0.02)),
            walker,
            Layer::player(),
            Solid::of(Surface::Flesh),
            Visibility::default(),
        ))
        .id()
}

fn steer(tuning: Res<Tuning>, mut players: Query<(&Player, &Intent, &Arsenal, &mut Walker)>) {
    let spec = &tuning.walk;
    for (player, intent, arsenal, mut walker) in &mut players {
        if player.dead.is_some() {
            walker.wish = Vec3::ZERO;
            walker.crouch = true;
            continue;
        }
        let flat = Quat::from_rotation_y(player.yaw);
        // Nobody runs backwards, or with a cheek on the stock.
        let runs = intent.run && intent.go.y > 0.3 && !intent.aim && walker.crouched() < 0.3;
        let pace = if runs {
            spec.run
        } else if walker.crouched() > 0.5 {
            spec.crouch
        } else {
            spec.pace
        };
        let pace = pace * (1.0 - 0.45 * arsenal.aimed);
        walker.wish = flat * Vec3::new(intent.go.x, 0.0, -intent.go.y) * pace;
        walker.jump |= intent.jump;
        walker.crouch = intent.crouch;
    }
}

fn footsteps(mut players: Query<(&mut Player, &Walker, &Transform)>, solids: Query<&Solid>, mut plays: MessageWriter<Play>, mut noises: MessageWriter<Noise>) {
    for (mut player, walker, transform) in &mut players {
        let feet = walker.feet(transform.translation);
        let speed = walker.velocity.with_y(0.0).length();
        let under = walker.ground.and_then(|(e, _)| solids.get(e).ok()).map_or(Surface::Concrete, |s| s.surface);
        if walker.landed > 2.0 {
            player.dip = (walker.landed * 0.028).min(0.32);
            plays.write(Play::at(Sound::Step(under), feet).gain((walker.landed / 7.0).min(1.4)));
            player.steps = walker.strode;
        }
        let stride = if speed > 5.0 { 2.3 } else { 1.55 };
        if walker.strode - player.steps > stride {
            player.steps = walker.strode;
            let quiet = walker.crouched() > 0.5;
            plays.write(Play::at(Sound::Step(under), feet).gain(if quiet { 0.12 } else { 0.18 + 0.05 * speed }));
            if !quiet {
                noises.write(Noise { at: feet, reach: if speed > 5.0 { 12.0 } else { 5.0 } });
            }
        }
    }
}

fn suffer(mut hurts: MessageReader<Hurt>, tuning: Res<Tuning>, others: Query<&Transform, Without<Player>>, mut players: Query<(&mut Player, &mut Walker, &Transform)>, mut plays: MessageWriter<Play>) {
    for hurt in hurts.read() {
        let Ok((mut player, mut walker, transform)) = players.get_mut(hurt.body) else { continue };
        if player.dead.is_some() {
            continue;
        }
        if hurt.how == How::Blast {
            // Thrown off the feet by one's own grenade.
            walker.velocity += (hurt.push / 80.0).clamp_length_max(9.0);
            walker.grounded = false;
        }
        if tuning.world.unhurt {
            continue;
        }
        let harm = hurt.amount * tuning.world.harm_to_player;
        let kept = (harm * 0.6).min(player.armour);
        player.armour -= kept;
        player.health -= harm - kept;
        player.calm = 0.0;
        let from = hurt.by.and_then(|by| others.get(by).ok()).map_or(hurt.at, |t| t.translation);
        player.hit_from = (from, 1.0);
        plays.write(Play::here(Sound::Hit).gain((hurt.amount / 30.0).clamp(0.3, 1.0)));
        if player.health <= 0.0 {
            player.health = 0.0;
            player.dead = Some(0.0);
            info!("killed by {:?} at {}", hurt.how, transform.translation);
        }
    }
}

/// Health comes back when nobody shoots; and so does the player.
fn recover(time: Res<Time>, begin: Res<Begin>, mut players: Query<(&mut Player, &mut Walker, &mut Transform, &mut Arsenal)>) {
    let dt = time.delta_secs();
    for (mut player, mut walker, mut transform, mut arsenal) in &mut players {
        player.calm += dt;
        player.hit_from.1 = (player.hit_from.1 - dt / 1.6).max(0.0);
        if let Some(since) = &mut player.dead {
            *since += dt;
            if *since > 3.0 {
                let height = walker.tall.0;
                *walker = Walker::new(walker.tall.0, walker.tall.1, walker.radius);
                transform.translation = begin.at + Vec3::Y * (height / 2.0 + 0.02);
                *player = Player::fresh(begin.yaw, 0.0, player.mends);
                // In a level one keeps what one has left.
                *arsenal = if arsenal.grenades.is_some() { arsenal.afresh() } else { Arsenal::default() };
            }
        } else if player.calm > 5.0 && player.health < player.mends {
            player.health = (player.health + 14.0 * dt).min(player.mends);
        }
        // Fallen off the world: back to the start.
        if transform.translation.y < -20.0 {
            transform.translation = begin.at + Vec3::Y * 1.0;
            walker.velocity = Vec3::ZERO;
        }
    }
}

fn open(mut commands: Commands) {
    commands.spawn((
        Name::new("Eyes"),
        Eyes::default(),
        Camera3d::default(),
        // Near: the gun is held close, see `viewmodel`.
        Projection::Perspective(PerspectiveProjection { fov: 60f32.to_radians(), near: 0.015, far: 1500.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Transform::from_translation(START + Vec3::Y * 1.68),
        SpatialListener::default(),
    ));
}

/// Turns the head. Keys and sticks get help: near an opponent the view
/// slows down, and draws toward them a little.
fn look(time: Res<Time>, input: Res<Look>, device: Res<Device>, tuning: Res<Tuning>, spatial: SpatialQuery, foes: Query<(Entity, &Transform, &Walker), With<Foe>>, mut players: Query<(&mut Player, &Intent, &Walker, &Transform, &Arsenal), Without<Foe>>) {
    let dt = time.delta_secs();
    for (mut player, intent, walker, transform, arsenal) in &mut players {
        if player.dead.is_some() {
            continue;
        }
        // Through a scope the world is larger, and turns as much slower.
        let mut turn = input.0 * arsenal.zoom(&tuning);
        let help = tuning.controls.help * (*device != Device::Mouse) as i32 as f32;
        if help > 0.0 && dt > 0.0 && (turn != Vec2::ZERO || intent.go != Vec2::ZERO || intent.aim) {
            let eye = player.eye(walker, transform.translation);
            let aim = player.aim();
            let nearest = foes
                .iter()
                .filter_map(|(foe, at, body)| {
                    let to = body.feet(at.translation) + Vec3::Y * body.height * 0.72 - eye;
                    let local = aim.inverse() * to;
                    if local.z > -1.0 {
                        return None;
                    }
                    // How far off, as the body's own width sees it.
                    let off = Vec2::new(local.x, local.y) / -local.z;
                    let wide = (0.55 / to.length()).max(0.012);
                    Some((off, off.length() / wide, to, foe))
                })
                .filter(|f| f.1 < 4.0 && f.2.length() < 70.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((off, widths, to, _)) = nearest
                && let Ok(dir) = Dir3::new(to)
                && spatial.cast_ray(eye, dir, to.length(), true, &Layer::opaque()).is_none()
            {
                let close = (1.0 - widths / 4.0).clamp(0.0, 1.0);
                turn *= 1.0 - 0.55 * help.min(1.0) * close;
                let pull = help * close * if intent.aim { 5.0 } else { 1.6 };
                turn += Vec2::new(off.x, -off.y) * (1.0 - (-pull * dt).exp());
            }
        }
        // Pulling down against the recoil takes it back first: what is
        // held down does not dip under the target afterwards.
        if turn.y > 0.0 && player.kick.y > 0.0 {
            let back = turn.y.min(player.kick.y);
            player.kick.y -= back;
            turn.y -= back;
        }
        player.yaw -= turn.x;
        player.pitch = (player.pitch - turn.y).clamp(-NECK, NECK);
    }
}

/// Blasts and hits shake the view.
fn rattle(time: Res<Time>, mut blasts: MessageReader<Blast>, mut hurts: MessageReader<Hurt>, players: Query<(Entity, &Transform), With<Player>>, mut eyes: Query<&mut Eyes>) {
    let Ok((entity, at)) = players.single() else { return };
    for mut eyes in &mut eyes {
        eyes.shake = (eyes.shake - 1.5 * time.delta_secs()).max(0.0);
        for blast in blasts.read() {
            let near = (1.0 - blast.at.distance(at.translation) / 45.0).max(0.0);
            eyes.shake = (eyes.shake + 1.3 * near * near * blast.strength.min(1.2)).min(1.0);
        }
        for hurt in hurts.read().filter(|h| h.body == entity) {
            eyes.shake = (eyes.shake + hurt.amount / 90.0).min(0.8);
        }
    }
}

/// The camera on the player's shoulders.
fn follow(time: Res<Time>, tuning: Res<Tuning>, mut players: Query<(&mut Player, &Walker, &Transform, &Arsenal), Without<Eyes>>, eyes: Single<(&mut Transform, &mut Projection, &Eyes)>, pose: Local<Pose>) {
    let (mut camera, mut projection, eyes) = eyes.into_inner();
    let Ok((mut player, walker, transform, arsenal)) = players.single_mut() else { return };
    let dt = time.delta_secs();
    if let Some((at, yaw, pitch)) = pose.0 {
        *camera = Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0));
    } else {
        // Steps lift the feet at once and the eye after them.
        let feet = walker.feet(transform.translation).y;
        player.dip *= (-7.0 * dt).exp();
        let to = feet + eye_height(walker) - player.dip;
        let before = player.eye;
        player.eye = if walker.grounded && (before - to).abs() < 0.6 { before + (to - before) * (1.0 - (-20.0 * dt).exp()) } else { to };
        camera.translation = transform.translation.with_y(player.eye);
        camera.rotation = player.aim();
        if let Some(dead) = player.dead {
            let t = (dead * 1.8).min(1.0);
            let t = t * t * (3.0 - 2.0 * t);
            camera.translation.y -= t * (eye_height(walker) - 0.25);
            camera.rotation *= Quat::from_rotation_z(t * 1.25);
        }
    }
    // A few sines that never meet, so it does not repeat to the eye.
    let amount = eyes.shake * eyes.shake * tuning.controls.shake;
    if amount > 0.0 {
        let t = time.elapsed_secs();
        let wave = |f: f32, p: f32| (t * f + p).sin() * 0.6 + (t * f * 2.31 + p * 1.7).sin() * 0.4;
        camera.rotation *= Quat::from_euler(EulerRot::YXZ, 0.035 * amount * wave(29.0, 0.0), 0.035 * amount * wave(33.0, 1.3), 0.05 * amount * wave(23.0, 2.1));
        camera.translation += Vec3::new(wave(27.0, 4.0), wave(31.0, 5.0), 0.0) * 0.03 * amount;
    }
    if let Projection::Perspective(p) = &mut *projection {
        let wide = tuning.controls.fov.to_radians();
        // `zoom` is by the picture's size, not its angle.
        let fov = 2.0 * ((wide / 2.0).tan() * arsenal.zoom(&tuning)).atan();
        if (p.fov - fov).abs() > 1e-5 {
            p.fov = fov;
        }
    }
}

/// `BUMM_POSE=x,y,z,yaw,pitch`: a camera that stands there, for pictures.
struct Pose(Option<(Vec3, f32, f32)>);

impl Default for Pose {
    fn default() -> Self {
        Self(tools::floats::<5>("BUMM_POSE").map(|[x, y, z, yaw, pitch]| (Vec3::new(x, y, z), yaw, pitch)))
    }
}
