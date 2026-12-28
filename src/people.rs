//! Real bodies for the opponents, by [bevy-human](https://github.com/jCzachor6/bevy-human):
//! skin, faces and clothes, and legs that walk as somebody once did. `foes`
//! decides what they do, `figure` how gun and arms are held and what they
//! wear over their clothes; here that is brought together, on a skeleton.
//!
//! This is for the eye, where there is a window. The bodies are made from
//! the packages in `assets/packs` (`scripts/fetch-packs.sh` gets them). As
//! long as there are none, or a body is not ready yet, one sees the soldier
//! made of clay. `BUMM_PEOPLE=clay` leaves it at that.

use std::{collections::BTreeMap, f32::consts::PI};

use bevy::{asset::io::file::FileAssetReader, prelude::*, time::TimeSystems};
use bevy_human::{
    human_core::{AssetId, recipe::HumanRecipe as Recipe},
    prelude::*,
};

use crate::{
    figure::{self, ARMS, BODY, CHEST, GUN, HEAD, LEGS, MAGAZINE, PELVIS},
    foes::{Acting, Dressed, Fallen, Foe, Limb, Manner, Zone},
    harm::Hurt,
    look::{Drawn, Faraway},
    player::Player,
    walker::Walker,
};

const RECIPES: [&str; 4] = [
    include_str!("../assets/humans/anton.human.json"),
    include_str!("../assets/humans/bela.human.json"),
    include_str!("../assets/humans/cem.human.json"),
    include_str!("../assets/humans/dirk.human.json"),
];

/// One level of detail for everybody, near or far: to make another one takes
/// a core of a small computer for seconds, each time.
const LEVEL: HumanLodLevel = HumanLodLevel::L1;

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("BUMM_PEOPLE").is_ok_and(|v| v == "clay") {
            return;
        }
        let packs = FileAssetReader::get_base_path().join("assets/packs");
        if !packs.is_dir() {
            warn!("no {}: opponents are made of clay. scripts/fetch-packs.sh gets what real ones need", packs.display());
            return;
        }
        let recipes: Result<Vec<_>, _> = RECIPES.iter().map(|text| Recipe::from_json(text).map(|r| r.into_recipe())).collect();
        let (registry, recipes) = match (HumanPackageRegistry::from_package_root(&packs), recipes) {
            (Ok(registry), Ok(recipes)) => (registry, recipes),
            (Err(e), _) | (_, Err(e)) => {
                error!("opponents are made of clay: {e}");
                return;
            }
        };
        // Three ways to move, on four bodies. What is painted is on the disk
        // and need not stay in memory too; one body after the other leaves a
        // small computer room for the game.
        app.insert_resource(registry.with_clip_limit(200).with_skin_memory(0))
            .insert_resource(HumanResourceLimits { max_active_builds: 1, ..default() })
            .insert_resource(HumanDiskCache::new("cache/humans", 1 << 30))
            // Until somebody is done there is the clay: no simple form too.
            .insert_resource(HumanProgressive(false))
            // `hold` bends what the clips say, so that has to be new in
            // every frame.
            .insert_resource(HumanLodSettings { pose_hz: [0.0; 3], prefetch: false, ..default() })
            .insert_resource(Cast { recipes, next: 0, ways: [calm(), alert(), low()] })
            .add_plugins((HumanPlugin, HumanGamePlugin))
            .add_systems(Startup, model)
            .add_systems(Update, (enter, dress, steer, wince, feel, collapse, leave).chain().after(Acting))
            .add_systems(PostUpdate, (hold, lie).in_set(HumanPlaybackSet::Ik));
        // On a picture everybody is whole.
        if crate::tools::watched() {
            app.add_systems(First, wait.before(TimeSystems));
        }
    }
}

#[derive(Resource)]
struct Cast {
    recipes: Vec<Recipe>,
    next: usize,
    ways: [HumanMotionSet; 3],
}

/// A body, on the root that the plugin puts the skeleton under.
#[derive(Component)]
enum Person {
    /// Nobody's, and never seen: as long as there is one of each, whoever
    /// comes later looks like that at once.
    Model,
    /// Whose it is.
    Of(Entity),
    /// Fallen: joints, each with the piece it goes with and its place there.
    Down(Vec<(usize, Entity, Transform)>),
}

/// What their face shows now.
#[derive(Component, Default)]
struct Mood(BTreeMap<String, f32>);

/// How the parts of [`figure::BODY`] sit on the skeleton: which joint, and
/// the part's frame as the joint sees it.
#[derive(Component)]
struct Fit([Option<(usize, Transform)>; BODY.len()]);

fn joint(name: &str) -> usize {
    bevy_human::human_core::rig::UAL1_JOINT_NAMES.iter().position(|n| *n == name).expect("a joint of the skeleton")
}

/// Collar bone, upper arm, forearm, hand; right side first.
fn arm(k: usize) -> [usize; 4] {
    ["clavicle", "upperarm", "lowerarm", "hand"].map(|n| joint(&format!("{n}_{}", ["r", "l"][k])))
}

fn leg(k: usize) -> [usize; 3] {
    ["thigh", "calf", "foot"].map(|n| joint(&format!("{n}_{}", ["r", "l"][k])))
}

fn clip(name: &str) -> HumanMotionClip {
    let id = |family: &str| AssetId::new(format!("ual.core/animations/{family}/{name}")).expect("a clip's name");
    HumanMotionClip::measured(id("in_place"), id("root_motion"))
}

fn stand(name: &str) -> HumanMotionClip {
    HumanMotionClip::new(AssetId::new(format!("ual.core/animations/in_place/{name}")).expect("a clip's name"))
}

fn calm() -> HumanMotionSet {
    HumanMotionSet::people()
}

/// Feet apart, ready to shoot.
fn alert() -> HumanMotionSet {
    calm().with(LocomotionRole::Idle, stand("Pistol_Idle_Loop"))
}

fn low() -> HumanMotionSet {
    calm()
        .with(LocomotionRole::Idle, stand("Crouch_Idle_Loop"))
        .with(LocomotionRole::Walk, clip("Crouch_Fwd_Loop"))
        .with(LocomotionRole::Back, clip("Crouch_Bwd_Loop"))
        .with(LocomotionRole::StrafeLeft, clip("Crouch_Left_Loop"))
        .with(LocomotionRole::StrafeRight, clip("Crouch_Right_Loop"))
        .without(LocomotionRole::Run)
        .without(LocomotionRole::Sprint)
}

/// One of each, right at the start: to be made takes them a while.
fn model(mut commands: Commands, cast: Res<Cast>) {
    for recipe in &cast.recipes {
        commands.spawn((Name::new("Model"), Person::Model, HumanRequest::from_recipe(recipe.clone()), HumanCharacter::npc(), HumanLod::Fixed(LEVEL), Transform::from_xyz(0.0, -500.0, 0.0), Visibility::Hidden));
    }
}

/// How hits throw them about, over whatever their legs do.
const HITS: [&str; 5] = ["Hit_Head", "Hit_Chest", "Hit_Stomach", "Hit_Shoulder_L", "Hit_Shoulder_R"];

fn winces() -> HumanActionSet {
    HITS.into_iter().fold(HumanActionSet::new(), |set, name| set.with(HumanAction::ual(name, name).with_fades(0.05, 0.22).with_rate(1.25)))
}

/// Where it hit them, they feel it.
fn wince(mut hurts: MessageReader<Hurt>, foes: Query<&Transform, With<Foe>>, zones: Query<&Zone>, mut people: Query<(&Person, &mut HumanActions, &HumanActionClips)>) {
    for hurt in hurts.read() {
        let Ok(at) = foes.get(hurt.body) else { continue };
        let Some((_, mut actions, clips)) = people.iter_mut().find(|(p, ..)| matches!(p, Person::Of(foe) if *foe == hurt.body)) else { continue };
        let own = at.rotation.inverse() * (hurt.at - at.translation);
        let what = match zones.get(hurt.part) {
            Ok(Zone::Head) => HITS[0],
            Ok(Zone::Legs) => HITS[2],
            _ if own.x < -0.09 => HITS[3],
            _ if own.x > 0.09 => HITS[4],
            _ if own.y < 0.15 => HITS[2],
            _ => HITS[1],
        };
        if hurt.amount > 1.0 && clips.is_ready(what) {
            let _ = actions.play(what);
        }
    }
}

/// What they think of it, by units of the face.
const FACES: [&[(&str, f32)]; 4] = [
    &[],
    // Something was there. Somebody is. It hurts.
    &[("LeftBrowDown", 0.35), ("RightBrowDown", 0.35), ("LeftLowerLidUp", 0.25), ("RightLowerLidUp", 0.25), ("LipsPress", 0.3)],
    &[("LeftBrowDown", 0.9), ("RightBrowDown", 0.9), ("NoseWrinkler", 0.45), ("LeftLowerLidUp", 0.6), ("RightLowerLidUp", 0.6), ("JawDrop", 0.12), ("LeftUpperLipUp", 0.35), ("RightUpperLipUp", 0.35)],
    &[("LeftBrowDown", 0.7), ("RightBrowDown", 0.7), ("LeftUpperLidClosed", 0.8), ("RightUpperLidClosed", 0.8), ("NoseWrinkler", 0.8), ("JawDrop", 0.4), ("LeftUpperLipUp", 0.7), ("RightUpperLipUp", 0.7)],
];
/// Nothing any more: the lids sink, the jaw drops.
const GONE: &[(&str, f32)] = &[("LeftUpperLidClosed", 0.72), ("RightUpperLidClosed", 0.60), ("JawDrop", 0.30)];

fn feel(time: Res<Time>, foes: Query<&Foe>, mut people: Query<(&Person, &mut HumanFacialPose, &mut Mood)>) {
    let ease = 1.0 - (-7.0 * time.delta_secs()).exp();
    for (person, mut face, mut mood) in &mut people {
        let to = match person {
            Person::Model => continue,
            Person::Down(_) => GONE,
            Person::Of(foe) => match foes.get(*foe) {
                Ok(foe) if foe.stun > 0.0 => FACES[3],
                Ok(foe) if foe.engaged > 0.0 => FACES[2],
                Ok(foe) if foe.last.is_some() || foe.notice > 0.12 => FACES[1],
                _ => FACES[0],
            },
        };
        let wanted: BTreeMap<String, f32> = to.iter().map(|(unit, much)| (unit.to_string(), *much)).collect();
        if mood.0 == wanted {
            continue;
        }
        for unit in wanted.keys() {
            mood.0.entry(unit.clone()).or_default();
        }
        for (unit, now) in &mut mood.0 {
            let to = wanted.get(unit).copied().unwrap_or(0.0);
            *now += (to - *now) * ease;
            if (*now - to).abs() < 0.01 {
                *now = to;
            }
        }
        mood.0.retain(|unit, now| *now != 0.0 || wanted.contains_key(unit));
        face.layer.set_values(mood.0.clone());
    }
}

/// Everybody new gets a body.
fn enter(mut commands: Commands, mut cast: ResMut<Cast>, foes: Query<(Entity, &Transform), Added<Foe>>) {
    for (foe, at) in &foes {
        let who = cast.next;
        cast.next += 1;
        commands.spawn((
            Name::new("Person"),
            Person::Of(foe),
            Mood::default(),
            HumanRequest::from_recipe(cast.recipes[who % cast.recipes.len()].clone()),
            HumanCharacter::npc().with_motion(HumanMotionSettings { response: 0.08, ..HumanMotionSettings::NPC }),
            cast.ways[0].clone(),
            winces(),
            HumanFaceMotion { seed: Some(who as u32), ..default() },
            HumanLod::Fixed(LEVEL),
            *at,
        ));
    }
}

/// A body is there: the clay goes, but for what is worn and held.
fn dress(
    mut commands: Commands,
    mut ready: MessageReader<HumanReady>,
    mut failed: MessageReader<HumanFailed>,
    people: Query<(&Person, &HumanSkeleton, &HumanDimensions)>,
    foes: Query<&Children, With<Foe>>,
    limbs: Query<&Limb>,
) {
    for event in failed.read() {
        error!("a body failed: {}", event.error);
    }
    for event in ready.read() {
        let Ok((Person::Of(foe), skeleton, size)) = people.get(event.entity) else { continue };
        let Ok(children) = foes.get(*foe) else { continue };
        commands.entity(event.entity).insert(fit(skeleton, size));
        commands.entity(*foe).insert(Dressed);
        for child in children {
            let Ok(limb) = limbs.get(*child) else { continue };
            let mut limb_of = commands.entity(*child);
            limb_of.despawn_related::<Children>().remove::<(Drawn, Faraway)>();
            if let Some(gear) = figure::gear(BODY[limb.0]) {
                limb_of.insert(gear);
            }
        }
    }
}

/// The game stands still until all bodies are done.
fn wait(mut time: ResMut<Time<Virtual>>, people: Query<Option<&HumanStage>, With<Person>>, mut failed: MessageReader<HumanFailed>, mut over: Local<bool>) {
    if *over {
        return;
    }
    *over = failed.read().count() > 0 || people.iter().all(|stage| stage == Some(&HumanStage::Complete)) && !people.is_empty();
    if *over { time.unpause() } else { time.pause() }
}

/// Measures the body as it was made, upright with its arms out.
fn fit(skeleton: &HumanSkeleton, size: &HumanDimensions) -> Fit {
    let rest: Vec<Transform> = skeleton.inverse_binds.iter().map(|m| Transform::from_matrix(m.inverse())).collect();
    let at = |i: usize| rest[i].translation;
    let mut fit = [None; BODY.len()];
    let mut put = |part: usize, joint: usize, place: Transform| fit[part] = Some((joint, seen(rest[joint], place)));
    // The skeleton faces +z, the parts −z.
    let turned = |at: Vec3| Transform::from_translation(at).with_rotation(Quat::from_rotation_y(PI));
    let middle = |a: usize, b: usize| (at(a) + at(b)) / 2.0;
    put(PELVIS, joint("pelvis"), turned(middle(leg(0)[0], leg(1)[0])));
    let shoulders = middle(arm(0)[1], arm(1)[1]);
    put(CHEST, joint("spine_03"), turned(shoulders + Vec3::new(0.0, -figure::SHOULDER.y, figure::SHOULDER.z)));
    let eyes: Vec<Vec3> = skeleton.names.iter().enumerate().filter(|(_, n)| ["eye.L", "eye.R"].contains(&n.as_str())).map(|(i, _)| at(i)).collect();
    let depth = if eyes.is_empty() { at(joint("Head")).z + 0.075 } else { eyes.iter().map(|e| e.z).sum::<f32>() / eyes.len() as f32 };
    put(HEAD, joint("Head"), turned(Vec3::new(0.0, size.eye_point().y - 0.022, depth - 0.072)));
    for k in 0..2 {
        let [_, upper, fore, hand] = arm(k);
        put(ARMS[k], upper, figure::hung(at(upper), at(fore), Vec3::Z));
        put(ARMS[k] + 1, fore, figure::hung(at(fore), at(hand), Vec3::Z));
        let [thigh, shin, foot] = leg(k);
        put(LEGS[k], thigh, figure::hung(at(thigh), at(shin), Vec3::Z));
        put(LEGS[k] + 1, shin, figure::hung(at(shin), at(foot), Vec3::Z));
        put(LEGS[k] + 2, foot, turned(at(foot)));
    }
    Fit(fit)
}

/// A place in the world as somebody there sees it. No scales.
fn seen(from: Transform, place: Transform) -> Transform {
    let back = from.rotation.inverse();
    Transform::from_translation(back * (place.translation - from.translation)).with_rotation(back * place.rotation)
}

/// Puts everybody where the simulation has them, hips first.
fn steer(cast: Res<Cast>, eyes: Query<&Transform, (With<Player>, Without<Person>)>, foes: Query<(&Foe, &Manner, &Walker, &Transform), Without<Person>>, mut people: Query<(&Person, &mut Transform, &mut HumanMotion, &mut HumanMotionSet, &mut HumanFaceMotion)>) {
    for (person, mut at, mut motion, mut set, mut face) in &mut people {
        let Person::Of(foe) = person else { continue };
        let Ok((foe, manner, walker, middle)) = foes.get(*foe) else { continue };
        let act = &manner.act;
        let yaw = middle.rotation.to_euler(EulerRot::YXZ).0;
        *at = Transform::from_translation(middle.translation - Vec3::Y * walker.height / 2.0).with_rotation(Quat::from_rotation_y(yaw + act.hips + PI));
        motion.velocity = manner.velocity;
        // Down a step is not a fall.
        motion.grounded = walker.grounded || walker.velocity.y > -2.5;
        let way = if act.low > 0.5 { 2 } else if act.raised > 0.5 { 1 } else { 0 };
        if *set != cast.ways[way] {
            *set = cast.ways[way].clone();
        }
        face.target = eyes.iter().next().filter(|_| foe.notice > 0.12).map(|eye| eye.translation + Vec3::Y * 0.6);
    }
}

/// A skeleton in one moment: where each joint is to its parent.
struct Puppet {
    root: Transform,
    joints: Vec<Transform>,
}

impl Puppet {
    fn new(root: Entity, skeleton: &HumanSkeleton, all: &Query<&mut Transform>) -> Option<Self> {
        let joints: Option<Vec<_>> = skeleton.joints[..skeleton.canonical_joints].iter().map(|j| all.get(*j).ok().copied()).collect();
        Some(Self { root: *all.get(root).ok()?, joints: joints? })
    }
    fn above(&self, joint: usize) -> Transform {
        bevy_human::human_core::rig::UAL1_JOINT_PARENTS[joint].map_or(self.root, |p| self.at(p as usize))
    }
    /// In the world.
    fn at(&self, joint: usize) -> Transform {
        self.above(joint) * self.joints[joint].with_scale(Vec3::ONE)
    }
    fn face(&mut self, joint: usize, rotation: Quat) {
        self.joints[joint].rotation = (self.above(joint).rotation.inverse() * rotation).normalize();
    }
    fn turn(&mut self, joint: usize, by: Quat) {
        self.face(joint, by * self.at(joint).rotation);
    }
    fn put(&mut self, joint: usize, place: Transform) {
        let own = seen(self.above(joint), place);
        (self.joints[joint].translation, self.joints[joint].rotation) = (own.translation, own.rotation);
    }
    fn part(&self, fit: &Fit, part: usize) -> Option<Transform> {
        fit.0[part].map(|(joint, own)| self.at(joint) * own)
    }
    fn show(&self, skeleton: &HumanSkeleton, all: &mut Query<&mut Transform>) {
        for (joint, own) in skeleton.joints.iter().zip(&self.joints) {
            if let Ok(mut transform) = all.get_mut(*joint) {
                transform.set_if_neq(*own);
            }
        }
    }
    /// Brings a wrist somewhere, with the elbow out that way. A hand that is
    /// inside a glove is not to be seen.
    fn reach(&mut self, k: usize, wrist: Vec3, out: Vec3) {
        let [_, upper, fore, hand] = arm(k);
        let (shoulder, a, b) = (self.at(upper).translation, self.joints[fore].translation, self.joints[hand].translation);
        let elbow = figure::joint(shoulder, wrist, a.length(), b.length(), out);
        // The elbow bends about its x.
        let hinge = (elbow - shoulder).cross(wrist - elbow).normalize_or(Vec3::X);
        let frame = |along: Vec3, across: Vec3| {
            let along = along.normalize_or(Vec3::Y);
            let across = across.reject_from_normalized(along).normalize_or(along.any_orthonormal_vector());
            Quat::from_mat3(&Mat3::from_cols(along, across, along.cross(across)))
        };
        self.face(upper, frame(elbow - shoulder, hinge) * frame(a, Vec3::X).inverse());
        self.face(fore, frame(wrist - elbow, hinge) * frame(b, Vec3::X).inverse());
        self.joints[hand].scale = Vec3::splat(0.02);
    }
}

fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

/// The legs walk as the clips have it. Over them the chest turns to the
/// target, arms and hands go to the gun, and the head looks where it should.
/// Then the parts are told where the body is: gear, what bullets hit, and
/// what falls.
fn hold(
    people: Query<(Entity, &Person, &HumanSkeleton, &Fit)>,
    foes: Query<(&Manner, &Walker, &Children)>,
    limbs: Query<&Limb>,
    zones: Query<&Zone>,
    mut all: Query<&mut Transform>,
) {
    for (root, person, skeleton, fit) in &people {
        let Person::Of(foe) = person else { continue };
        let Ok((manner, walker, children)) = foes.get(*foe) else { continue };
        let Some(mut puppet) = Puppet::new(root, skeleton, &all) else { continue };
        let act = &manner.act;
        // From between the feet, looking where they do: as `figure` has it.
        let mine = Transform::from_translation(puppet.root.translation).with_rotation(puppet.root.rotation * Quat::from_rotation_y(-PI - act.hips));
        let mine_back = mine.rotation.inverse();

        // The chest.
        let spine = ["spine_01", "spine_02", "spine_03"].map(joint);
        let Some(chest) = puppet.part(fit, CHEST) else { continue };
        let ahead = mine_back * chest.rotation * Vec3::NEG_Z;
        let off = (-ahead.x).atan2(-ahead.z);
        let raised = figure::smooth(0.0, 1.0, act.raised);
        let twist = -wrapped(off) * 0.45f32.lerp(1.0, raised);
        // Behind the gun, up or down with it, and thrown about by hits.
        let lean = -0.07 * raised + 0.30 * act.pitch - act.flinch.x + 0.02 * act.kick;
        for joint in spine {
            puppet.turn(joint, mine.rotation * Quat::from_euler(EulerRot::YXZ, twist / 3.0, lean / 3.0, act.flinch.y / 3.0) * mine_back);
        }

        // The arms, around the gun.
        let Some(chest) = puppet.part(fit, CHEST) else { continue };
        let arms = figure::arms(act, seen(mine, chest));
        for k in 0..2 {
            puppet.reach(k, mine.transform_point(arms.wrists[k]), mine.rotation * arms.out[k]);
        }

        // The head: half of its turn is the neck's.
        if let Some((head, own)) = fit.0[HEAD] {
            let to = mine.rotation * figure::gaze(act, arms.cheek) * own.rotation.inverse();
            let (neck, now) = (joint("neck_01"), puppet.at(head).rotation);
            let half = Quat::IDENTITY.slerp(to * now.inverse(), 0.4);
            puppet.turn(neck, half);
            puppet.face(head, to);
        }
        puppet.show(skeleton, &mut all);

        let mut pose = [Transform::IDENTITY; BODY.len()];
        for (part, place) in pose.iter_mut().enumerate() {
            if let Some(at) = puppet.part(fit, part) {
                *place = seen(mine, at);
            }
        }
        (pose[GUN], pose[MAGAZINE], pose[ARMS[0] + 2], pose[ARMS[1] + 2]) = (arms.gun, arms.magazine, arms.hands[0], arms.hands[1]);
        let down = Vec3::Y * walker.height / 2.0;
        for child in children {
            let to = if let Ok(limb) = limbs.get(*child) {
                pose[limb.0].with_translation(pose[limb.0].translation - down)
            } else if let Ok(zone) = zones.get(*child) {
                zone.place(&pose, down)
            } else {
                continue;
            };
            if let Ok(mut at) = all.get_mut(*child) {
                *at = to;
            }
        }
    }
}

/// Which piece each joint goes with, of those that `foes` lets fall.
fn carried() -> Vec<(usize, usize)> {
    let mut all: Vec<(usize, usize)> = ["pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "clavicle_r", "clavicle_l"].map(|n| (joint(n), CHEST)).to_vec();
    all.push((joint("Head"), HEAD));
    for k in 0..2 {
        let [_, upper, fore, hand] = arm(k);
        let [thigh, shin, foot] = leg(k);
        all.extend([(upper, ARMS[k]), (fore, ARMS[k] + 1), (hand, ARMS[k] + 1), (thigh, LEGS[k]), (shin, LEGS[k] + 1), (foot, LEGS[k] + 1)]);
    }
    // Parents come first, or they would take along what is in its place.
    all.sort();
    all
}

/// From here on the body goes where its pieces fall.
fn collapse(mut commands: Commands, mut fallen: MessageReader<Fallen>, mut people: Query<(Entity, &mut Person, &HumanSkeleton, &Fit)>, all: Query<&mut Transform>) {
    for fall in fallen.read() {
        let Some((root, mut person, skeleton, fit)) = people.iter_mut().find(|(_, p, ..)| matches!(**p, Person::Of(foe) if foe == fall.foe)) else { continue };
        // As it was last seen: the pieces began just there.
        let Some(puppet) = Puppet::new(root, skeleton, &all) else { continue };
        let ties = carried().into_iter().filter_map(|(joint, piece)| Some((joint, fall.pieces[piece]?, seen(puppet.part(fit, piece)?, puppet.at(joint))))).collect();
        *person = Person::Down(ties);
        commands.entity(root).insert(HumanHostPose).remove::<HumanFaceMotion>();
    }
}

fn lie(people: Query<(Entity, &Person, &HumanSkeleton)>, mut all: Query<&mut Transform>) {
    for (root, person, skeleton) in &people {
        let Person::Down(ties) = person else { continue };
        let Some(mut puppet) = Puppet::new(root, skeleton, &all) else { continue };
        for (joint, piece, own) in ties {
            if let Ok(piece) = all.get(*piece) {
                puppet.put(*joint, *piece * *own);
            }
        }
        puppet.show(skeleton, &mut all);
    }
}

/// A body goes with whom it belongs to, or with what is left of them.
fn leave(mut commands: Commands, people: Query<(Entity, &Person)>, there: Query<()>) {
    for (root, person) in &people {
        let stays = match person {
            Person::Model => true,
            Person::Of(foe) => there.contains(*foe),
            Person::Down(ties) => ties.first().is_some_and(|(_, piece, _)| there.contains(*piece)),
        };
        if !stays {
            commands.entity(root).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_can_be_made_of_the_packages_that_are_fetched() {
        let script = include_str!("../scripts/fetch-packs.sh");
        for text in RECIPES {
            let recipe = Recipe::from_json(text).unwrap().into_recipe();
            for pack in &recipe.packages {
                let folder = format!("{}/{}", pack.id, pack.revision);
                assert!(script.contains(&folder), "{folder} is not fetched");
            }
        }
    }

    /// Every part has its joint, and no joint goes with two pieces.
    #[test]
    fn joints_are_found_and_carried_once() {
        let mut joints: Vec<usize> = carried().into_iter().map(|(j, _)| j).collect();
        let all = joints.len();
        joints.dedup();
        assert_eq!((joints.len(), all), (20, 20));
        for set in [calm(), alert(), low()] {
            assert!(set.iter().count() >= 8);
        }
    }
}
