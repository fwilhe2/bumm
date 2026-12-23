//! What hits what, and how hard: collision layers, what things are made of,
//! and the three ways to be hurt. Bullets, blasts and flying crates all end
//! in a [`Hurt`]; whoever can be hurt reads those.

use std::collections::HashMap;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    sound::{Play, Sound},
    tuning::Tuning,
    walker::Walker,
};

#[derive(PhysicsLayer, Default, Clone, Copy, Debug)]
pub enum Layer {
    #[default]
    Static,
    /// Everything loose that weighs something.
    Prop,
    Player,
    /// An opponent's capsule, for bumping into; bullets go for `Hitbox`.
    Foe,
    /// An opponent's head, arms, legs: only bullets see them.
    Hitbox,
    Ragdoll,
    /// Cases, shards, splinters: they fall and lie about, no more.
    Debris,
}

impl Layer {
    pub fn fixed() -> CollisionLayers {
        CollisionLayers::new(Layer::Static, LayerMask::ALL)
    }
    pub fn prop() -> CollisionLayers {
        CollisionLayers::new(Layer::Prop, LayerMask::ALL)
    }
    /// A prop in somebody's hands: it goes through whoever holds it.
    pub fn held() -> CollisionLayers {
        CollisionLayers::new(Layer::Prop, [Layer::Static, Layer::Prop, Layer::Foe, Layer::Ragdoll, Layer::Debris])
    }
    pub fn player() -> CollisionLayers {
        CollisionLayers::new(Layer::Player, [Layer::Static, Layer::Prop, Layer::Foe])
    }
    pub fn foe() -> CollisionLayers {
        CollisionLayers::new(Layer::Foe, [Layer::Static, Layer::Prop, Layer::Player, Layer::Foe])
    }
    pub fn hitbox() -> CollisionLayers {
        CollisionLayers::new(Layer::Hitbox, LayerMask::NONE)
    }
    /// Limbs go through each other: joints and contacts would fight.
    pub fn ragdoll() -> CollisionLayers {
        CollisionLayers::new(Layer::Ragdoll, [Layer::Static, Layer::Prop])
    }
    pub fn debris() -> CollisionLayers {
        CollisionLayers::new(Layer::Debris, [Layer::Static, Layer::Prop])
    }
    /// What a bullet can hit.
    pub fn shot_at() -> SpatialQueryFilter {
        SpatialQueryFilter::from_mask([Layer::Static, Layer::Prop, Layer::Player, Layer::Hitbox, Layer::Ragdoll])
    }
    /// What hides somebody.
    pub fn opaque() -> SpatialQueryFilter {
        SpatialQueryFilter::from_mask([Layer::Static, Layer::Prop])
    }
}

/// What something is made of, to a bullet and to the ear.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Surface {
    Concrete,
    Dirt,
    Wood,
    Steel,
    Glass,
    Flesh,
    Rubber,
    Fruit,
}

impl Surface {
    /// What a bullet loses to a metre of it, J. Roughly from tables: a
    /// 9 mm goes through 12 cm of pine, 40 cm of flesh, 2 mm of steel.
    pub fn resistance(self) -> f32 {
        match self {
            Surface::Concrete => 55_000.0,
            Surface::Dirt => 9_000.0,
            Surface::Wood => 4_500.0,
            Surface::Steel => 230_000.0,
            Surface::Glass => 6_000.0,
            Surface::Flesh => 1_900.0,
            Surface::Rubber => 3_000.0,
            Surface::Fruit => 900.0,
        }
    }

    /// The sine of the flattest angle a bullet still bites at; flatter, it
    /// may glance off.
    pub fn glances_below(self) -> f32 {
        match self {
            Surface::Steel => 0.42,
            Surface::Concrete => 0.26,
            Surface::Dirt => 0.10,
            _ => 0.0,
        }
    }
}

/// On a collider: its material, and how thick its wall is where it is
/// hollow. Without one, things count as concrete all through.
#[derive(Component, Clone, Copy, Debug)]
pub struct Solid {
    pub surface: Surface,
    pub wall: Option<f32>,
}

impl Solid {
    pub fn of(surface: Surface) -> Self {
        Self { surface, wall: None }
    }
    pub fn hollow(surface: Surface, wall: f32) -> Self {
        Self { surface, wall: Some(wall) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    Bullet,
    Blast,
    /// Something ran into it, or it into something: how fast, m/s.
    Knock(f32),
}

/// Something was hit. The push has yet to be given, see [`push`].
#[derive(Message, Clone, Debug)]
pub struct Hurt {
    pub body: Entity,
    /// The collider that was hit: which limb.
    pub part: Entity,
    /// Out of a person's 100.
    pub amount: f32,
    /// N s.
    pub push: Vec3,
    pub at: Vec3,
    pub by: Option<Entity>,
    pub how: How,
}

/// An explosion; strength 1 is a drum of petrol, 0.55 a hand grenade.
#[derive(Message, Clone, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub strength: f32,
    pub by: Option<Entity>,
}

impl Blast {
    pub fn radius(&self) -> f32 {
        9.0 * self.strength.cbrt()
    }
}

/// Something that can be heard by opponents, and from how far, m.
#[derive(Message, Clone, Copy, Debug)]
pub struct Noise {
    pub at: Vec3,
    pub reach: f32,
}

pub struct HarmPlugin;

/// Reads the messages of this step and turns them into pushes and damage.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Harming;

impl Plugin for HarmPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Hurt>()
            .add_message::<Blast>()
            .add_message::<Noise>()
            .add_systems(FixedUpdate, (blast, push).chain().in_set(Harming))
            .add_systems(FixedLast, knocks);
    }
}

/// Whatever is near a blast is thrown and hurt, less behind a wall.
fn blast(
    mut blasts: MessageReader<Blast>,
    spatial: SpatialQuery,
    owners: Query<&ColliderOf>,
    bodies: Query<(&Position, &ComputedMass, &ColliderAabb, Has<Walker>)>,
    tuning: Res<Tuning>,
    mut hurts: MessageWriter<Hurt>,
    mut noises: MessageWriter<Noise>,
) {
    for blast in blasts.read() {
        noises.write(Noise { at: blast.at, reach: 120.0 });
        let radius = blast.radius();
        let around = SpatialQueryFilter::from_mask([Layer::Prop, Layer::Player, Layer::Foe, Layer::Ragdoll, Layer::Debris]);
        let mut found: HashMap<Entity, Entity> = HashMap::new();
        for part in spatial.shape_intersections(&Collider::sphere(radius), blast.at, Quat::IDENTITY, &around) {
            if let Ok(of) = owners.get(part) {
                found.entry(of.body).or_insert(part);
            }
        }
        for (body, part) in found {
            let Ok((pos, mass, aabb, walks)) = bodies.get(body) else { continue };
            let to = pos.0 - blast.at;
            let far = to.length();
            let near = (1.0 - far / radius).clamp(0.0, 1.0);
            let Ok(dir) = Dir3::new(to) else { continue };
            let sheltered = far > 0.3 && spatial.cast_ray(blast.at, dir, far - 0.2, true, &SpatialQueryFilter::from_mask(Layer::Static)).is_some();
            let open = if sheltered { 0.12 } else { 1.0 };
            // The pressure works on the side that faces it: big light
            // things fly furthest. Nothing leaves faster than 28 m/s.
            let size = aabb.max - aabb.min;
            let area = (size.x * size.y + size.y * size.z + size.z * size.x) / 3.0;
            let mass = if walks { 80.0 } else { mass.value() };
            let impulse = (1500.0 * tuning.world.blast * blast.strength * near.powf(1.4) * area.max(0.02)).min(mass * 28.0) * open;
            hurts.write(Hurt {
                body,
                part,
                amount: 190.0 * blast.strength * near.powf(1.4) * open,
                push: (*dir + Vec3::Y * 0.4) * impulse,
                // A little off the middle, so things tumble.
                at: pos.0 - *dir * 0.1 - Vec3::Y * 0.12 * size.y,
                by: blast.by,
                how: How::Blast,
            });
        }
    }
}

/// Gives loose bodies the push they were hit with.
fn push(mut hurts: MessageReader<Hurt>, mut bodies: Query<(&RigidBody, Forces)>) {
    for hurt in hurts.read() {
        if hurt.push != Vec3::ZERO
            && let Ok((RigidBody::Dynamic, mut forces)) = bodies.get_mut(hurt.body)
        {
            forces.apply_linear_impulse_at_point(hurt.push, hurt.at);
        }
    }
}

/// Things that ran into each other in this step: the sound of it, and the
/// harm.
fn knocks(
    mut starts: MessageReader<CollisionStart>,
    collisions: Collisions,
    bodies: Query<(&RigidBody, &ComputedMass, Option<&Walker>)>,
    solids: Query<&Solid>,
    mut hurts: MessageWriter<Hurt>,
    mut plays: MessageWriter<Play>,
    mut noises: MessageWriter<Noise>,
) {
    // A wall of bricks coming down is a few loud knocks, not two hundred.
    let mut heard = 0;
    for start in starts.read() {
        let (Some(a), Some(b)) = (start.body1, start.body2) else { continue };
        let Some(pair) = collisions.get(start.collider1, start.collider2) else { continue };
        let Some((point, normal)) = pair.manifolds.iter().flat_map(|m| m.points.iter().map(|p| (p, m.normal))).min_by(|a, b| a.0.normal_speed.total_cmp(&b.0.normal_speed)) else { continue };
        let speed = -point.normal_speed;
        if speed < 0.6 {
            continue;
        }
        let Ok([one, two]) = bodies.get_many([a, b]) else { continue };
        let mass = |(kind, mass, _): (&RigidBody, &ComputedMass, Option<&Walker>)| if kind.is_dynamic() { mass.value() } else { f32::INFINITY };
        let (ma, mb) = (mass(one), mass(two));
        let lighter = ma.min(mb);
        if !lighter.is_finite() {
            continue;
        }
        let reduced = if ma.max(mb).is_finite() { ma * mb / (ma + mb) } else { lighter };
        for (body, part, walker, away) in [(a, start.collider1, one.2, normal), (b, start.collider2, two.2, -normal)] {
            // Somebody walking into a crate is not hit by it: only what
            // the crate itself brings along counts.
            let speed = walker.map_or(speed, |w| speed - w.velocity.dot(away).max(0.0));
            let energy = 0.5 * reduced * speed * speed;
            if speed > 2.0 {
                // What breaks goes by the speed; people take a knock of
                // 45 J without a scratch.
                hurts.write(Hurt { body, part, amount: (energy - 45.0).max(0.0) / 12.0, push: -away * reduced * speed * if walker.is_some() { 1.0 } else { 0.0 }, at: point.point, by: None, how: How::Knock(speed) });
            }
        }
        if heard < 6 {
            heard += 1;
            let kind = |part: Entity| solids.get(part).map_or(Surface::Concrete, |s| s.surface);
            let (s1, s2) = (kind(start.collider1), kind(start.collider2));
            // The livelier of the two is heard.
            let rank = |s: Surface| match s {
                Surface::Concrete | Surface::Dirt => 0,
                Surface::Flesh | Surface::Rubber | Surface::Fruit => 1,
                Surface::Wood => 2,
                Surface::Glass => 3,
                Surface::Steel => 4,
            };
            let surface = if rank(s1) >= rank(s2) { s1 } else { s2 };
            let gain = (speed / 9.0).min(1.0) * (lighter / 14.0).powf(0.35).min(1.6);
            if lighter < 0.1 {
                plays.write(Play::at(Sound::Case, point.point).gain(0.12 + 0.10 * speed.min(4.0)));
            } else {
                // Big things sound lower.
                plays.write(Play::at(Sound::Knock(surface), point.point).gain(gain).pitch((18.0 / lighter).powf(0.18).clamp(0.6, 1.9)));
                if speed > 3.0 && lighter > 4.0 {
                    noises.write(Noise { at: point.point, reach: 18.0 });
                }
            }
        }
    }
}
