//! What stands over the paused game: how the level went, where to go, and
//! the controls. Whether the game runs is up to `controls::pause`.

use bevy::prelude::*;

use crate::{
    controls::Playing,
    editor::Editor,
    lens::Quality,
    mission::{Mission, Place},
    photo::Photo,
    plan,
    settings::{Best, clock},
    sound::Muted,
};

/// Which place is chosen, but not gone to yet.
#[derive(Resource)]
pub struct Menu {
    pub chosen: Place,
    /// Whether it says who made what, instead.
    pub credits: bool,
}

/// The first level: that is where a new game begins.
impl Default for Menu {
    fn default() -> Self {
        Self { chosen: Place(1), credits: false }
    }
}

impl Menu {
    pub fn step(&mut self, by: i32) {
        let all = places();
        let now = all.iter().position(|p| *p == self.chosen).unwrap_or(0);
        self.chosen = all[(now as i32 + by).rem_euclid(all.len() as i32) as usize];
    }
}

/// All there are, as they are listed: what the editor tries, if it does, the
/// levels, one's own after them, and the yard.
fn places() -> Vec<Place> {
    let trial = plan::trial().map(|_| Place::TRIAL);
    trial.into_iter().chain((1..Place::count()).chain([0]).map(Place)).collect()
}

/// How many of them are shown at once.
const ROWS: usize = 6;

/// So many that the chosen one is among them, in the middle if it can be.
fn window(chosen: usize, all: usize) -> std::ops::Range<usize> {
    let first = chosen.saturating_sub(ROWS / 2).min(all.saturating_sub(ROWS));
    first..(first + ROWS).min(all)
}

const HELP: &str = "                 mouse + keys      keys alone         Xbox pad
 walk            W A S D           W A S D            left stick
 look            mouse             arrows             right stick
 fire            left button       F / Enter          RT
 aim             right button      Q (stays)          LT
 run             left Shift        left Shift         L3
 jump / crouch   Space / Ctrl, C   Space / C          A / B, R3
   up on things: jump at them; to slide: crouch while running
 reload          R                 R                  X
 grenade         G                 G                  LB
 take, press     E                 E                  RB
 next gun        wheel, 1-5        1-5, X             Y, D-pad left/right
 slow motion     T                 T                  Back
 pause           Esc               Esc                Start

 5 is the lifter: aim pulls and holds, fire throws.
 In the yard B puts a thing down and V chooses which (D-pad up, down).
 F1 numbers to play with   F2 how well it is drawn   F5 start the place again   F11 full screen
 O another sky             M no sound";

/// Whoever passes on a built bumm has to say what the MPL-2.0 is for, and
/// where its source is: see THIRD-PARTY.md.
const CREDITS: &str = "bumm is made with

 Bevy, avian, egui and many other crates    licenses/crates.md has them all
 bevy-human 1.0.0, by jakubczachor          the opponents' bodies; MIT
 Infinite Props runtime 2.2.0               what paints them; MPL-2.0, its source is at
                                            https://crates.io/crates/infinite_props/2.2.0
 MakeHuman                                  the shape of the bodies; CC0
 Quaternius, Universal Animation Library    how they move; CC0
 Hack                                       these letters; MIT and Bitstream Vera's license

 bumm itself is under the MIT license or the Apache License 2.0, as you like.
 THIRD-PARTY.md and the folder licenses have all the terms.


 Esc, Enter, a click, A: back";

#[derive(Component)]
struct Page;

#[derive(Component)]
struct Words;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>().add_systems(Startup, build).add_systems(Update, write);
    }
}

fn build(mut commands: Commands) {
    let node = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    commands.spawn((Page, node, GlobalZIndex(5), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.74)), Visibility::Hidden)).with_child((Words, Text::default(), TextFont { font_size: FontSize::Px(16.0), ..default() }));
}

fn page(menu: &Menu, place: Place, mission: &Mission, best: &Best, now: &str) -> String {
    if menu.credits {
        return CREDITS.into();
    }
    let mut text = if mission.over {
        let record = if best.fresh { "    the best so far" } else { "" };
        format!("{}: done\n\n time {}{record}    opponents {} of {}    died {}\n\n", place.name(), clock(mission.time), mission.fallen, mission.posted, mission.deaths)
    } else if mission.time == 0.0 {
        "bumm\n\n".into()
    } else {
        format!("bumm: paused\n\n{}", mission.step().map_or(String::new(), |(what, _)| format!(" {what}.\n\n")))
    };
    let all = places();
    let rows = window(all.iter().position(|p| *p == menu.chosen).unwrap_or(0), all.len());
    let more = |there: bool| if there { "     …\n" } else { "" };
    text += more(rows.start > 0);
    for p in all[rows.clone()].iter().copied() {
        let mark = if p == menu.chosen { ">" } else { " " };
        let here = if p == place && mission.time > 0.0 && !mission.over { "   (you are here)" } else { "" };
        let time = best.of(p).map_or(String::new(), |t| format!("   best {}", clock(t)));
        let trial = if p == Place::TRIAL { "from the editor: " } else { "" };
        text += &format!(" {mark} {trial}{}{time}{here}\n", p.name());
    }
    text += more(rows.end < all.len());
    let go = if menu.chosen == place && !mission.over && mission.time > 0.0 { "go on" } else { "start" };
    let photo = if mission.time > 0.0 { "     P, Y: take pictures" } else { "" };
    text + &format!("\n Up, down, wheel: choose     Enter, a click, A: {go}{photo}\n F4: make levels of your own     L, X: who made what\n\n{HELP}\n\n {now}")
}

fn write(playing: Res<Playing>, menu: Res<Menu>, place: Res<Place>, mission: Res<Mission>, photo: Res<Photo>, editor: Res<Editor>, best: Res<Best>, quality: Res<Quality>, muted: Res<Muted>, mut shown: Single<&mut Visibility, With<Page>>, mut words: Single<&mut Text, With<Words>>) {
    shown.set_if_neq(if playing.0 || photo.on || editor.open { Visibility::Hidden } else { Visibility::Inherited });
    if !playing.0 {
        let now = format!("{}, sound: {}", quality.name(), if muted.0 { "off" } else { "on" });
        let new = page(&menu, *place, &mission, &best, &now);
        if words.0 != new {
            words.0 = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_place_is_always_on_the_page() {
        for all in 1..30 {
            for chosen in 0..all {
                let rows = window(chosen, all);
                assert!(rows.contains(&chosen) && rows.len() == all.min(ROWS), "{chosen} of {all}: {rows:?}");
            }
        }
        let mut menu = Menu::default();
        for _ in 0..places().len() {
            menu.step(1);
        }
        assert_eq!(menu.chosen, Place(1));
    }
}
