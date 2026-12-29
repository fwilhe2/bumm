//! How well the picture is drawn, for computers fast and slow (`F2`, or
//! `BUMM_QUALITY=low|medium|high`), and what hits, blasts and bullets close
//! by do to it.

use bevy::{
    anti_alias::{contrast_adaptive_sharpening::ContrastAdaptiveSharpening, taa::TemporalAntiAliasing},
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, FogVolume, VolumetricFog, VolumetricLight},
    pbr::{ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::{effect_stack::ChromaticAberration, motion_blur::MotionBlur},
    prelude::*,
    render::{render_resource::{TextureFormat, TextureFormatFeatureFlags}, renderer::RenderAdapter},
};
use serde::{Deserialize, Serialize};

use crate::{mission::Mission, player::Player, sky::Mood, tuning::Tuning};

#[derive(Resource, Clone, Copy, PartialEq, Eq, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub enum Quality {
    /// Light, shadows from the sun, smooth edges.
    Low,
    /// Also shade where things touch.
    #[default]
    Medium,
    /// Also shade in every corner, light in the air, and movement that
    /// blurs.
    High,
}

impl Quality {
    fn next(self) -> Self {
        match self {
            Quality::Low => Quality::Medium,
            Quality::Medium => Quality::High,
            Quality::High => Quality::Low,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "picture: low",
            Quality::Medium => "picture: medium",
            Quality::High => "picture: high",
        }
    }
}

/// The air that light shows in.
#[derive(Component)]
struct Haze;

pub struct LensPlugin;

impl Plugin for LensPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(match std::env::var("BUMM_QUALITY").as_deref() {
            Ok("low") => Quality::Low,
            Ok("high") => Quality::High,
            _ => Quality::default(),
        })
        .add_systems(Update, (choose, grind, jar).chain());
    }
}

fn choose(keys: Res<ButtonInput<KeyCode>>, mut quality: ResMut<Quality>, mut mission: ResMut<Mission>) {
    if keys.just_pressed(KeyCode::F2) {
        *quality = quality.next();
        mission.say(quality.name());
    }
}

/// Fits the camera and the sun out for it.
fn grind(
    mut commands: Commands,
    quality: Res<Quality>,
    mood: Res<Mood>,
    cameras: Query<Entity, With<Camera3d>>,
    suns: Query<Entity, With<DirectionalLight>>,
    haze: Query<Entity, With<Haze>>,
    mut shadows: ResMut<DirectionalLightShadowMap>,
    card: Option<Res<RenderAdapter>>,
    mut done: Local<Option<(Quality, Mood)>>,
) {
    let (Ok(camera), Ok(sun)) = (cameras.single(), suns.single()) else { return };
    if *done == Some((*quality, *mood)) {
        return;
    }
    *done = Some((*quality, *mood));
    let quality = *quality;
    if quality == Quality::High {
        commands.entity(sun).insert(VolumetricLight);
    } else {
        commands.entity(sun).remove::<VolumetricLight>();
    }
    // Every step of the shadows draws the place once more.
    let (steps, far) = if quality == Quality::Low { (2, 70.0) } else { (3, 110.0) };
    commands.entity(sun).insert(CascadeShadowConfigBuilder { num_cascades: steps, maximum_distance: far, first_cascade_far_bound: 9.0, ..default() }.build());
    let two = card.is_some_and(|card| [TextureFormat::Rgba16Float, TextureFormat::Depth32Float].into_iter().all(|f| card.get_texture_format_features(f).flags.contains(TextureFormatFeatureFlags::MULTISAMPLE_X2)));
    let mut camera = commands.entity(camera);
    camera.remove::<(ContactShadows, ScreenSpaceAmbientOcclusion, TemporalAntiAliasing, ContrastAdaptiveSharpening, MotionBlur, VolumetricFog)>();
    camera.remove::<(DepthPrepass, NormalPrepass, MotionVectorPrepass)>();
    // Depth first pays for itself: nothing is painted that something hides.
    camera.insert(DepthPrepass);
    camera.insert(match quality {
        // Every card can take four looks a pixel, but not every one two:
        // there the game would quit.
        Quality::Low if two => Msaa::Sample2,
        Quality::Low => Msaa::Sample4,
        Quality::Medium => Msaa::Sample4,
        Quality::High => Msaa::Off,
    });
    if quality >= Quality::Medium {
        camera.insert(ContactShadows { linear_steps: 12, thickness: 0.08, length: 0.25 });
    }
    if quality == Quality::High {
        camera.insert((
            ScreenSpaceAmbientOcclusion { quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium, ..default() },
            TemporalAntiAliasing::default(),
            ContrastAdaptiveSharpening { enabled: true, sharpening_strength: 0.35, ..default() },
            MotionBlur { shutter_angle: 0.28, samples: 2 },
            VolumetricFog { ambient_intensity: 0.0, step_count: 28, ..default() },
        ));
    }
    shadows.size = if quality == Quality::Low { 1536 } else { 2048 };
    for entity in &haze {
        commands.entity(entity).despawn();
    }
    // Low sun, dust in the air: only then one sees its rays.
    let density = match *mood {
        Mood::Afternoon => 0.0035,
        Mood::Sunset => 0.010,
        Mood::Overcast => 0.0,
        Mood::Night => 0.012,
    };
    if quality == Quality::High && density > 0.0 {
        commands.spawn((Haze, FogVolume { density_factor: density, absorption: 0.05, scattering: 0.5, ..default() }, Transform::from_xyz(0.0, 5.0, 0.0).with_scale(Vec3::new(140.0, 14.0, 140.0))));
    }
}

/// Colours part for a moment when one is hit, or nearly.
fn jar(mut commands: Commands, tuning: Res<Tuning>, player: Single<&Player>, cameras: Query<(Entity, Has<ChromaticAberration>), With<Camera3d>>, mut fringes: Query<&mut ChromaticAberration>) {
    let much = (player.hit_from.1.powi(2) * 0.9 + player.pressed * 0.35 + if player.health < 30.0 { 0.2 } else { 0.0 }) * tuning.controls.shake.min(1.0);
    for (camera, has) in &cameras {
        // Nothing to see, nothing to pay for.
        match (much > 0.02, has) {
            (true, false) => {
                commands.entity(camera).insert(ChromaticAberration { intensity: 0.0, max_samples: 6, ..default() });
            }
            (false, true) => {
                commands.entity(camera).remove::<ChromaticAberration>();
            }
            _ => {}
        }
        if let Ok(mut fringe) = fringes.get_mut(camera) {
            fringe.intensity = 0.02 * much;
        }
    }
}
