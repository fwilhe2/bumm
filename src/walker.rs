//! Anybody on two feet: the player and the opponents alike. A capsule that
//! goes where it wants to ([`Walker::wish`]), slides along walls, climbs
//! steps, and shoves what is in the way as hard as a person can, not
//! harder: a crate slides, a block of concrete does not.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    harm::Layer,
    tuning::Tuning,
};

/// How high a step can be taken without jumping, m.
const STEP: f32 = 0.42;
/// The steepest ground one can stand on: the normal's y.
const STEEP: f32 = 0.68;

#[derive(Component, Debug)]
#[require(RigidBody::Kinematic, CustomPositionIntegration, LinearVelocity, TransformInterpolation)]
pub struct Walker {
    /// Where to and how fast, m/s, flat.
    pub wish: Vec3,
    /// Asked for by whoever steers; done when the feet are on the ground.
    pub jump: bool,
    pub crouch: bool,

    pub velocity: Vec3,
    pub grounded: bool,
    /// What it stands on, and where.
    pub ground: Option<(Entity, Vec3)>,
    /// How tall it is now, and standing and crouched, m.
    pub height: f32,
    pub tall: (f32, f32),
    pub radius: f32,
    /// How fast it hit the ground in this step, m/s.
    pub landed: f32,
    /// How far it has walked, m: for footsteps and the swing of a gun.
    pub strode: f32,
    /// What it carries, to walk through.
    pub ignore: Option<Entity>,
    shoves: Vec<Shove>,
}

#[derive(Debug)]
struct Shove {
    collider: Entity,
    at: Vec3,
    dir: Vec3,
    speed: f32,
}

impl Walker {
    pub fn new(stand: f32, crouched: f32, radius: f32) -> Self {
        Self {
            wish: Vec3::ZERO,
            jump: false,
            crouch: false,
            velocity: Vec3::ZERO,
            grounded: false,
            ground: None,
            height: stand,
            tall: (stand, crouched),
            radius,
            landed: 0.0,
            strode: 0.0,
            ignore: None,
            shoves: Vec::new(),
        }
    }

    pub fn collider(&self) -> Collider {
        Collider::capsule(self.radius, self.height - 2.0 * self.radius)
    }

    /// The feet, given the middle of the capsule.
    pub fn feet(&self, middle: Vec3) -> Vec3 {
        middle - Vec3::Y * self.height / 2.0
    }

    /// 0 standing, 1 crouched.
    pub fn crouched(&self) -> f32 {
        (self.tall.0 - self.height) / (self.tall.0 - self.tall.1)
    }
}

/// Everybody's steps are taken in here, in `FixedUpdate`.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Walking;

pub struct WalkerPlugin;

impl Plugin for WalkerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, (stoop, walk, shove).chain().in_set(Walking));
    }
}

fn around(entity: Entity, walker: &Walker) -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::Static, Layer::Prop, Layer::Player, Layer::Foe]).with_excluded_entities([Some(entity), walker.ignore].into_iter().flatten())
}

/// Down on the knees and up again, if there is room to.
fn stoop(mut commands: Commands, time: Res<Time>, space: MoveAndSlide, mut walkers: Query<(Entity, &mut Walker, &mut Transform)>) {
    for (entity, mut walker, mut transform) in &mut walkers {
        let to = if walker.crouch { walker.tall.1 } else { walker.tall.0 };
        let mut change = (to - walker.height).clamp(-4.5 * time.delta_secs(), 3.6 * time.delta_secs());
        if change.abs() < 1e-4 {
            continue;
        }
        if change > 0.0 {
            let shape = walker.collider();
            if let Some(hit) = space.cast_move(&shape, transform.translation, Quat::IDENTITY, Vec3::Y * change, 0.01, &around(entity, &walker)) {
                change = change.min(hit.distance);
            }
        }
        if change.abs() < 1e-4 {
            continue;
        }
        walker.height += change;
        transform.translation.y += change / 2.0;
        commands.entity(entity).insert(walker.collider());
    }
}

fn walk(time: Res<Time>, gravity: Res<Gravity>, tuning: Res<Tuning>, space: MoveAndSlide, mut walkers: Query<(Entity, &mut Walker, &mut Transform, &mut LinearVelocity)>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let spec = &tuning.walk;
    let config = MoveAndSlideConfig::default();
    let skin = config.skin_width;
    for (entity, mut walker, mut transform, mut moving) in &mut walkers {
        let walker = &mut *walker;
        let filter = around(entity, walker);
        let shape = walker.collider();
        let start = transform.translation;
        let stood = walker.grounded;
        walker.shoves.clear();
        walker.landed = 0.0;

        // The legs push toward the pace asked for; in the air there is
        // little to push against.
        let mut flat = walker.velocity.with_y(0.0);
        let grip = if stood { spec.grip } else { spec.air_grip };
        flat += (walker.wish.with_y(0.0) - flat).clamp_length_max(grip * dt);
        let mut up = walker.velocity.y;
        let leaps = stood && walker.jump;
        walker.jump = false;
        if leaps {
            up = spec.jump;
        } else if stood {
            up = 0.0;
        } else {
            up += gravity.0.y * spec.weight * dt;
        }

        let mut shoves = Vec::new();
        let mut ceiling = false;
        let mut slide = |from: Vec3, velocity: Vec3, shoves: &mut Vec<Shove>| {
            space.move_and_slide(&shape, from, Quat::IDENTITY, velocity, time.delta(), &config, &filter, |hit| {
                let normal = **hit.normal;
                ceiling |= normal.y < -0.5;
                if normal.y < STEEP && normal.y > -0.5 {
                    let dir = -normal.with_y(0.0).normalize_or_zero();
                    let speed = velocity.dot(dir);
                    if speed > 0.05 {
                        shoves.push(Shove { collider: hit.entity, at: hit.point, dir, speed });
                    }
                    // Too steep to walk up is a wall.
                    if stood && normal.y > 0.02
                        && let Ok(wall) = Dir3::new(normal.with_y(0.0))
                    {
                        *hit.normal = wall;
                    }
                }
                MoveAndSlideHitResponse::Accept
            })
        };

        let moved = slide(start, Vec3::new(flat.x, up, flat.z), &mut shoves);
        let mut end = moved.position;
        let asked = flat.length() * dt;
        if stood && !leaps && asked > 0.002 {
            let gained = |p: Vec3| (p - start).with_y(0.0).dot(flat.normalize_or_zero());
            if gained(end) < 0.8 * asked {
                // Something in the way: is it only a step? Up, on, down.
                let rise = space.cast_move(&shape, start, Quat::IDENTITY, Vec3::Y * STEP, skin, &filter).map_or(STEP, |h| h.distance);
                let mut unused = Vec::new();
                let over = slide(start + Vec3::Y * rise, flat, &mut unused).position;
                if gained(over) > gained(end) + 0.2 * asked
                    && let Some(down) = space.cast_move(&shape, over, Quat::IDENTITY, Vec3::NEG_Y * (rise + 0.05), skin, &filter)
                    && down.normal1.y > 0.5
                {
                    end = over - Vec3::Y * down.distance;
                    shoves.clear();
                }
            }
        }
        if ceiling && up > 0.0 {
            up = 0.0;
        }

        // The ground: near enough to stand on, or to follow down a step.
        let reach = if stood && !leaps { STEP } else { 0.05 };
        let below = if leaps || up > 0.5 { None } else { space.cast_move(&shape, end, Quat::IDENTITY, Vec3::NEG_Y * reach, skin, &filter) };
        walker.ground = None;
        walker.grounded = false;
        if let Some(hit) = below
            && (hit.normal1.y > STEEP || (stood && hit.normal1.y > 0.3))
        {
            end.y -= hit.distance;
            walker.grounded = true;
            walker.ground = Some((hit.entity, hit.point1));
            if !stood {
                walker.landed = -up;
            }
            up = 0.0;
        }

        let went = (end - start) / dt;
        // Stopped by a wall, one is stopped; but a step up is no loss.
        let kept = went.with_y(0.0).clamp_length_max(flat.length());
        walker.velocity = Vec3::new(kept.x, up, kept.z);
        if walker.grounded {
            walker.strode += kept.length() * dt;
        }
        walker.shoves = shoves;
        transform.translation = end;
        moving.0 = walker.velocity;
    }
}

/// Pushes what was walked into, and weighs on what is stood on: a seesaw
/// goes down.
fn shove(time: Res<Time>, tuning: Res<Tuning>, gravity: Res<Gravity>, walkers: Query<&Walker>, owners: Query<&ColliderOf>, mut bodies: Query<(&RigidBody, &ComputedMass, Forces), Without<Walker>>) {
    let dt = time.delta_secs();
    for walker in &walkers {
        for shove in &walker.shoves {
            let Ok(of) = owners.get(shove.collider) else { continue };
            let Ok((RigidBody::Dynamic, mass, mut forces)) = bodies.get_mut(of.body) else { continue };
            let missing = shove.speed - forces.linear_velocity().dot(shove.dir);
            if missing > 0.0 {
                let impulse = (mass.value() * missing).min(tuning.walk.shove * dt);
                forces.apply_linear_impulse_at_point(shove.dir * impulse, shove.at);
            }
        }
        if let Some((ground, at)) = walker.ground
            && let Ok(of) = owners.get(ground)
            && let Ok((RigidBody::Dynamic, _, mut forces)) = bodies.get_mut(of.body)
        {
            // Asleep, it already knows about the weight.
            forces.non_waking().apply_force_at_point(gravity.0 * 80.0, at);
        }
    }
}
