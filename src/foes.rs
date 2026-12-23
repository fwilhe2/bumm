//! The opponents: soldiers who walk about their post, look into noises,
//! and shoot at the player with the same carbine and the same bullets.
//! Shot, they fall as a ragdoll of six bodies on joints.

use std::{f32::consts::PI, sync::{Arc, OnceLock}};

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    ballistics::Bullets,
    guns::{CARBINE, Fired, Shooting},
    harm::{Harming, How, Hurt, Layer, Noise, Solid, Surface},
    look::{Drawn, Finish, Model},
    player::Player,
    props::Loose,
    shapes::srgb,
    sound::{Play, Sound},
    tools::Dice,
    tuning::Tuning,
    walker::{Walker, Walking},
};

/// Where foes stand guard.
#[derive(Component)]
pub struct Post {
    /// Who does, and for how long nobody has.
    pub guard: Option<Entity>,
    pub vacant: f32,
}

#[derive(Component)]
pub struct Foe {
    pub health: f32,
    post: Vec3,
    yaw: f32,
    /// How sure they are of having seen the player, 0 to 1.
    pub notice: f32,
    /// Where the player was last, and how long ago.
    last: Option<(Vec3, f32)>,
    goal: Vec3,
    think: f32,
    /// How far off they aim, degrees.
    error: f32,
    wander: Vec2,
    burst: u32,
    cool: f32,
    rounds: u32,
    side: f32,
    /// Thrown by the last hit.
    push: Vec3,
    dice: Dice,
}

/// A part that bullets hit, and how much worse that is than the chest.
#[derive(Component)]
struct Zone(f32);

#[derive(Component)]
struct Leg(f32);

#[derive(Component)]
struct Torso;

/// A dead one's body, by when it fell.
#[derive(Component)]
struct Corpse(f32);

pub struct FoesPlugin;

impl Plugin for FoesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, (post, see, act).chain().before(Walking).before(Shooting))
            .add_systems(FixedUpdate, suffer.after(Harming))
            .add_systems(Update, (swing, clear));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Limb {
    Torso,
    Head,
    Arm,
    Leg,
}

fn limb(which: Limb) -> Arc<Model> {
    static MODELS: OnceLock<[Arc<Model>; 4]> = OnceLock::new();
    MODELS.get_or_init(|| [Limb::Torso, Limb::Head, Limb::Arm, Limb::Leg].map(|l| Arc::new(model(l))))[which as usize].clone()
}

/// Each drawn around the middle of its body.
fn model(limb: Limb) -> Model {
    let mut m = Model::default();
    let at = Transform::from_xyz;
    let (cloth, vest, dark, skin) = (srgb(0.27, 0.30, 0.22), srgb(0.16, 0.17, 0.14), srgb(0.05, 0.05, 0.05), srgb(0.72, 0.52, 0.42));
    match limb {
        Limb::Torso => {
            m.of(Finish::Cloth).egg(at(0.0, 0.08, 0.0), Vec3::new(0.21, 0.27, 0.125), cloth);
            m.of(Finish::Cloth).egg(at(0.0, -0.20, 0.0), Vec3::new(0.175, 0.15, 0.125), cloth);
            m.of(Finish::Cloth).block(at(0.0, 0.06, 0.0), Vec3::new(0.34, 0.40, 0.27), 0.05, vest);
            for x in [-0.10, 0.0, 0.10] {
                m.of(Finish::Cloth).block(at(x, -0.06, -0.155), Vec3::new(0.08, 0.14, 0.05), 0.012, vest * 1.3);
            }
            m.of(Finish::Rubber).block(at(0.0, -0.22, 0.0), Vec3::new(0.35, 0.05, 0.26), 0.02, dark);
        }
        Limb::Head => {
            m.of(Finish::Skin).egg(at(0.0, 0.0, -0.01), Vec3::new(0.078, 0.115, 0.095), skin);
            m.of(Finish::Skin).sausage(Vec3::new(0.0, -0.16, 0.01), Vec3::new(0.0, -0.05, 0.01), 0.055, 0.05, 10, skin);
            m.of(Finish::Polymer).egg(at(0.0, 0.045, 0.01), Vec3::new(0.115, 0.105, 0.135), srgb(0.20, 0.22, 0.16));
            m.of(Finish::Glossy).block(at(0.0, 0.012, -0.095), Vec3::new(0.135, 0.045, 0.03), 0.012, dark);
        }
        Limb::Arm => {
            m.of(Finish::Cloth).sausage(Vec3::Y * 0.27, Vec3::ZERO, 0.055, 0.045, 10, cloth);
            m.of(Finish::Cloth).sausage(Vec3::ZERO, Vec3::NEG_Y * 0.24, 0.045, 0.034, 10, cloth);
            m.of(Finish::Rubber).egg(at(0.0, -0.30, 0.0), Vec3::new(0.035, 0.06, 0.045), dark);
        }
        Limb::Leg => {
            m.of(Finish::Cloth).sausage(Vec3::Y * 0.42, Vec3::ZERO, 0.085, 0.06, 10, cloth * 0.85);
            m.of(Finish::Cloth).sausage(Vec3::ZERO, Vec3::NEG_Y * 0.36, 0.06, 0.045, 10, cloth * 0.85);
            m.of(Finish::Rubber).block(at(0.0, -0.40, -0.05), Vec3::new(0.10, 0.10, 0.27), 0.03, dark);
        }
    }
    m
}

const HEAD: Vec3 = Vec3::new(0.0, 0.72, 0.0);
const CHEST: Vec3 = Vec3::new(0.0, 0.29, 0.0);
const HIP: f32 = -0.02;

pub fn spawn(commands: &mut Commands, at: Vec3, health: f32, seed: u32) -> Entity {
    let walker = Walker::new(1.8, 1.2, 0.3);
    let mut dice = Dice::new(seed);
    let foe = Foe {
        health,
        post: at,
        yaw: dice.unit() * PI * 2.0,
        notice: 0.0,
        last: None,
        goal: at,
        think: dice.unit() * 3.0,
        error: 5.0,
        wander: Vec2::ZERO,
        burst: 0,
        cool: 0.0,
        rounds: 30,
        side: 1.0,
        push: Vec3::ZERO,
        dice,
    };
    let body = (Name::new("Foe"), Loose, foe, walker.collider(), Transform::from_translation(at + Vec3::Y * 0.92), walker, Layer::foe(), Solid::of(Surface::Flesh), Visibility::default());
    let gun = crate::armoury::whole(CARBINE);
    commands
        .spawn(body)
        .with_children(|c| {
            let hit = |scale: f32| (Zone(scale), Layer::hitbox(), Solid::of(Surface::Flesh));
            c.spawn((Torso, Transform::from_translation(CHEST), Visibility::default(), Drawn(limb(Limb::Torso)))).with_children(|c| {
                c.spawn((Transform::from_translation(HEAD - CHEST), Drawn(limb(Limb::Head)), Visibility::default()));
                // The carbine at the shoulder, both hands on it.
                c.spawn((Transform::from_xyz(0.11, 0.21, -0.34), Drawn(gun), Visibility::default()));
                let arm = |from: Vec3, to: Vec3| {
                    let mut t = crate::shapes::between(to, from);
                    t.translation = (from + to) / 2.0;
                    t
                };
                c.spawn((arm(Vec3::new(0.21, 0.21, 0.0), Vec3::new(0.14, 0.10, -0.40)), Drawn(limb(Limb::Arm)), Visibility::default()));
                c.spawn((arm(Vec3::new(-0.21, 0.21, 0.0), Vec3::new(0.08, 0.17, -0.56)), Drawn(limb(Limb::Arm)), Visibility::default()));
            });
            for side in [-1.0, 1.0] {
                c.spawn((Leg(side), Transform::from_xyz(0.09 * side, HIP, 0.0), Visibility::default()))
                    .with_child((Transform::from_xyz(0.0, -0.43, 0.0), Drawn(limb(Limb::Leg)), Visibility::default()));
            }
            c.spawn((hit(4.0), Collider::sphere(0.125), Transform::from_translation(HEAD + Vec3::Y * 0.02)));
            c.spawn((hit(1.0), Collider::capsule(0.19, 0.32), Transform::from_translation(CHEST)));
            c.spawn((hit(0.5), Collider::capsule(0.16, 0.55), Transform::from_xyz(0.0, -0.45, 0.0)));
        })
        .id()
}

/// Somebody new comes when the last one has been gone for long enough.
fn post(mut commands: Commands, time: Res<Time>, tuning: Res<Tuning>, foes: Query<(), With<Foe>>, mut posts: Query<(&Transform, &mut Post)>, mut seed: Local<u32>) {
    for (at, mut post) in &mut posts {
        if post.guard.is_some_and(|g| foes.contains(g)) {
            continue;
        }
        let first = post.guard.is_none();
        post.vacant += time.delta_secs();
        if first || (tuning.foes.relief > 0.0 && post.vacant > tuning.foes.relief) {
            *seed += 1;
            post.guard = Some(spawn(&mut commands, at.translation, tuning.foes.health, *seed * 31 + 5));
            post.vacant = 0.0;
        }
    }
}

fn see(time: Res<Time>, tuning: Res<Tuning>, space: SpatialQuery, solids: Query<&Solid>, mut noises: MessageReader<Noise>, mut plays: MessageWriter<Play>, players: Query<(&Player, &Walker, &Transform), Without<Foe>>, mut foes: Query<(&mut Foe, &Transform)>) {
    let dt = time.delta_secs();
    let heard: Vec<Noise> = noises.read().copied().collect();
    let Ok((player, walker, at)) = players.single() else { return };
    let eye = player.eye(walker, at.translation);
    let spec = &tuning.foes;
    let mut alarm = None;
    for (mut foe, transform) in &mut foes {
        if let Some((_, age)) = &mut foe.last {
            *age += dt;
            if *age > 14.0 {
                foe.last = None;
            }
        }
        if spec.blind {
            (foe.notice, foe.last) = (0.0, None);
            continue;
        }
        let from = transform.translation + Vec3::Y * 0.68;
        let to = eye - Vec3::Y * 0.15 - from;
        let far = to.length();
        let ahead = Quat::from_rotation_y(foe.yaw) * Vec3::NEG_Z;
        let cone = if foe.notice > 0.5 { -0.2 } else { 0.35 };
        let clear = player.dead.is_none()
            && far < spec.sight
            && (to.dot(ahead) > cone * far || far < 2.5)
            && Dir3::new(to).is_ok_and(|dir| space.cast_ray_predicate(from, dir, far, true, &Layer::opaque(), &|e| solids.get(e).map_or(true, |s| s.surface != Surface::Glass)).is_none());
        if clear {
            let before = foe.notice;
            // Far away, or crouching, one takes longer to be made out.
            let rate = (1.4 - far / spec.sight) * if walker.crouched() > 0.5 { 0.6 } else { 1.0 };
            foe.notice = (before + dt * rate / spec.reaction.max(0.05)).min(1.0);
            if foe.notice >= 1.0 {
                if before < 1.0 {
                    foe.error = spec.error;
                    foe.cool = foe.cool.max(spec.hold);
                    alarm = Some((transform.translation, eye));
                    plays.write(Play::at(Sound::Radio, from).gain(0.8));
                }
                foe.last = Some((eye, 0.0));
            }
        } else {
            foe.notice = (foe.notice - dt * 0.5).max(0.0);
            for noise in &heard {
                if noise.at.distance(from) < noise.reach * spec.hearing && foe.last.is_none_or(|(_, age)| age > 1.0) {
                    foe.last = Some((noise.at, 1.0));
                    foe.think = foe.think.min(0.3);
                }
            }
        }
    }
    // They call the others.
    if let Some((from, seen)) = alarm {
        for (mut foe, transform) in &mut foes {
            if transform.translation.distance(from) < 30.0 && foe.last.is_none() {
                foe.last = Some((seen, 1.0));
                foe.think = 0.2;
            }
        }
    }
}

fn act(
    time: Res<Time>,
    tuning: Res<Tuning>,
    space: SpatialQuery,
    mut bullets: ResMut<Bullets>,
    mut fired: MessageWriter<Fired>,
    mut noises: MessageWriter<Noise>,
    mut plays: MessageWriter<Play>,
    mut foes: Query<(Entity, &mut Foe, &mut Walker, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let spec = &tuning.foes;
    let gun = &tuning.guns[CARBINE];
    for (me, mut foe, mut walker, mut transform) in &mut foes {
        let foe = &mut *foe;
        let here = transform.translation;
        foe.think -= dt;
        foe.cool -= dt;
        let fights = foe.notice >= 1.0 || (foe.notice > 0.3 && foe.last.is_some_and(|(_, age)| age < 1.5));
        if foe.think <= 0.0 {
            foe.side = if foe.dice.unit() < 0.5 { -1.0 } else { 1.0 };
            foe.goal = match foe.last {
                Some((seen, _)) if fights => {
                    // Not closer than ten metres, and never still for long.
                    let toward = (seen - here).with_y(0.0).normalize_or_zero();
                    let step = if seen.distance(here) > 24.0 { 5.0 } else if seen.distance(here) < 9.0 { -4.0 } else { 0.0 };
                    here + toward * step + Vec3::new(-toward.z, 0.0, toward.x) * foe.side * (2.0 + 4.0 * foe.dice.unit())
                }
                Some((seen, _)) => seen,
                None => {
                    let off = foe.dice.disc() * 7.0;
                    foe.post + Vec3::new(off.x, 0.0, off.y)
                }
            };
            foe.goal = foe.post + (foe.goal - foe.post).with_y(0.0).clamp_length_max(spec.leash);
            foe.think = if fights { 1.0 + 1.6 * foe.dice.unit() } else { 3.0 + 5.0 * foe.dice.unit() };
            walker.crouch = fights && foe.dice.unit() < spec.care * 0.6;
        }

        // Round what is in the way: the clearest of a few directions.
        let to = (foe.goal - here).with_y(0.0);
        let pace = if foe.last.is_some() && !walker.crouch { spec.run } else { spec.pace };
        let mut wish = Vec3::ZERO;
        if to.length() > 0.7 {
            let way = to.normalize();
            let shape = Collider::sphere(0.28);
            let around = SpatialQueryFilter::from_mask([Layer::Static, Layer::Prop, Layer::Foe]).with_excluded_entities([me]);
            let mut best = -1.0;
            for turn in [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6] {
                let dir = Quat::from_rotation_y(turn * foe.side) * way;
                let free = space.cast_shape(&shape, here - Vec3::Y * 0.2, Quat::IDENTITY, Dir3::new(dir).unwrap_or(Dir3::X), &ShapeCastConfig::from_max_distance(2.2), &around).map_or(2.2, |h| h.distance);
                let good = free * (0.55 + 0.45 * dir.dot(way));
                if good > best + 0.05 {
                    (best, wish) = (good, dir);
                }
            }
            if best < 0.25 {
                foe.think = foe.think.min(0.2);
            }
        }
        walker.wish = wish * pace;
        if foe.push != Vec3::ZERO {
            walker.velocity += std::mem::take(&mut foe.push);
        }

        let look = match foe.last {
            Some((seen, _)) => (seen - here).with_y(0.0),
            None => wish,
        };
        if look.length() > 0.05 {
            let to = (-look.x).atan2(-look.z);
            let turn = (to - foe.yaw + PI).rem_euclid(2.0 * PI) - PI;
            foe.yaw += turn.clamp(-6.0 * dt, 6.0 * dt);
        }
        transform.rotation = Quat::from_rotation_y(foe.yaw);

        // Fire, in bursts, and the longer the better aimed.
        if foe.notice < 1.0 {
            continue;
        }
        let Some((seen, _)) = foe.last else { continue };
        foe.error += (spec.best - foe.error) * (1.0 - (-spec.settle * dt).exp());
        if foe.cool > 0.0 {
            continue;
        }
        if foe.rounds == 0 {
            foe.rounds = 30;
            foe.cool = 2.6;
            plays.write(Play::at(Sound::MagazineOut, here));
            plays.write(Play::at(Sound::MagazineIn, here).after(1.6));
            continue;
        }
        if foe.burst == 0 {
            foe.burst = 1 + (foe.dice.unit() * spec.burst.max(1) as f32) as u32;
            foe.wander = foe.dice.disc();
        }
        let muzzle = here + transform.rotation * Vec3::new(0.11, walker.height / 2.0 - 0.34, -0.75);
        let aim = Transform::from_translation(muzzle).looking_at(seen - Vec3::Y * 0.25, Vec3::Y).rotation;
        let off = (foe.wander * 0.7 + foe.dice.disc() * 0.5) * foe.error.to_radians();
        let aim = aim * Quat::from_euler(EulerRot::YXZ, off.x, off.y, 0.0);
        gun.shoot(&mut bullets, &mut foe.dice, me, muzzle, aim, 0.1, tuning.world.gravity, foe.rounds.is_multiple_of(3));
        fired.write(Fired { by: me, gun: CARBINE, from: muzzle, dir: aim * Vec3::NEG_Z });
        noises.write(Noise { at: muzzle, reach: 45.0 });
        plays.write(Play::at(Sound::Shot(CARBINE), muzzle).gain(1.4));
        foe.rounds -= 1;
        foe.burst -= 1;
        foe.cool = if foe.burst == 0 { spec.pause * (0.6 + 0.8 * foe.dice.unit()) } else { gun.interval() * 1.3 };
    }
}

fn suffer(mut commands: Commands, time: Res<Time>, mut hurts: MessageReader<Hurt>, zones: Query<&Zone>, players: Query<&Transform, With<Player>>, mut foes: Query<(&mut Foe, &Walker, &Transform), Without<Player>>, corpses: Query<(Entity, &Corpse)>) {
    let mut fallen = Vec::new();
    for hurt in hurts.read() {
        let Ok((mut foe, walker, at)) = foes.get_mut(hurt.body) else { continue };
        if foe.health <= 0.0 {
            continue;
        }
        let zone = if hurt.how == How::Bullet { zones.get(hurt.part).map_or(1.0, |z| z.0) } else { 1.0 };
        foe.health -= hurt.amount * zone;
        foe.push += hurt.push / 80.0;
        foe.error = (foe.error + 2.0).min(12.0);
        if hurt.amount > 1.0
            && foe.last.is_none()
            && let Some(player) = players.iter().next()
        {
            foe.last = Some((player.translation, 1.0));
            foe.think = 0.0;
        }
        if foe.health <= 0.0 {
            fallen.push((hurt.body, *at, walker.velocity, hurt.push, hurt.at));
        }
    }
    for (body, at, velocity, push, hit) in fallen {
        commands.entity(body).despawn();
        fall(&mut commands, at, velocity, push, hit, time.elapsed_secs());
        // The oldest make room.
        let mut old: Vec<_> = corpses.iter().map(|(e, c)| (c.0, e)).collect();
        old.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, corpse) in old.into_iter().skip(6 * 8) {
            commands.entity(corpse).despawn();
        }
    }
}

/// Six bodies on joints, where the living one stood.
fn fall(commands: &mut Commands, at: Transform, velocity: Vec3, push: Vec3, hit: Vec3, now: f32) {
    let mut part = |which: Limb, off: Vec3, collider: Collider, mass: f32| {
        let place = at * Transform::from_translation(off);
        // The nearer to the hit, the more of it.
        let share = (1.0 - place.translation.distance(hit) / 0.9).max(0.05);
        let spin = (hit - place.translation).cross(push * share) * 0.5;
        commands
            .spawn((
                (Corpse(now), Loose, Drawn(limb(which)), place, Visibility::default()),
                (RigidBody::Dynamic, collider, Mass(mass), Friction::new(0.9), Layer::ragdoll(), Solid::of(Surface::Flesh)),
                (LinearVelocity(velocity + (push * share / mass.max(8.0)).clamp_length_max(9.0)), AngularVelocity(spin.clamp_length_max(8.0)), AngularDamping(1.2), LinearDamping(0.1)),
            ))
            .id()
    };
    let torso = part(Limb::Torso, CHEST, Collider::capsule(0.16, 0.34), 38.0);
    let head = part(Limb::Head, HEAD, Collider::sphere(0.115), 6.0);
    let mut joints = vec![(head, CHEST + Vec3::Y * 0.31, HEAD, 0.6, Quat::IDENTITY)];
    for side in [-1.0, 1.0] {
        let shoulder = Vec3::new(0.23 * side, 0.50, 0.0);
        let arm = part(Limb::Arm, shoulder - Vec3::Y * 0.27, Collider::capsule(0.045, 0.52), 5.0);
        joints.push((arm, shoulder, shoulder - Vec3::Y * 0.27, 1.9, Quat::IDENTITY));
        let hip = Vec3::new(0.10 * side, HIP, 0.0);
        let leg = part(Limb::Leg, hip - Vec3::Y * 0.43, Collider::capsule(0.065, 0.74), 12.0);
        joints.push((leg, hip, hip - Vec3::Y * 0.43, 1.1, Quat::IDENTITY));
    }
    for (body, at, middle, swing, _) in joints {
        commands.spawn((
            Corpse(now),
            Loose,
            SphericalJoint::new(torso, body).with_local_anchor1(at - CHEST).with_local_anchor2(at - middle).with_swing_limits(-swing, swing).with_twist_limits(-0.5, 0.5),
            JointDamping { linear: 0.5, angular: 2.5 },
            JointCollisionDisabled,
        ));
    }
}

/// Legs swing with the way walked.
fn swing(foes: Query<(&Walker, &Children), With<Foe>>, mut legs: Query<(&Leg, &mut Transform), Without<Torso>>, mut torsos: Query<&mut Transform, With<Torso>>) {
    for (walker, children) in &foes {
        let speed = walker.velocity.with_y(0.0).length();
        let phase = walker.strode / 1.5 * PI;
        let down = walker.tall.0 - walker.height;
        for child in children.iter() {
            if let Ok((leg, mut transform)) = legs.get_mut(child) {
                let swing = phase.sin() * leg.0 * (speed / 5.0).min(1.0) * 0.75;
                // Crouched, one knee goes forward and one back.
                let kneel = walker.crouched() * if leg.0 > 0.0 { 1.0 } else { -0.8 };
                transform.rotation = Quat::from_rotation_x(swing + kneel);
                transform.translation.y = HIP - down * 0.4;
            }
            if let Ok(mut torso) = torsos.get_mut(child) {
                torso.translation = CHEST - Vec3::Y * down * 0.5 + Vec3::Y * (phase * 2.0).cos() * 0.015 * (speed / 3.0).min(1.0);
            }
        }
    }
}

/// What has fallen out of the world is gone.
fn clear(mut commands: Commands, corpses: Query<(Entity, &Transform), With<Corpse>>) {
    for (entity, at) in &corpses {
        if at.translation.y < -20.0 {
            commands.entity(entity).despawn();
        }
    }
}
