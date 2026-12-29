//! What lies about to be taken by walking over it: guns, rounds, health,
//! armour, keys. Things to throw are in `props`.

use std::sync::Arc;

use bevy::prelude::*;

use crate::{
    armoury,
    guns::{Arsenal, CARBINE, GunSpec, LIFTER, SHOTGUN},
    look::{Drawn, Finish, Model},
    mission::{Mission, Raises},
    player::Player,
    props::Loose,
    shapes::srgb,
    sound::{Play, Sound},
    tuning::Tuning,
    walker::{Walker, Walking},
};

#[derive(Component, Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Item {
    Health(f32),
    Armour(f32),
    /// A gun (or the lifter), its magazine full.
    Gun(usize),
    Rounds(usize, u32),
    Grenades(u32),
    /// Opens the doors that need its flag; sRGB.
    Key([f32; 3]),
}

pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, take.after(Walking)).add_systems(Update, turn);
    }
}

/// The stripe on a box of rounds, by gun.
fn stripe(gun: usize) -> Vec3 {
    [srgb(0.85, 0.80, 0.20), srgb(0.25, 0.65, 0.25), srgb(0.80, 0.15, 0.10), srgb(0.20, 0.45, 0.85)][gun]
}

fn model(item: Item) -> Arc<Model> {
    let at = Transform::from_xyz;
    let mut m = Model::default();
    let (white, red, olive, dark) = (srgb(0.92, 0.92, 0.90), srgb(0.80, 0.06, 0.05), srgb(0.24, 0.28, 0.16), srgb(0.05, 0.05, 0.05));
    match item {
        Item::Health(_) => {
            m.of(Finish::Glossy).block(at(0.0, 0.0, 0.0), Vec3::new(0.42, 0.30, 0.16), 0.03, white);
            m.of(Finish::Glossy).block(at(0.0, 0.17, 0.0), Vec3::new(0.16, 0.05, 0.04), 0.01, dark);
            m.of(Finish::Glow).cuboid(Transform::IDENTITY, Vec3::new(0.20, 0.06, 0.168), red);
            m.of(Finish::Glow).cuboid(Transform::IDENTITY, Vec3::new(0.06, 0.20, 0.168), red);
        }
        Item::Armour(_) => {
            m.of(Finish::Cloth).block(at(0.0, 0.0, 0.0), Vec3::new(0.44, 0.46, 0.16), 0.05, srgb(0.10, 0.16, 0.30));
            for x in [-0.14, 0.14] {
                m.of(Finish::Cloth).block(at(x, 0.27, 0.0), Vec3::new(0.09, 0.14, 0.14), 0.03, srgb(0.10, 0.16, 0.30));
            }
            m.of(Finish::Glow).cuboid(Transform::IDENTITY, Vec3::new(0.24, 0.05, 0.166), srgb(0.25, 0.55, 0.95));
        }
        Item::Gun(slot) => return armoury::whole(slot),
        Item::Rounds(gun, _) => {
            m.of(Finish::Paint).block(Transform::IDENTITY, Vec3::new(0.32, 0.20, 0.17), 0.012, olive);
            m.of(Finish::Glow).cuboid(Transform::IDENTITY, Vec3::new(0.324, 0.05, 0.174), stripe(gun));
            m.of(Finish::Paint).block(at(0.0, 0.11, 0.0), Vec3::new(0.33, 0.03, 0.18), 0.01, olive * 0.7);
        }
        Item::Grenades(_) => {
            for x in [-0.08, 0.08] {
                m.of(Finish::Polymer).egg(at(x, 0.0, 0.0), Vec3::new(0.055, 0.075, 0.055), olive);
                m.of(Finish::Gunmetal).round(at(x, 0.06, 0.0), 0.02, 0.016, 0.05, 10, Vec3::splat(0.3));
            }
        }
        Item::Key([r, g, b]) => {
            m.of(Finish::Glow).block(Transform::IDENTITY, Vec3::new(0.30, 0.19, 0.02), 0.006, srgb(r, g, b));
            m.of(Finish::Glossy).cuboid(at(0.0, 0.05, 0.0), Vec3::new(0.301, 0.03, 0.024), dark);
        }
    }
    Arc::new(m)
}

/// Puts it over a place on the ground.
pub fn spawn(commands: &mut Commands, item: Item, ground: Vec3) -> Entity {
    // Guns are drawn life size and turn about their grips.
    let size = if matches!(item, Item::Gun(_)) { 1.15 } else { 1.0 };
    commands.spawn((item, Loose, Drawn(model(item)), Transform::from_translation(ground + Vec3::Y * 0.6).with_scale(Vec3::splat(size)), Visibility::default())).id()
}

/// Comes out only when whoever had it has fallen: seconds until then.
#[derive(Component)]
pub struct Late(pub f32);

/// They turn, so that one sees they can be had.
fn turn(mut commands: Commands, time: Res<Time>, mut items: Query<(Entity, &mut Transform, Option<&mut Late>), With<Item>>) {
    for (entity, mut at, late) in &mut items {
        at.rotate_y(1.4 * time.delta_secs());
        if let Some(mut late) = late {
            late.0 -= time.delta_secs();
            // The last third of a second it grows.
            at.scale = Vec3::splat((1.0 - late.0 / 0.35).clamp(0.01, 1.0));
            if late.0 <= 0.0 {
                commands.entity(entity).remove::<Late>();
            }
        }
    }
}

/// What the player walks over and has use for.
fn take(mut commands: Commands, tuning: Res<Tuning>, mut mission: ResMut<Mission>, mut players: Query<(&mut Player, &mut Arsenal, &Walker, &Transform)>, items: Query<(Entity, &Item, &Transform, Option<&Raises>), Without<Player>>, mut plays: MessageWriter<Play>) {
    let Ok((mut player, mut arsenal, walker, at)) = players.single_mut() else { return };
    if player.dead.is_some() {
        return;
    }
    let feet = walker.feet(at.translation);
    for (entity, item, at, raises) in &items {
        let to = at.translation - feet;
        if to.with_y(0.0).length() > 1.0 || !(-0.6..1.9).contains(&to.y) {
            continue;
        }
        let Some(text) = give(*item, &mut player, &mut arsenal, &tuning.guns) else { continue };
        commands.entity(entity).despawn();
        if let Some(Raises(flag)) = raises {
            mission.raise(flag);
            mission.say(if matches!(item, Item::Key(_)) { format!("took the {flag}") } else { text });
        } else {
            mission.say(text);
        }
        plays.write(Play::here(Sound::Take).gain(0.5));
    }
}

/// Nothing is taken that is of no use: it stays for later.
fn give(item: Item, player: &mut Player, arsenal: &mut Arsenal, guns: &[GunSpec; 4]) -> Option<String> {
    match item {
        Item::Health(much) => {
            if player.health >= 100.0 {
                return None;
            }
            player.health = (player.health + much).min(100.0);
            Some(format!("+{much:.0} health"))
        }
        Item::Armour(much) => {
            if player.armour >= 100.0 {
                return None;
            }
            player.armour = (player.armour + much).min(100.0);
            Some(format!("+{much:.0} armour"))
        }
        Item::Gun(slot) => {
            let new = !arsenal.has[slot];
            arsenal.has[slot] = true;
            if slot == LIFTER {
                return new.then(|| "the lifter: pulls, holds and throws things".into());
            }
            let rounds = guns[slot].magazine;
            if new {
                arsenal.loaded[slot] = rounds;
                arsenal.take_up(slot);
                return Some(guns[slot].name.clone());
            }
            arsenal.stock(slot, rounds).then(|| format!("+{rounds} for the {}", guns[slot].name))
        }
        Item::Rounds(slot, rounds) => arsenal.stock(slot, rounds).then(|| format!("+{rounds} for the {}", guns[slot].name)),
        Item::Grenades(more) => {
            let had = arsenal.grenades?;
            if had >= 6 {
                return None;
            }
            arsenal.grenades = Some((had + more).min(6));
            Some(format!("+{more} grenades"))
        }
        Item::Key(_) => Some("a key".into()),
    }
}

/// What a guard leaves behind.
pub fn dropped(luck: f32) -> Item {
    if luck < 0.15 {
        Item::Rounds(SHOTGUN, 4)
    } else if luck < 0.3 {
        Item::Health(15.0)
    } else {
        Item::Rounds(CARBINE, 15)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_of_no_use_stays_where_it_is() {
        let guns = GunSpec::all();
        let (mut player, mut arsenal) = (Player::default(), Arsenal::carrying(&[(0, 0)]));
        assert!(give(Item::Health(25.0), &mut player, &mut arsenal, &guns).is_none());
        player.health = 90.0;
        assert!(give(Item::Health(25.0), &mut player, &mut arsenal, &guns).is_some());
        assert_eq!(player.health, 100.0);
        assert!(give(Item::Gun(CARBINE), &mut player, &mut arsenal, &guns).is_some());
        assert_eq!((arsenal.loaded[CARBINE], arsenal.reserve[CARBINE]), (30, Some(0)));
        assert!(give(Item::Rounds(CARBINE, 20), &mut player, &mut arsenal, &guns).is_some());
        assert_eq!(arsenal.reserve[CARBINE], Some(20));
        // The yard's guns never run out, and want nothing.
        assert!(give(Item::Rounds(CARBINE, 20), &mut player, &mut Arsenal::default(), &guns).is_none());
    }
}
