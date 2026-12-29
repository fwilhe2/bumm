//! Nothing is drawn until its shaders are compiled, which takes a while the
//! first time: a plain screen with the name until then, and the game waits.
//! The line under the name grows as they get ready.

use bevy::{
    prelude::*,
    render::{ExtractSchedule, MainWorld, RenderApp, render_resource::PipelineCache},
};

/// Whether everything on the screen can be drawn.
#[derive(Resource, Default)]
struct Ready {
    now: bool,
    /// Frames in a row it could.
    frames: u32,
    /// How many shaders are ready, of how many asked for so far.
    done: (usize, usize),
}

/// What hangs before it all; while it does, the game waits.
#[derive(Component)]
pub struct Curtain;

/// How far the line has come; it never goes back.
#[derive(Component, Default)]
struct Line(f32);

const WIDTH: f32 = 420.0;
/// Then it goes up whatever is missing, s: something may never get ready.
const LONGEST: f32 = 60.0;
/// How long it takes to fade, s.
const FADE: f32 = 0.35;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        // Pictures wait for their shaders by themselves, see `main`.
        if crate::tools::scripted() {
            return;
        }
        app.init_resource::<Ready>().add_systems(Startup, hang).add_systems(Update, lift.run_if(any_with_component::<Curtain>));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, look);
        }
    }
}

fn look(mut main: ResMut<MainWorld>, pipelines: Res<PipelineCache>) {
    if let Some(mut ready) = main.get_resource_mut::<Ready>() {
        let (waiting, all) = (pipelines.waiting_pipelines().count(), pipelines.pipelines().count());
        ready.now = waiting == 0;
        ready.done = (all.saturating_sub(waiting), all);
    }
}

fn hang(mut commands: Commands, mut time: ResMut<Time<Virtual>>) {
    time.pause();
    let node = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: px(12), ..default() };
    commands.spawn((Curtain, node, BackgroundColor(Color::srgb(0.035, 0.04, 0.045)), GlobalZIndex(100))).with_children(|curtain| {
        curtain.spawn((Text::new("bumm"), TextFont { font_size: FontSize::Px(72.0), ..default() }));
        curtain.spawn((Node { width: px(WIDTH), height: px(5), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_children(|whole| {
            whole.spawn((Line::default(), Node { width: px(0), height: percent(100), ..default() }, BackgroundColor(Color::srgb(1.0, 0.85, 0.35))));
        });
    });
}

/// `controls::pause` lets the game run, or not, once the curtain is gone.
fn lift(mut commands: Commands, mut ready: ResMut<Ready>, real: Res<Time<Real>>, curtain: Single<(Entity, &mut BackgroundColor), With<Curtain>>, mut line: Query<(&mut Line, &mut Node)>, mut fading: Local<Option<f32>>) {
    let (entity, mut color) = curtain.into_inner();
    // A few frames in a row: what is drawn asks for its shaders only then.
    ready.frames = if ready.now { ready.frames + 1 } else { 0 };
    if let Ok((mut line, mut node)) = line.single_mut() {
        let (done, all) = ready.done;
        line.0 = line.0.max(done as f32 / all.max(1) as f32);
        node.width = px(WIDTH * line.0);
    }
    if let Some(left) = &mut *fading {
        *left -= real.delta_secs();
        color.0 = color.0.with_alpha((*left / FADE).clamp(0.0, 1.0));
        if *left <= 0.0 {
            commands.entity(entity).despawn();
        }
    } else if (ready.frames > 12 && real.elapsed_secs() > 0.5) || real.elapsed_secs() > LONGEST {
        *fading = Some(FADE);
        commands.entity(entity).despawn_related::<Children>();
    }
}
