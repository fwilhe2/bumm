//! What stands over the paused game: how the level went, where to go, and
//! the controls. Whether the game runs is up to `controls::pause`.

use bevy::prelude::*;

use crate::{
    controls::Playing,
    mission::{Mission, Place},
};

/// Which place is chosen, but not gone to yet.
#[derive(Resource)]
pub struct Menu {
    pub chosen: Place,
}

/// The first level: that is where a new game begins.
impl Default for Menu {
    fn default() -> Self {
        Self { chosen: Place(1) }
    }
}

impl Menu {
    pub fn step(&mut self, by: i32) {
        self.chosen = Place((self.chosen.0 as i32 + by).rem_euclid(Place::COUNT as i32) as usize);
    }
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

fn page(menu: &Menu, place: Place, mission: &Mission) -> String {
    let mut text = if mission.over {
        let (min, sec) = (mission.time as u32 / 60, mission.time as u32 % 60);
        format!("{}: done\n\n time {min}:{sec:02}    opponents {} of {}    died {}\n\n", place.name(), mission.fallen, mission.posted, mission.deaths)
    } else if mission.time == 0.0 {
        "bumm\n\n".into()
    } else {
        format!("bumm: paused\n\n{}", mission.step().map_or(String::new(), |(what, _)| format!(" {what}.\n\n")))
    };
    for i in (1..Place::COUNT).chain([0]) {
        let p = Place(i);
        let mark = if p == menu.chosen { ">" } else { " " };
        let here = if p == place && mission.time > 0.0 && !mission.over { "   (you are here)" } else { "" };
        text += &format!(" {mark} {}{here}\n", p.name());
    }
    let go = if menu.chosen == place && !mission.over && mission.time > 0.0 { "go on" } else { "start" };
    text + &format!("\n Up, down: choose     Enter, a click, A: {go}\n\n\n{HELP}")
}

fn write(playing: Res<Playing>, menu: Res<Menu>, place: Res<Place>, mission: Res<Mission>, mut shown: Single<&mut Visibility, With<Page>>, mut words: Single<&mut Text, With<Words>>) {
    shown.set_if_neq(if playing.0 { Visibility::Hidden } else { Visibility::Inherited });
    if !playing.0 {
        let new = page(&menu, *place, &mission);
        if words.0 != new {
            words.0 = new;
        }
    }
}
