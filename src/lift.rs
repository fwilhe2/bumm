//! Picking things up. With bare hands (`E`) what a person can carry; with
//! the lifter, the fifth slot, whatever weighs less than a car, from across
//! the yard, and off again at 28 m/s.
//!
//! What is held stays an ordinary body: it is steered with as much force as
//! there is, so it swings, knocks into things and gets stuck behind them.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    controls::Intent,
    guns::{Arsenal, Doing, LIFTER, Shooting},
    harm::{How, Hurt, Layer},
    player::Player,
    sound::{Play, Sound},
    tuning::Tuning,
    walker::{Walker, Walking},
};

/// How far hands reach, m.
const ARMS: f32 = 2.5;

#[derive(Component, Default, Debug)]
pub struct Lifter {
    held: Option<Held>,
    /// What the hands could take now: for the hint on screen.
    pub reaching: Option<Entity>,
    /// Where the lifter's beam ends, while it pulls or holds.
    pub beam: Option<Vec3>,
    /// Counts the times it kicked: for its light and its jolt.
    pub kicks: u32,
    cool: f32,
}

#[derive(Debug, Clone, Copy)]
struct Held {
    body: Entity,
    by_hand: bool,
    /// How it was turned to the holder.
    turn: Quat,
    out: f32,
    layers: CollisionLayers,
    /// Seconds it has been out of place: behind a wall.
    astray: f32,
}

impl Lifter {
    /// What is in the hands, so that they can't hold a gun.
    pub fn carries(&self) -> Option<Entity> {
        self.held.filter(|h| h.by_hand).map(|h| h.body)
    }

    pub fn holds(&self) -> Option<Entity> {
        self.held.map(|h| h.body)
    }
}

pub struct LiftPlugin;

impl Plugin for LiftPlugin {
    fn build(&self, app: &mut App) {
        // The guns look first: the click that throws a crate is no shot.
        app.add_systems(FixedUpdate, lift.after(Walking).after(Shooting));
    }
}

fn lift(
    mut commands: Commands,
    time: Res<Time>,
    gravity: Res<Gravity>,
    tuning: Res<Tuning>,
    spatial: SpatialQuery,
    owners: Query<&ColliderOf>,
    mut players: Query<(Entity, &Player, &Intent, &mut Walker, &Transform, &Arsenal, &mut Lifter)>,
    mut bodies: Query<(&RigidBody, &ComputedMass, &ColliderAabb, &CollisionLayers, Forces), Without<Walker>>,
    mut hurts: MessageWriter<Hurt>,
    mut plays: MessageWriter<Play>,
) {
    let dt = time.delta_secs();
    let spec = &tuning.lift;
    for (entity, player, intent, mut walker, transform, arsenal, mut lifter) in &mut players {
        let lifter = &mut *lifter;
        lifter.cool -= dt;
        lifter.reaching = None;
        lifter.beam = None;
        let armed = arsenal.held == LIFTER && !matches!(arsenal.doing, Doing::Stow(..));
        let eye = player.eye(&walker, transform.translation);
        let aim = player.aim();
        let ahead = aim * Vec3::NEG_Z;

        let mut let_go = None;
        if let Some(held) = &mut lifter.held {
            let Ok((_, mass, aabb, _, mut forces)) = bodies.get_mut(held.body) else {
                // Broken or gone up in somebody's hands.
                lifter.held = None;
                walker.ignore = None;
                continue;
            };
            let mass = mass.value();
            let radius = (aabb.max - aabb.min).length() * 0.29;
            let limb = held.layers.memberships.has_all(Layer::Ragdoll);
            let want_out = if held.by_hand { 0.55 + radius } else { 1.5 + radius };
            held.out += (want_out - held.out) * (1.0 - (-8.0 * dt).exp());
            let feet = walker.feet(transform.translation).y;
            let mut target = eye + ahead * held.out - Vec3::Y * if held.by_hand { 0.18 } else { 0.05 };
            target.y = target.y.max(feet + 0.1);

            // As fast as needed, but no harder than it can.
            let strength = if held.by_hand { 900.0 } else { spec.force } + if limb { 1500.0 } else { 0.0 };
            let to = target - forces.position();
            let velocity = (to * 14.0).clamp_length_max(13.0) + walker.velocity * 0.6;
            let change = (velocity - forces.linear_velocity()).clamp_length_max(strength / mass * dt);
            *forces.linear_velocity_mut() += change - gravity.0 * dt;
            if !limb {
                let want = Quat::from_rotation_y(player.yaw) * held.turn;
                let mut off = want * forces.rotation().inverse();
                if off.w < 0.0 {
                    off = -off;
                }
                let spin = off.to_scaled_axis() * 11.0;
                let now = forces.angular_velocity();
                *forces.angular_velocity_mut() = now.lerp(spin.clamp_length_max(9.0), 1.0 - (-14.0 * dt).exp());
            }
            held.astray = if to.length() > 1.1 + radius { held.astray + dt } else { 0.0 };
            if !held.by_hand {
                lifter.beam = Some(forces.position());
            }

            let dead = player.dead.is_some();
            if intent.pulled && !dead {
                let throw = if held.by_hand { (95.0 / mass).clamp(1.5, 12.0) } else { (spec.punch / mass).min(spec.throw) };
                *forces.linear_velocity_mut() = ahead * throw + walker.velocity * 0.7 + Vec3::Y * if held.by_hand { 1.2 } else { 0.0 };
                plays.write(Play::here(if held.by_hand { Sound::Rustle } else { Sound::Punt }).gain(0.9));
                lifter.kicks += !held.by_hand as u32;
                lifter.cool = 0.35;
                let_go = Some(*held);
            } else if intent.grab || dead || held.astray > 0.45 || (!held.by_hand && (!armed || intent.aimed)) {
                // Set down, not dropped at a run.
                let slow = forces.linear_velocity().clamp_length_max(3.5);
                *forces.linear_velocity_mut() = slow;
                if !held.by_hand {
                    plays.write(Play::here(Sound::Hum).gain(0.3).pitch(0.7));
                }
                lifter.cool = 0.25;
                let_go = Some(*held);
            }
        }
        if let Some(held) = let_go {
            commands.entity(held.body).insert(held.layers);
            lifter.held = None;
            walker.ignore = None;
        }
        if lifter.held.is_some() || lifter.cool > 0.0 || player.dead.is_some() {
            continue;
        }

        // What is before the eye? A thick ray: nobody aims at a can.
        let Ok(dir) = Dir3::new(ahead) else { continue };
        let reach = if armed { spec.reach } else { ARMS };
        let filter = SpatialQueryFilter::from_mask([Layer::Static, Layer::Prop, Layer::Ragdoll, Layer::Foe]).with_excluded_entities([entity]);
        let look = |thick: f32| spatial.cast_shape(&Collider::sphere(thick), eye, Quat::IDENTITY, dir, &ShapeCastConfig::from_max_distance(reach), &filter);
        let loose = |hit: &ShapeHitData| owners.get(hit.entity).ok().map(|of| of.body).filter(|b| bodies.get(*b).is_ok_and(|b| b.0.is_dynamic()));
        let hit = [0.02, 0.14, if armed { 0.35 } else { 0.14 }].into_iter().filter_map(look).find(|h| loose(h).is_some() || h.distance < 0.05);

        // The lifter's kick reaches people, too.
        if armed && intent.pulled {
            lifter.kicks += 1;
            lifter.cool = 0.4;
            plays.write(Play::here(Sound::Punt).gain(0.8));
            if let Some(hit) = look(0.25).filter(|h| h.distance < 9.0)
                && let Ok(of) = owners.get(hit.entity)
            {
                let push = ahead * spec.punch * 0.55 + Vec3::Y * spec.punch * 0.08;
                let mass = bodies.get(of.body).map_or(80.0, |b| b.1.value());
                hurts.write(Hurt { body: of.body, part: hit.entity, amount: 40.0, push: push.clamp_length_max(mass * spec.throw), at: hit.point1, by: Some(entity), how: How::Blast });
            }
            continue;
        }
        let Some(hit) = hit else { continue };
        let Some(body) = loose(&hit) else { continue };
        let Ok((_, mass, aabb, layers, mut forces)) = bodies.get_mut(body) else { continue };
        let limb = layers.memberships.has_all(Layer::Ragdoll);
        let mass = mass.value();
        let near = hit.distance < ARMS;
        let by_hand = near && mass <= 45.0;
        lifter.reaching = by_hand.then_some(body);
        let takes = if intent.grab && by_hand {
            Some(true)
        } else if armed && intent.aim && mass <= spec.most {
            let radius = (aabb.max - aabb.min).length() * 0.29;
            lifter.beam = Some(hit.point1);
            if hit.distance < 2.6 + radius {
                Some(false)
            } else {
                // Come here: heavy things take longer.
                let to = eye + ahead * 1.6 - forces.position();
                let rate = (spec.force / mass).clamp(6.0, 55.0);
                let velocity = to.normalize_or_zero() * (to.length() * 3.0).clamp(3.0, 15.0);
                let change = (velocity - forces.linear_velocity()).clamp_length_max(rate * dt);
                *forces.linear_velocity_mut() += change - gravity.0 * dt;
                None
            }
        } else {
            None
        };
        if let Some(by_hand) = takes {
            lifter.held = Some(Held { body, by_hand, turn: Quat::from_rotation_y(-player.yaw) * forces.rotation(), out: (forces.position() - eye).length(), layers: *layers, astray: 0.0 });
            walker.ignore = Some(body);
            if !limb {
                commands.entity(body).insert(Layer::held());
            }
            plays.write(Play::here(if by_hand { Sound::Rustle } else { Sound::Hum }).gain(0.6));
        }
    }
}
