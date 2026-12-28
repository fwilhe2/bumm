//! The gun before the eye: how it hangs, sways, jumps and is reloaded.
//! None of this changes where shots go; it only shows what the simulation
//! does.
//!
//! The gun is drawn at a third of its size at a third of the distance. It
//! looks the same, but never pokes through a wall one stands at, and needs
//! no second camera.

use bevy::prelude::*;

use crate::{
    armoury::{self, Bone, CELL, FORE, GRIP},
    controls::Intent,
    effects::Eject,
    guns::{Arsenal, CARBINE, DRAW, Doing, Fired, LIFTER, PISTOL, RIFLE, SHOTGUN, SLOTS, STOW},
    lift::Lifter,
    look::{Drawn, NoShadow},
    player::{Eyes, Following, Looking, Player},
    tools::Dice,
    tuning::Tuning,
    walker::Walker,
};

/// How much smaller and nearer it is drawn.
const SMALL: f32 = 0.33;

#[derive(Component)]
pub struct Hands;

#[derive(Component)]
struct Slot(usize);

/// A moving part, and the point it turns round.
#[derive(Component)]
struct Part(usize, Bone, Vec3);

#[derive(Component, Clone, Copy, PartialEq)]
enum Limb {
    RightHand,
    /// The same, round a stock's neck that hardly slopes.
    Neck,
    LeftHand,
    /// The same, under a long gun.
    Cradle,
    RightArm,
    LeftArm,
}

/// Where the muzzle of the player's gun really is, in the world.
#[derive(Resource, Default)]
pub struct Muzzle(pub Transform);

pub struct ViewmodelPlugin;

impl Plugin for ViewmodelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Muzzle>()
            .add_systems(PostStartup, equip)
            .add_systems(Update, carry.after(Looking))
            .add_systems(PostUpdate, find_muzzle.after(Following).before(bevy::transform::TransformSystems::Propagate));
    }
}

fn equip(mut commands: Commands, eyes: Single<Entity, With<Eyes>>) {
    let hands = commands.spawn((Hands, Transform::from_scale(Vec3::splat(SMALL)), Visibility::default(), ChildOf(*eyes))).id();
    for slot in 0..SLOTS {
        let gun = commands.spawn((Slot(slot), Transform::default(), Visibility::Hidden, ChildOf(hands))).id();
        for (bone, pivot, model) in &armoury::build(slot).bones {
            commands.spawn((Part(slot, *bone, *pivot), Drawn(model.clone()), NoShadow, Transform::from_translation(*pivot), Visibility::Inherited, ChildOf(gun)));
        }
    }
    for (limb, model) in [
        (Limb::RightHand, armoury::glove(true, GRIP, Some(armoury::lean(CARBINE)), CELL)),
        (Limb::Neck, armoury::glove(true, GRIP, Some(armoury::lean(SHOTGUN)), CELL)),
        (Limb::LeftHand, armoury::glove(false, FORE, None, CELL)),
        (Limb::Cradle, armoury::cradle(CELL)),
        (Limb::RightArm, armoury::sleeve()),
        (Limb::LeftArm, armoury::sleeve()),
    ] {
        commands.spawn((limb, Drawn::new(model), NoShadow, Transform::default(), Visibility::Inherited, ChildOf(hands)));
    }
}

/// A weight on a spring: pushed, it swings back.
#[derive(Default, Clone, Copy)]
struct Spring {
    x: Vec3,
    v: Vec3,
}

impl Spring {
    fn step(&mut self, stiff: f32, damp: f32, dt: f32) {
        let n = (dt * 240.0).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.v += (-self.x * stiff - self.v * damp) * h;
            self.x += self.v * h;
        }
    }
}

#[derive(Default)]
struct Motion {
    head: Vec2,
    /// Lags behind the head: right, up, roll.
    lag: Spring,
    /// Thrown back by shots: m.
    back: Spring,
    /// …and turned: pitch, yaw, roll, rad.
    twist: Spring,
    run: f32,
    /// Hidden below the picture, for carrying things.
    down: f32,
    walk: f32,
    slide: f32,
    /// Sliding along the ground, and going sideways, −1 to 1.
    slip: f32,
    aside: f32,
    /// How far a reload had come in the last frame.
    reload: f32,
    /// A case is still to come out, when the pump or bolt goes back.
    spent: bool,
    kicks: u32,
    prongs: f32,
    spin: f32,
    pose: Transform,
}

/// From 0 to 1 while `t` goes from `a` to `b`, gently.
fn ease(t: f32, a: f32, b: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Up from 0 to 1 and down again.
fn bump(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    ease(t, a, b) * (1.0 - ease(t, c, d))
}

/// Where the gun hangs in the picture: right, down, away.
fn hip(slot: usize) -> Vec3 {
    match slot {
        PISTOL => Vec3::new(0.105, -0.125, -0.37),
        CARBINE => Vec3::new(0.095, -0.158, -0.27),
        SHOTGUN => Vec3::new(0.100, -0.140, -0.29),
        RIFLE => Vec3::new(0.100, -0.160, -0.25),
        _ => Vec3::new(0.160, -0.225, -0.36),
    }
}

#[derive(Resource, Default)]
struct Pose(usize, Transform);

fn carry(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    player: Single<(Entity, &Player, &Walker, &Intent, &Arsenal, &Lifter)>,
    camera: Single<&Transform, (With<Eyes>, Without<Hands>, Without<Slot>, Without<Part>, Without<Limb>)>,
    mut fired: MessageReader<Fired>,
    mut ejects: MessageWriter<Eject>,
    mut slots: Query<(&Slot, &mut Transform, &mut Visibility), (Without<Part>, Without<Limb>, Without<Hands>)>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility), (Without<Slot>, Without<Limb>, Without<Hands>)>,
    mut limbs: Query<(&Limb, &mut Transform, &mut Visibility), (Without<Slot>, Without<Part>, Without<Hands>)>,
    mut m: Local<Motion>,
    mut dice: Local<Dice>,
) {
    let dt = time.delta_secs();
    let (me, player, walker, intent, arsenal, lifter) = *player;
    let m = &mut *m;
    let slot = arsenal.held;
    let gun = armoury::build(slot);
    let spec = tuning.guns.get(slot);
    let aim = ease(arsenal.aimed, 0.0, 1.0);
    let manual = spec.is_some_and(|s| s.manual());

    // Shots throw it back and up; aimed, the shoulder takes most of it.
    let mut eject = false;
    for _ in fired.read().filter(|f| f.by == me) {
        let jolt = spec.map_or(0.0, |s| s.jolt) / 100.0;
        let soft = 1.0 - 0.45 * aim;
        m.back.v += Vec3::new(0.0, 0.10, 1.0) * jolt * 34.0 * soft;
        m.twist.v += Vec3::new(jolt * 42.0, dice.pm() * jolt * 14.0, dice.pm() * jolt * 26.0) * soft;
        m.slide = 1.0;
        m.spent = manual;
        eject = !manual;
    }
    if lifter.kicks != m.kicks {
        m.kicks = lifter.kicks;
        m.back.v += Vec3::new(0.0, 0.2, 2.2);
        m.twist.v += Vec3::new(3.0, dice.pm(), dice.pm() * 2.0);
        m.prongs = 1.6;
    }
    m.back.step(330.0, 26.0, dt);
    m.twist.step(260.0, 20.0, dt);

    // It follows the head a moment later.
    let head = Vec2::new(player.yaw, player.pitch);
    let turned = if dt > 0.0 { ((head - m.head) / dt).clamp_length_max(9.0) } else { Vec2::ZERO };
    m.head = head;
    m.lag.v += Vec3::new(turned.x, -turned.y, turned.x * 1.5) * dt * 5.5;
    m.lag.step(130.0, 19.0, dt);

    let speed = walker.velocity.with_y(0.0).length();
    let toward = |now: &mut f32, to: f32, rate: f32| *now += (to - *now) * (1.0 - (-rate * dt).exp());
    let runs = intent.run && speed > tuning.walk.pace * 1.15 && !matches!(arsenal.doing, Doing::Reload(..));
    toward(&mut m.run, runs as i32 as f32, 11.0);
    toward(&mut m.down, (lifter.carries().is_some() || player.dead.is_some() || walker.climb.is_some()) as i32 as f32, 13.0);
    toward(&mut m.slip, walker.sliding.is_some() as i32 as f32, 9.0);
    toward(&mut m.aside, (Quat::from_rotation_y(-player.yaw) * walker.velocity).x / tuning.walk.pace.max(0.5), 7.0);
    toward(&mut m.walk, if walker.grounded { (speed / 4.0).min(1.5) } else { 0.0 }, 9.0);

    // The hands' place: at the hip, or with the sight before the eye.
    let to_eye = Vec3::new(0.0, -gun.sight.y, -gun.relief - gun.sight.z);
    let mut place = Transform::from_translation(hip(slot).lerp(to_eye, aim)).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.035 * (1.0 - aim), 0.02 * (1.0 - aim), -0.03 * (1.0 - aim) - 0.12 * bump(arsenal.aimed, 0.0, 0.5, 0.5, 1.0)));
    place.translation.y -= 0.018 * bump(arsenal.aimed, 0.0, 0.5, 0.5, 1.0);

    // Breath and steps.
    let calm = 1.0 - 0.86 * aim;
    let t = time.elapsed_secs();
    place.translation += Vec3::new((t * 0.9).sin() * 0.0012, (t * 1.7).sin() * 0.0018, 0.0) * calm;
    let phase = walker.paces * std::f32::consts::PI;
    let stride = m.walk * calm;
    place.translation += Vec3::new(phase.sin() * 0.010, -(phase * 2.0).cos().abs() * 0.008, 0.0) * stride;
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, phase.sin() * 0.012 * stride, (phase * 2.0).sin() * 0.008 * stride, phase.sin() * 0.022 * stride));
    // Leaning into the way gone, down on the knees, and landing on them.
    let low = walker.crouched().clamp(0.0, 1.0) * (1.0 - aim);
    let aside = m.aside.clamp(-1.4, 1.4) * calm;
    place.translation += Vec3::new(-0.006 * aside - 0.010 * low, -0.006 * low, 0.008 * low);
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.012 * aside, 0.0, -0.045 * aside + 0.07 * low));
    place.translation.y -= player.dip.x * 0.22 * (1.0 - 0.6 * aim);
    place.rotate_local(Quat::from_rotation_x(-player.dip.x * 0.55 * (1.0 - 0.8 * aim)));
    if !walker.grounded {
        place.translation.y += (walker.velocity.y * 0.006).clamp(-0.03, 0.02) * calm;
    }

    let lag = m.lag.x * (1.0 - 0.75 * aim);
    place.translation += Vec3::new(lag.x * 0.055, lag.y * 0.05, 0.0);
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, lag.x * 0.18, -lag.y * 0.16, lag.z * 0.10));
    // Running: across the body, muzzle down and to the left.
    place.translation += Vec3::new(-0.035, -0.045, 0.045) * m.run;
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.75 * m.run, -0.42 * m.run, 0.25 * m.run));
    // It swings from one side to the other with the arms, and dips with
    // every step.
    let run = m.run * if walker.grounded { 1.0 } else { 0.3 };
    place.translation += Vec3::new(phase.sin() * 0.020, -phase.cos().powi(2) * 0.018, phase.cos() * 0.010) * run;
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, phase.sin() * 0.075 * run, phase.cos().powi(2) * -0.045 * run, phase.sin() * -0.06 * run));
    // Sliding, it is held up and over to the side.
    place.translation += Vec3::new(-0.020, 0.014, 0.015) * m.slip * (1.0 - aim);
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.05 * m.slip, 0.05 * m.slip, 0.38 * m.slip * (1.0 - 0.8 * aim)));
    // Up into the hands, and away.
    let away = match arsenal.doing {
        Doing::Draw(t) => 1.0 - ease(t, 0.0, DRAW),
        Doing::Stow(t, _) => ease(t, 0.0, STOW),
        _ => 0.0,
    }
    .max(ease(m.down, 0.0, 1.0));
    place.translation += Vec3::new(0.02, -0.24, 0.06) * away;
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.25 * away, -0.85 * away, 0.0));
    place.translation += m.back.x * (1.0 - 0.3 * aim);
    place.rotate_local(Quat::from_euler(EulerRot::YXZ, m.twist.x.y, m.twist.x.x, m.twist.x.z));

    // What each hand and part does, as places on the gun.
    let mut right = gun.grip;
    let mut left = gun.fore;
    let mut magazine = Some(Vec3::ZERO);
    let mut action = Vec3::ZERO;
    let mut lift_bolt = 0.0;
    let mut low = 0.0;

    if let Doing::Reload(t, total) = arsenal.doing {
        let p = t / total;
        let tilt = bump(p, 0.0, 0.16, 0.84, 1.0);
        // Out, in with a slap, the bolt: each goes through the hands.
        let past = |at: f32| m.reload < at && p >= at && slot != SHOTGUN;
        if past(0.19) {
            m.back.v += Vec3::new(0.0, -0.22, 0.0);
            m.twist.v += Vec3::new(-0.9, 0.4, -1.1);
        }
        if past(0.585) {
            m.back.v += Vec3::new(0.0, 0.42, 0.05);
            m.twist.v += Vec3::new(1.7, -0.3, 0.9);
        }
        if past(0.865) {
            m.back.v += Vec3::new(0.0, 0.05, 0.40);
            m.twist.v += Vec3::new(0.8, 0.5, 1.2);
        }
        m.reload = p;
        // And it is never quite still in between.
        let drift = (p * 9.0).sin() * tilt;
        place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.020 * drift, 0.016 * drift, -0.030 * drift));
        let pocket = Vec3::new(-0.10, -0.42, 0.05);
        if slot == SHOTGUN {
            // Shell after shell: the gun stays turned up in between.
            place.translation += Vec3::new(-0.02, 0.055, 0.02);
            place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.12, 0.30, 0.55));
            let from = ease(p, 0.10, 0.60);
            let home = ease(p, 0.60, 0.72) * 0.045;
            let hand = pocket.lerp(gun.well, from) - Vec3::Z * home + pocket * ease(p, 0.76, 1.0);
            left.translation = hand;
            magazine = (p > 0.08 && p < 0.74).then(|| hand + Vec3::new(0.0, 0.030, -0.015) - Vec3::new(0.0, gun.bones[3].1.y, gun.bones[3].1.z));
        } else {
            place.translation += Vec3::new(-0.025, 0.020, 0.030) * tilt;
            place.rotate_local(Quat::from_euler(EulerRot::YXZ, 0.10 * tilt, 0.26 * tilt, -0.42 * tilt));
            // Off the fore-end to the magazine, down with it, up with a
            // new one, and back.
            let reach = ease(p, 0.02, 0.15);
            let out = ease(p, 0.17, 0.34);
            let back = ease(p, 0.36, 0.58);
            let home = ease(p, 0.66, 0.80);
            let drop = if p < 0.35 { out } else { 1.0 - back };
            let grasp = armoury::grasp(slot);
            low = reach * (1.0 - home);
            let hand = gun.fore.translation.lerp(grasp.translation, reach) + (pocket - gun.well) * drop;
            left.translation = hand.lerp(gun.fore.translation, home);
            left.rotation = gun.fore.rotation.slerp(grasp.rotation, low);
            magazine = Some((pocket - gun.well) * drop + Vec3::Y * 0.004 * bump(p, 0.57, 0.60, 0.60, 0.64));
            // A slap when it clicks in.
            place.translation.y += 0.012 * bump(p, 0.57, 0.60, 0.60, 0.68);
            if arsenal.loaded[slot] == 0 {
                action.z = 0.055 * bump(p, 0.80, 0.86, 0.87, 0.90);
                if slot == CARBINE {
                    left.translation = left.translation.lerp(Vec3::new(-0.012, 0.070, 0.045) + action, bump(p, 0.70, 0.79, 0.90, 1.0));
                }
            }
        }
    }
    if !matches!(arsenal.doing, Doing::Reload(..)) {
        m.reload = 0.0;
    }
    if let Some(spec) = spec
        && manual
    {
        // The pump, or the bolt: open, back, forward, closed.
        let p = 1.0 - (arsenal.cool / spec.interval()).clamp(0.0, 1.0);
        let reloading = matches!(arsenal.doing, Doing::Reload(_, _)) && slot == RIFLE && arsenal.loaded[slot] == 0;
        let p = if reloading { if let Doing::Reload(t, total) = arsenal.doing { ((t / total - 0.78) / 0.22).clamp(0.0, 1.0) } else { 1.0 } } else { p };
        if slot == SHOTGUN {
            action.z = 0.082 * bump(p, 0.26, 0.48, 0.52, 0.78);
            left.translation += action * if matches!(arsenal.doing, Doing::Reload(..)) { 0.0 } else { 1.0 };
            place.rotate_local(Quat::from_rotation_x(0.05 * bump(p, 0.26, 0.48, 0.52, 0.78)));
        } else {
            lift_bolt = bump(p, 0.22, 0.34, 0.70, 0.80);
            action.z = 0.078 * bump(p, 0.36, 0.50, 0.54, 0.68);
            let knob = Vec3::new(0.050, 0.040, 0.040) + action + Vec3::new(-0.010, 0.030, 0.0) * lift_bolt;
            let hand = bump(p, 0.08, 0.22, 0.80, 0.95);
            right.translation = right.translation.lerp(knob, hand);
            right.rotation = right.rotation.slerp(Quat::from_rotation_z(-0.9), hand);
            place.rotate_local(Quat::from_rotation_z(0.10 * hand));
        }
        if m.spent && p > 0.46 {
            m.spent = false;
            eject = true;
        }
    }

    // The slide: back at once, forward a moment later; it stays back when
    // the last round is gone.
    m.slide = (m.slide - dt * 19.0).max(0.0);
    let locked = slot == PISTOL && arsenal.loaded[slot] == 0 && !matches!(arsenal.doing, Doing::Reload(t, total) if t / total > 0.86);
    let slide = if locked { 0.95 } else { (m.slide * 1.6).min(1.0) } * match slot {
        PISTOL => 0.034,
        CARBINE => 0.045,
        _ => 0.0,
    };
    if slot == SHOTGUN && action.z > 0.0 {
        // The breech block goes with the pump.
    }

    // The lifter's prongs open when it has hold of something.
    let active = lifter.beam.is_some();
    toward(&mut m.prongs, if active { 1.0 } else { 0.0 }, 10.0);
    m.spin += dt * (0.8 + 9.0 * active as i32 as f32);

    let scoped = arsenal.scoped(&tuning) || std::env::var_os("BUMM_POSE").is_some();
    for (s, mut transform, mut visibility) in &mut slots {
        let shown = s.0 == slot && !scoped && away < 0.995;
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        if shown {
            *transform = place;
        }
    }
    for (Part(s, bone, pivot), mut transform, mut visibility) in &mut parts {
        if *s != slot {
            continue;
        }
        let mut at = Transform::from_translation(*pivot);
        match bone {
            Bone::Slide => at.translation.z += slide + if slot == SHOTGUN { action.z * 0.8 } else { 0.0 },
            Bone::Action => {
                at.translation += action;
                at.rotation = Quat::from_rotation_z(lift_bolt * 1.05);
            }
            Bone::Magazine => {
                let shown = magazine.is_some_and(|m| m.y > -0.33) && !(slot == SHOTGUN && !matches!(arsenal.doing, Doing::Reload(..)));
                visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
                at.translation += magazine.unwrap_or_default();
            }
            Bone::Trigger => at.rotation = Quat::from_rotation_x(if intent.trigger { 0.38 } else { 0.0 }),
            Bone::Prong(k) => {
                let turn = Quat::from_rotation_z(std::f32::consts::TAU * *k as f32 / 3.0);
                at.rotation = turn * Quat::from_rotation_x(0.55 * m.prongs);
            }
            Bone::Core => {
                at.rotation = Quat::from_rotation_z(m.spin);
                at.scale = Vec3::splat(1.0 + 0.12 * m.prongs * (t * 40.0).sin());
            }
            Bone::Body => {}
        }
        *transform = at;
    }

    // Hands on the gun, arms from them to where the elbows are.
    let right = place * right;
    let left = place * left;
    for (limb, mut transform, mut visibility) in &mut limbs {
        let other = match limb {
            Limb::RightHand => slot == SHOTGUN,
            Limb::Neck => slot != SHOTGUN,
            Limb::LeftHand => armoury::cradled(slot),
            Limb::Cradle => !armoury::cradled(slot),
            _ => false,
        };
        visibility.set_if_neq(if scoped || other || away > 0.995 { Visibility::Hidden } else { Visibility::Inherited });
        *transform = match limb {
            Limb::RightHand | Limb::Neck => right,
            Limb::LeftHand | Limb::Cradle => left,
            Limb::RightArm => armoury::arm(right, true, slot, 0.0),
            Limb::LeftArm => armoury::arm(left, false, slot, low),
        };
    }

    if eject {
        let out = camera.mul_transform(place);
        let velocity = out.rotation * Vec3::new(2.3 + 0.7 * dice.unit(), 1.5 + 0.8 * dice.unit(), 0.5 + 0.5 * dice.unit()) + walker.velocity;
        ejects.write(Eject { gun: slot, at: out.transform_point(gun.port), turn: out.rotation, velocity });
    }
    m.pose = place;
    commands.insert_resource(Pose(slot, place));
}

fn find_muzzle(pose: Option<Res<Pose>>, camera: Single<&Transform, With<Eyes>>, mut muzzle: ResMut<Muzzle>) {
    if let Some(pose) = pose {
        let gun = camera.mul_transform(pose.1);
        muzzle.0 = Transform::from_translation(gun.transform_point(armoury::build(pose.0).muzzle)).with_rotation(gun.rotation);
    }
}

/// Which slot shows a glow, for whoever lights it.
pub fn glows(arsenal: &Arsenal) -> bool {
    arsenal.held == LIFTER
}
