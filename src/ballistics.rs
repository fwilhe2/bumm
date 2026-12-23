//! Bullets: things that fly. They take their time, fall, slow down in the
//! air, go through a plank or a man and come out slower on the other side,
//! and glance off steel and concrete at a flat angle.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    harm::{Harming, How, Hurt, Layer, Solid, Surface},
    tools::Dice,
    tuning::Tuning,
    walker::Walking,
};

#[derive(Clone, Debug)]
pub struct Bullet {
    pub by: Entity,
    pub at: Vec3,
    /// Where it was a step ago, to draw it in between.
    pub before: Vec3,
    pub velocity: Vec3,
    pub mass: f32,
    pub drag: f32,
    pub tracer: bool,
    /// How far it has come, m.
    pub flown: f32,
    /// Its speed at the muzzle, m/s.
    speed: f32,
}

impl Bullet {
    pub fn new(by: Entity, at: Vec3, velocity: Vec3, mass: f32, drag: f32, tracer: bool) -> Self {
        Self { by, at, before: at, velocity, mass, drag, tracer, flown: 0.0, speed: velocity.length() }
    }

    pub fn energy(&self) -> f32 {
        0.5 * self.mass * self.velocity.length_squared()
    }
}

/// All that are in the air.
#[derive(Resource, Default)]
pub struct Bullets(pub Vec<Bullet>);

/// A bullet struck something, came out of it, or glanced off.
#[derive(Message, Clone, Debug)]
pub struct Impact {
    pub at: Vec3,
    pub normal: Vec3,
    /// Which way the bullet flew.
    pub dir: Vec3,
    /// The collider.
    pub on: Entity,
    pub surface: Surface,
    pub energy: f32,
    pub kind: Struck,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Struck {
    Entry,
    Exit,
    Glance,
}

/// A person's 100 against a bullet of this many joules: about a third for
/// a pistol's, two thirds for a carbine's, all for a rifle's.
pub fn wound(energy: f32) -> f32 {
    100.0 * (energy / 3000.0).max(0.0).powf(0.6)
}

pub struct BallisticsPlugin;

impl Plugin for BallisticsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bullets>().add_message::<Impact>().add_systems(FixedUpdate, fly.after(Walking).after(crate::guns::Shooting).before(Harming));
    }
}

fn fly(
    time: Res<Time>,
    gravity: Res<Gravity>,
    tuning: Res<Tuning>,
    spatial: SpatialQuery,
    owners: Query<&ColliderOf>,
    solids: Query<&Solid>,
    mut bullets: ResMut<Bullets>,
    mut impacts: MessageWriter<Impact>,
    mut hurts: MessageWriter<Hurt>,
    mut dice: Local<Dice>,
) {
    let dt = time.delta_secs();
    let filter = Layer::shot_at();
    bullets.0.retain_mut(|bullet| {
        bullet.before = bullet.at;
        let mut left = dt;
        // What it went through in this step is behind it.
        let mut behind: Option<Entity> = None;
        for _ in 0..8 {
            let speed = bullet.velocity.length();
            let Ok(dir) = Dir3::new(bullet.velocity) else { return false };
            let reach = speed * left;
            let mine = |part: Entity| owners.get(part).is_ok_and(|of| of.body == bullet.by);
            let Some(hit) = spatial.cast_ray_predicate(bullet.at, dir, reach, true, &filter, &|part| Some(part) != behind && !mine(part)) else {
                bullet.at += *dir * reach;
                bullet.flown += reach;
                break;
            };
            let point = bullet.at + *dir * hit.distance;
            bullet.flown += hit.distance;
            left *= 1.0 - (hit.distance / reach.max(1e-6)).min(1.0);
            // The air on the way there.
            bullet.velocity *= 1.0 / (1.0 + bullet.drag * hit.distance);
            let speed = bullet.velocity.length();
            let energy = bullet.energy();
            let solid = solids.get(hit.entity).copied().unwrap_or(Solid::of(Surface::Concrete));
            let surface = solid.surface;
            let body = owners.get(hit.entity).map_or(hit.entity, |of| of.body);
            let push = tuning.world.bullet_push;
            let mut hurt = |amount: f32, push: Vec3| {
                hurts.write(Hurt { body, part: hit.entity, amount, push, at: point, by: Some(bullet.by), how: How::Bullet });
            };

            let steep = -dir.dot(hit.normal);
            if steep > 0.0 && steep < surface.glances_below() && dice.unit() < 0.85 {
                let off = (*dir - 2.0 * dir.dot(hit.normal) * hit.normal).normalize();
                // Flatter than it came, and not quite where it should.
                let off = (off - hit.normal * steep * 0.5 + dice.ball() * 0.06).normalize();
                let off = if off.dot(hit.normal) < 0.02 { (off + hit.normal * 0.05).normalize() } else { off };
                impacts.write(Impact { at: point, normal: hit.normal, dir: *dir, on: hit.entity, surface, energy, kind: Struck::Glance });
                let after = off * speed * (0.75 - 0.9 * steep).max(0.3);
                hurt(wound(energy) * 0.3, (bullet.velocity - after) * bullet.mass * push);
                bullet.velocity = after;
                bullet.at = point + hit.normal * 0.004;
                behind = None;
                continue;
            }

            impacts.write(Impact { at: point, normal: hit.normal, dir: *dir, on: hit.entity, surface, energy, kind: Struck::Entry });
            // How deep it could go, and where it would come out: a ray back
            // from there.
            let resistance = surface.resistance();
            let deepest = if solid.wall.is_some() { 4.0 } else { energy / resistance };
            let far = point + *dir * deepest;
            let out = spatial.cast_ray_predicate(far, -dir, deepest, true, &filter, &|part| part == hit.entity);
            let through = out.filter(|o| o.distance > 0.0).map(|o| (deepest - o.distance, o.normal));
            let spent = match (through, solid.wall) {
                (Some(_), Some(wall)) => 2.0 * wall * resistance / steep.max(0.25),
                (Some((thick, _)), None) => thick * resistance,
                (None, _) => f32::INFINITY,
            };
            let left_over = energy - spent;
            if left_over < 0.06 * energy {
                hurt(wound(energy), bullet.velocity * bullet.mass * push);
                bullet.at = point;
                return false;
            }
            let (thick, normal) = through.unwrap();
            let slower = (left_over / energy).sqrt();
            let after = ((*dir + dice.ball() * 0.05 * (1.0 - slower)).normalize()) * speed * slower;
            hurt(wound(energy), (bullet.velocity - after) * bullet.mass * push);
            bullet.velocity = after;
            bullet.at = point + *dir * thick;
            impacts.write(Impact { at: bullet.at, normal, dir: *dir, on: hit.entity, surface, energy: left_over, kind: Struck::Exit });
            behind = Some(hit.entity);
        }
        bullet.velocity *= 1.0 / (1.0 + bullet.drag * bullet.velocity.length() * left);
        bullet.velocity += gravity.0 * dt;
        bullet.flown < 900.0 && bullet.velocity.length() > 0.12 * bullet.speed && bullet.at.y > -5.0
    });
}
