//! The opponents: soldiers who walk about their post, look into noises,
//! and shoot at the player with the same carbine and the same bullets.
//! How that looks is in `figure`, and in `people`. Shot, they fall as a ragdoll, from
//! whatever they were doing.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    ballistics::Bullets,
    guns::{CARBINE, Fired, Shooting},
    figure::{self, ARMS, Act, BODY, CHEST, GUN, HEAD, LEGS, MAGAZINE, PELVIS, SHIN, THIGH, part},
    harm::{Harming, How, Hurt, Layer, Noise, Solid, Surface},
    items,
    look::{Drawn, Finish, Model},
    mission::Mission,
    player::Player,
    props::Loose,
    shapes::Shape,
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
    /// How far from here they go at most, m.
    pub leash: f32,
    /// Nobody comes before this flag is up.
    pub waits: Option<&'static str>,
    /// Only one ever comes, who leaves something behind; and whether that
    /// has happened.
    pub once: bool,
    pub fallen: bool,
}

impl Default for Post {
    fn default() -> Self {
        Self { guard: None, vacant: 0.0, leash: f32::MAX, waits: None, once: false, fallen: false }
    }
}

#[derive(Component)]
pub struct Foe {
    pub health: f32,
    pub post: Vec3,
    leash: f32,
    /// Where they look, and how fast that turns, rad and rad/s.
    pub yaw: f32,
    spin: f32,
    pitch: f32,
    /// The way they go now, m/s: nobody is off at once.
    going: Vec3,
    /// How sure they are of having seen the player, 0 to 1.
    pub notice: f32,
    /// Where the player was last, and how long ago.
    pub last: Option<(Vec3, f32)>,
    goal: Vec3,
    think: f32,
    /// How far off they aim, degrees.
    error: f32,
    wander: Vec2,
    burst: u32,
    cool: f32,
    rounds: u32,
    /// Seconds left of changing the magazine.
    reload: f32,
    side: f32,
    /// Thrown by the last hit.
    push: Vec3,
    dice: Dice,
}

/// A part that bullets hit.
#[derive(Component, Clone, Copy)]
pub enum Zone {
    Head,
    Chest,
    Legs,
}

impl Zone {
    /// How much worse a hit is than in the chest.
    fn scale(self) -> f32 {
        match self {
            Zone::Head => 4.0,
            Zone::Chest => 1.0,
            Zone::Legs => 0.5,
        }
    }

    /// Where it is on somebody whose middle is `down` over the ground.
    pub fn place(self, pose: &figure::Pose, down: Vec3) -> Transform {
        match self {
            Zone::Head => Transform::from_translation(pose[HEAD].translation + Vec3::Y * 0.02 - down),
            Zone::Chest => pose[CHEST].with_translation(pose[CHEST].translation - down),
            Zone::Legs => Transform::from_translation((pose[PELVIS].translation * 0.55).with_x(0.0) - down),
        }
    }
}

/// A part that one sees, by its place in a [`figure::Pose`].
#[derive(Component)]
pub struct Limb(pub usize);

/// Whose body is a real one: `people` moves the parts.
#[derive(Component)]
pub struct Dressed;

/// Somebody fell, and these bodies are what is left, by their place in a
/// [`figure::Pose`].
#[derive(Message)]
pub struct Fallen {
    pub foe: Entity,
    pub pieces: [Option<Entity>; BODY.len()],
}

/// The shade at their feet.
#[derive(Component)]
struct Under;

/// How somebody moves, for the eye alone; the simulation only knows where
/// they are and where they aim.
#[derive(Component, Default)]
pub struct Manner {
    pub velocity: Vec3,
    phase: f32,
    go: f32,
    /// Where the hips point, in the world: standing still, the feet stay
    /// behind until the body has turned too far.
    pub hips: Option<f32>,
    turning: bool,
    raised: f32,
    look: Vec2,
    kick: f32,
    flinch: Vec2,
    flung: Vec2,
    /// All of it together.
    pub act: Act,
}

/// A dead one's body, by when it fell.
#[derive(Component)]
struct Corpse(f32);

/// When it is settled how everybody holds themselves.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Acting;

pub struct FoesPlugin;

impl Plugin for FoesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Fallen>()
            .add_systems(FixedUpdate, (post, see, act).chain().before(Walking).before(Shooting))
            .add_systems(FixedUpdate, suffer.after(Harming))
            .add_systems(Update, (animate.in_set(Acting), clear));
    }
}

/// How long a change of magazines takes, s.
const RELOAD: f32 = 2.6;

pub fn spawn(commands: &mut Commands, at: Vec3, health: f32, seed: u32) -> Entity {
    let walker = Walker::new(1.8, 1.2, 0.3);
    let mut dice = Dice::new(seed);
    let foe = Foe {
        health,
        post: at,
        leash: f32::MAX,
        yaw: dice.unit() * PI * 2.0,
        spin: 0.0,
        pitch: 0.0,
        going: Vec3::ZERO,
        notice: 0.0,
        last: None,
        goal: at,
        think: dice.unit() * 3.0,
        error: 5.0,
        wander: Vec2::ZERO,
        burst: 0,
        cool: 0.0,
        rounds: 30,
        reload: 0.0,
        side: 1.0,
        push: Vec3::ZERO,
        dice,
    };
    let body = (Name::new("Foe"), Loose, foe, Manner::default(), walker.collider(), Transform::from_translation(at + Vec3::Y * 0.92), walker, Layer::foe(), Solid::of(Surface::Flesh), Visibility::default());
    commands
        .spawn(body)
        .with_children(|c| {
            for (i, at) in figure::pose(&Act::default()).into_iter().enumerate() {
                c.spawn((Limb(i), at.with_translation(at.translation - Vec3::Y * 0.9), part(BODY[i]), Visibility::default()));
            }
            // Where no sun gets to, it is this that puts them on the ground.
            let mut shade = Shape::default();
            shade.card([Vec3::new(-0.5, 0.0, 0.5), Vec3::new(0.5, 0.0, 0.5), Vec3::new(0.5, 0.0, -0.5), Vec3::new(-0.5, 0.0, -0.5)], Vec3::ZERO, 0.62);
            c.spawn((Under, Drawn::new(Model::one(Finish::Shade, shade)), Transform::from_xyz(0.0, -0.89, 0.0), Visibility::default()));
            for (zone, high, collider) in [(Zone::Head, 0.74, Collider::sphere(0.125)), (Zone::Chest, 0.29, Collider::capsule(0.19, 0.32)), (Zone::Legs, -0.45, Collider::capsule(0.16, 0.55))] {
                c.spawn((zone, Transform::from_xyz(0.0, high, 0.0), collider, Layer::hitbox(), Solid::of(Surface::Flesh)));
            }
        })
        .id()
}

/// Somebody new comes when the last one has been gone for long enough.
fn post(mut commands: Commands, time: Res<Time>, tuning: Res<Tuning>, mission: Res<Mission>, mut foes: Query<&mut Foe>, mut posts: Query<(&Transform, &mut Post)>, mut seed: Local<u32>) {
    for (at, mut post) in &mut posts {
        if let Some(mut foe) = post.guard.and_then(|g| foes.get_mut(g).ok()) {
            foe.leash = post.leash;
            continue;
        }
        let first = post.guard.is_none();
        if post.once && !first {
            post.fallen = true;
            continue;
        }
        if post.waits.is_some_and(|flag| !mission.up(flag)) {
            continue;
        }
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
            foe.goal = foe.post + (foe.goal - foe.post).with_y(0.0).clamp_length_max(spec.leash.min(foe.leash));
            foe.think = if fights { 1.0 + 1.6 * foe.dice.unit() } else { 3.0 + 5.0 * foe.dice.unit() };
            walker.crouch = fights && foe.dice.unit() < spec.care * 0.6;
        }

        // Round what is in the way: the clearest of a few directions.
        let to = (foe.goal - here).with_y(0.0);
        // Aiming, one does not run.
        let pace = if foe.last.is_none() || walker.crouch { spec.pace } else if fights { spec.run.min(spec.pace * 1.5) } else { spec.run };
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
        // Off gently, and slower toward where they stop.
        let wanted = wish * pace * (to.length() / 1.2).clamp(0.35, 1.0);
        let more = if wanted.length() > foe.going.length() { 5.0 } else { 9.0 };
        foe.going += (wanted - foe.going).clamp_length_max(more * dt);
        walker.wish = foe.going;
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
            // Quicker the further there is to turn, and no jerks.
            let most = if fights { 6.0 } else { 3.2 };
            let wanted = (turn * 7.0).clamp(-most, most);
            foe.spin += (wanted - foe.spin) * (1.0 - (-14.0 * dt).exp());
        } else {
            foe.spin *= (-14.0 * dt).exp();
        }
        foe.yaw += foe.spin * dt;
        // Up or down to what they aim at.
        let up = foe.last.map_or(0.0, |(seen, _)| {
            let to = seen - Vec3::Y * 0.25 - (here + Vec3::Y * (walker.height / 2.0 - 0.38));
            to.y.atan2(to.with_y(0.0).length().max(0.5)).clamp(-0.9, 0.9)
        });
        foe.pitch += (up - foe.pitch) * (1.0 - (-9.0 * dt).exp());
        transform.rotation = Quat::from_rotation_y(foe.yaw);
        foe.reload = (foe.reload - dt).max(0.0);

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
            foe.cool = RELOAD + 0.2;
            foe.reload = RELOAD;
            plays.write(Play::at(Sound::MagazineOut, here));
            plays.write(Play::at(Sound::MagazineIn, here).after(1.6));
            continue;
        }
        if foe.burst == 0 {
            foe.burst = 1 + (foe.dice.unit() * spec.burst.max(1) as f32) as u32;
            foe.wander = foe.dice.disc();
        }
        let muzzle = walker.feet(here) + transform.rotation * figure::muzzle(walker.crouched().clamp(0.0, 1.0), foe.pitch);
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

fn suffer(mut commands: Commands, mut down: MessageWriter<Fallen>, time: Res<Time>, mut hurts: MessageReader<Hurt>, zones: Query<&Zone>, players: Query<&Transform, With<Player>>, posts: Query<&Post>, mut foes: Query<(&mut Foe, &Walker, &Transform, &Children, Has<Dressed>), Without<Player>>, limbs: Query<(&Limb, &Transform), Without<Foe>>, corpses: Query<(Entity, &Corpse)>) {
    let mut fallen = Vec::new();
    for hurt in hurts.read() {
        let Ok((mut foe, walker, at, children, dressed)) = foes.get_mut(hurt.body) else { continue };
        if foe.health <= 0.0 {
            continue;
        }
        let zone = if hurt.how == How::Bullet { zones.get(hurt.part).map_or(1.0, |z| z.scale()) } else { 1.0 };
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
            if posts.iter().any(|p| p.once && p.guard == Some(hurt.body)) {
                // Toward whoever shot: there is room, or they had not hit.
                let aside = -hurt.push.with_y(0.0).normalize_or_zero() * 0.75;
                let item = items::spawn(&mut commands, items::dropped(foe.dice.unit()), walker.feet(at.translation) + aside);
                commands.entity(item).insert(items::Late(1.1));
            }
            // As they are in this moment.
            let mut pose = [*at; BODY.len()];
            for (limb, place) in children.iter().filter_map(|c| limbs.get(c).ok()) {
                pose[limb.0] = *at * *place;
            }
            fallen.push((hurt.body, pose, dressed, walker.velocity, hurt.push, hurt.at));
        }
    }
    for (body, pose, dressed, velocity, push, hit) in fallen {
        commands.entity(body).despawn();
        let pieces = fall(&mut commands, &pose, dressed, velocity, push, hit, time.elapsed_secs());
        down.write(Fallen { foe: body, pieces });
        // The oldest make room.
        let mut when: Vec<f32> = corpses.iter().map(|(_, c)| c.0).collect();
        when.sort_by(|a, b| b.total_cmp(a));
        when.dedup();
        if let Some(oldest) = when.get(CORPSES) {
            for (corpse, _) in corpses.iter().filter(|(_, c)| c.0 <= *oldest) {
                commands.entity(corpse).despawn();
            }
        }
    }
}

/// How many dead ones stay, beside the last.
const CORPSES: usize = 7;

/// Ten bodies on joints, just as the living one was, and the gun. `dressed`:
/// a real body goes along with them, and they are only what it wore.
fn fall(commands: &mut Commands, pose: &figure::Pose, dressed: bool, velocity: Vec3, push: Vec3, hit: Vec3, now: f32) -> [Option<Entity>; BODY.len()] {
    let mut pieces = [None; BODY.len()];
    let looks = |i: usize| if dressed { figure::gear(BODY[i]) } else { Some(part(BODY[i])) };
    let bone = |radius: f32, long: f32| Collider::capsule_endpoints(radius, Vec3::ZERO, Vec3::Y * -long);
    let mut piece = |root: usize, with: &[usize], collider: Collider, mass: f32| {
        let place = pose[root];
        // The nearer to the hit, the more of it.
        let share = (1.0 - place.translation.distance(hit) / 0.9).max(0.05);
        let spin = (hit - place.translation).cross(push * share) * 0.5;
        let body = commands
            .spawn((
                (Corpse(now), Loose, place, Visibility::default()),
                (RigidBody::Dynamic, collider, Mass(mass), Friction::new(0.9), Layer::ragdoll(), Solid::of(Surface::Flesh)),
                (LinearVelocity(velocity + (push * share / mass.max(8.0)).clamp_length_max(9.0)), AngularVelocity(spin.clamp_length_max(8.0)), AngularDamping(1.0), LinearDamping(0.1)),
            ))
            .with_children(|c| {
                for i in with {
                    if let Some(looks) = looks(*i) {
                        c.spawn((looks, Transform::from_matrix((place.to_matrix().inverse()) * pose[*i].to_matrix()), Visibility::default()));
                    }
                }
            })
            .id();
        if let Some(looks) = looks(root) {
            commands.entity(body).insert(looks);
        }
        pieces[root] = Some(body);
        body
    };
    let hips = pose[CHEST].to_matrix().inverse().transform_point3(pose[PELVIS].translation);
    let trunk = Collider::compound(vec![(Vec3::Y * 0.05, Quat::IDENTITY, Collider::capsule(0.15, 0.20)), (hips, Quat::IDENTITY, Collider::sphere(0.14))]);
    let torso = piece(CHEST, &[PELVIS], trunk, 38.0);
    let head = piece(HEAD, &[], Collider::sphere(0.115), 6.0);
    // How far each may turn away from how it is now.
    let mut balls = vec![(torso, CHEST, head, HEAD, pose[HEAD].transform_point(Vec3::Y * -0.11), 0.7)];
    let mut hinges = Vec::new();
    for arm in ARMS {
        let upper = piece(arm, &[], bone(0.045, figure::UPPER), 3.5);
        let fore = piece(arm + 1, &[arm + 2], bone(0.040, figure::FORE + 0.08), 2.5);
        balls.push((torso, CHEST, upper, arm, pose[arm].translation, 1.5));
        hinges.push((upper, arm, fore, Vec3::X));
    }
    for leg in LEGS {
        let thigh = piece(leg, &[], bone(0.070, THIGH), 9.0);
        let shin = Collider::compound(vec![(Vec3::ZERO, Quat::IDENTITY, bone(0.050, SHIN)), (Vec3::new(0.0, -SHIN - 0.045, -0.05), Quat::IDENTITY, Collider::cuboid(0.09, 0.07, 0.24))]);
        let shin = piece(leg + 1, &[leg + 2], shin, 6.0);
        balls.push((torso, CHEST, thigh, leg, pose[leg].translation, 1.1));
        hinges.push((thigh, leg, shin, Vec3::NEG_X));
    }
    piece(GUN, &[MAGAZINE], Collider::compound(vec![(Vec3::new(0.0, 0.045, -0.14), Quat::IDENTITY, Collider::cuboid(0.05, 0.08, 0.76)), (Vec3::new(0.0, -0.06, -0.06), Quat::IDENTITY, Collider::cuboid(0.03, 0.14, 0.16))]), 3.4);

    let common = || (Corpse(now), Loose, JointDamping { linear: 0.5, angular: 2.0 }, JointCollisionDisabled);
    for (one, i, other, k, at, swing) in balls {
        let own = |i: usize| pose[i].to_matrix().inverse().transform_point3(at);
        // Its axes on the one are how the other is turned now.
        let turned = pose[i].rotation.inverse() * pose[k].rotation;
        commands.spawn((common(), SphericalJoint::new(one, other).with_local_anchor1(own(i)).with_local_anchor2(own(k)).with_local_basis1(turned).with_swing_limits(-swing, swing).with_twist_limits(-0.6, 0.6)));
    }
    for (one, i, other, straight) in hinges {
        let (upper, lower) = (pose[i], pose[i + 1]);
        let at = upper.to_matrix().inverse().transform_point3(lower.translation);
        // Round the axis they are bent about now, whichever way the lower
        // one is twisted; only a straight one has to be told.
        let (a, b) = (upper.rotation * Vec3::NEG_Y, lower.rotation * Vec3::NEG_Y);
        let axis = if a.cross(b).length() > 0.08 { a.cross(b).normalize() } else { upper.rotation * straight };
        let frame = |bone: Vec3| {
            let y = (axis * bone.dot(axis) - bone).normalize();
            Quat::from_mat3(&Mat3::from_cols(axis, y, axis.cross(y)))
        };
        let hinge = RevoluteJoint::new(one, other).with_hinge_axis(Vec3::X).with_angle_limits(0.03, 2.5);
        commands.spawn((common(), hinge.with_local_anchor1(at).with_local_anchor2(Vec3::ZERO).with_local_basis1(upper.rotation.inverse() * frame(a)).with_local_basis2(lower.rotation.inverse() * frame(b))));
    }
    pieces
}

/// To the nearest way round, −π to π.
fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

/// Moves everybody's parts as `figure` says, and with them what bullets
/// hit. What the simulation does by leaps is done gently here.
fn animate(
    time: Res<Time>,
    mut fired: MessageReader<Fired>,
    mut hurts: MessageReader<Hurt>,
    players: Query<&Transform, (With<Player>, Without<Foe>)>,
    mut foes: Query<(Entity, &Foe, &mut Manner, &Walker, &Transform, &Children, Has<Dressed>)>,
    mut limbs: Query<(&Limb, &mut Transform), (Without<Foe>, Without<Player>, Without<Zone>)>,
    mut zones: Query<(&Zone, &mut Transform), (Without<Foe>, Without<Player>, Without<Limb>)>,
    mut under: Query<&mut Transform, (With<Under>, Without<Foe>, Without<Player>, Without<Limb>, Without<Zone>)>,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for shot in fired.read() {
        if let Ok((_, _, mut m, ..)) = foes.get_mut(shot.by) {
            m.kick = 1.0;
        }
    }
    for hurt in hurts.read() {
        if let Ok((_, foe, mut m, ..)) = foes.get_mut(hurt.body) {
            // Which way it throws them, as they see it.
            let push = Quat::from_rotation_y(-foe.yaw) * hurt.push.normalize_or_zero();
            m.flung += Vec2::new(-push.z, -push.x) * (1.2 + hurt.amount * 0.06).min(4.5);
        }
    }
    let player = players.iter().next().map(|t| t.translation);
    for (_, foe, mut m, walker, at, children, dressed) in &mut foes {
        let m = &mut *m;
        let yaw = at.rotation.to_euler(EulerRot::YXZ).0;
        m.velocity = m.velocity.lerp(walker.velocity.with_y(0.0), ease(14.0));
        let way = Quat::from_rotation_y(-yaw) * m.velocity;
        let way = Vec2::new(way.x, -way.z);
        let speed = way.length();
        let low = walker.crouched().clamp(0.0, 1.0);

        // The hips go with the feet, the chest with the eyes: sideways and
        // backward the one is turned against the other.
        let mut off = wrapped(m.hips.unwrap_or(yaw) - yaw);
        if speed > 0.35 {
            let to = (-way.x).atan2(way.y);
            let to = if to.abs() < 1.95 { to.clamp(-1.0, 1.0) } else { (to - PI * to.signum()).clamp(-0.7, 0.7) };
            off += (to - off) * ease(7.0);
            m.turning = false;
        } else {
            m.turning = if m.turning { off.abs() > 0.08 } else { off.abs() > 0.65 };
            if m.turning {
                off -= off.clamp(-3.4 * dt, 3.4 * dt);
            }
            off = off.clamp(-1.1, 1.1);
        }
        m.hips = Some(yaw + off);
        let go = if m.turning { 0.75 } else { (speed / 0.45).min(1.0) };
        m.go += (go - m.go) * ease(if go > m.go { 10.0 } else { 7.0 });
        let pace = speed / figure::stride(speed, low).0 + if m.turning { 1.4 } else { 0.0 };
        m.phase = (m.phase + pace * dt).fract();

        // The gun comes up when there is somebody to aim at.
        let alert = foe.notice > 0.45 || foe.last.is_some_and(|(_, age)| age < 7.0);
        let to = if !alert { 0.0 } else if foe.notice < 0.9 && speed > 2.5 { 0.35 } else { 1.0 };
        m.raised += (to - m.raised) * ease(if to > m.raised { 7.0 } else { 2.5 });
        m.kick *= 1.0 - ease(16.0);
        m.flung += (-m.flinch * 150.0 - m.flung * 15.0) * dt.min(0.03);
        m.flinch = (m.flinch + m.flung * dt.min(0.03)).clamp(Vec2::splat(-0.6), Vec2::splat(0.6));

        // Eyes on the target; else here and there, and on what they may
        // just have seen.
        let look = if foe.last.is_some() {
            Vec2::new(0.0, foe.pitch)
        } else if let Some(to) = player.filter(|_| foe.notice > 0.12) {
            let to = Quat::from_rotation_y(-yaw) * (to - at.translation);
            Vec2::new((-to.x).atan2(-to.z).clamp(-1.2, 1.2), 0.0)
        } else {
            let turn = (now / 2.7 + foe.post.x * 0.37 + foe.post.z * 0.71).floor() as i32;
            let glance = crate::textures::hash(turn, foe.post.x as i32, 77) - 0.5;
            Vec2::new(glance * if speed > 0.4 { 0.8 } else { 1.9 }, -0.06)
        };
        m.look += (look - m.look) * ease(6.0);

        let act = Act {
            way,
            phase: m.phase,
            go: m.go,
            low,
            hips: off,
            pitch: foe.pitch * m.raised,
            raised: m.raised,
            look: m.look,
            reload: (foe.reload > 0.0).then_some(1.0 - foe.reload / RELOAD),
            kick: m.kick,
            flinch: m.flinch,
            time: now + foe.post.x,
        };
        m.act = act;
        let pose = figure::pose(&act);
        let down = Vec3::Y * walker.height / 2.0;
        for child in children.iter() {
            if let Ok(mut t) = under.get_mut(child) {
                t.translation.y = 0.012 - down.y;
            } else if dressed {
                // By `people`, once the body has its pose.
            } else if let Ok((limb, mut t)) = limbs.get_mut(child) {
                *t = pose[limb.0].with_translation(pose[limb.0].translation - down);
            } else if let Ok((zone, mut t)) = zones.get_mut(child) {
                *t = zone.place(&pose, down);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        mission::Place,
        tests::{game, run},
    };

    /// Whatever somebody was doing, they go down, stay in one piece and lie
    /// still.
    #[test]
    fn they_fall_out_of_every_pose() {
        let still = Act { raised: 1.0, ..default() };
        let walks = Act { way: Vec2::Y * 1.4, go: 1.0, phase: 0.3, ..default() };
        let acts = [
            ("stands", Act::default()),
            ("aims", Act { pitch: 0.4, ..still }),
            ("walks", walks),
            ("walks later", Act { phase: 0.8, ..walks }),
            ("runs", Act { way: Vec2::Y * 4.0, phase: 0.55, ..walks }),
            ("goes aside", Act { way: Vec2::X * 1.4, hips: -0.8, raised: 1.0, ..walks }),
            ("kneels", Act { low: 1.0, ..still }),
            ("reloads", Act { reload: Some(0.4), ..still }),
            ("reloads on a knee", Act { reload: Some(0.7), low: 1.0, ..still }),
        ];
        // Each in a game of their own: a heap would hold them up.
        for (what, act) in acts {
            let mut app = game(Place(0));
            app.world_mut().resource_mut::<Tuning>().foes.blind = true;
            run(&mut app, 0.2);
            let world = app.world_mut();
            let living: Vec<Entity> = world.query_filtered::<Entity, With<Foe>>().iter(world).collect();
            for foe in living {
                world.despawn(foe);
            }
            let at = Transform::from_xyz(3.0, 0.0, -9.0).with_rotation(Quat::from_rotation_y(0.7));
            let pose = figure::pose(&act).map(|t| at * t);
            fall(&mut world.commands(), &pose, false, Vec3::ZERO, Vec3::Z * 25.0, pose[CHEST].translation + Vec3::new(0.05, 0.1, -0.1), 0.0);
            world.flush();
            run(&mut app, 3.0);
            let world = app.world_mut();
            let limbs: Vec<(Vec3, f32)> = world.query_filtered::<(&Transform, &LinearVelocity), With<Corpse>>().iter(world).map(|(t, v)| (t.translation, v.length())).collect();
            let high = limbs.iter().map(|l| l.0.y).fold(0.0, f32::max);
            let fast = limbs.iter().map(|l| l.1).fold(0.0, f32::max);
            println!("{what}: {high:.2} m high, {fast:.2} m/s");
            assert_eq!(limbs.len(), 11, "{what}");
            assert!(high < 0.75 && fast < 0.6, "{what}: {high} m high, {fast} m/s");
            assert!(limbs.iter().all(|l| l.0.is_finite() && l.0.y > -0.1), "{what}: {limbs:?}");
            for joint in world.query::<&RevoluteJoint>().iter(world).cloned().collect::<Vec<_>>() {
                let (a, b) = (world.get::<Transform>(joint.body1).unwrap(), world.get::<Transform>(joint.body2).unwrap());
                let gap = a.transform_point(joint.local_anchor1().unwrap()).distance(b.translation);
                assert!(gap < 0.05, "{what}: {gap} m between two bones");
            }
        }
    }
}
