//! Every sound is worked out at the start, from noise and decaying tones;
//! there are no recordings. Others ask for one with a [`Play`].

use std::{collections::HashMap, sync::Arc, time::Duration};

use bevy::{
    audio::{AddAudioSource, ChannelCount, Decodable, PlaybackMode, SampleRate, Source, Volume},
    prelude::*,
};

use crate::{
    guns::{CARBINE, PISTOL, RIFLE, SHOTGUN},
    harm::{Blast, Surface},
    player::Eyes,
    tools::Dice,
    tuning::Tuning,
};

const RATE: u32 = 32_000;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sound {
    Case,
    Knock(Surface),
    Step(Surface),
    Break(Surface),
    Strike(Surface),
    Hit,
    Click,
    Shot(usize),
    Rack(usize),
    Rustle,
    Shell,
    MagazineOut,
    MagazineIn,
    Ignite,
    Hum,
    Punt,
    Blast,
    Crack,
    Radio,
    /// Something taken, a door, something done.
    Take,
    Door,
    Chime,
}

/// Asks for a sound; `at`: where in the world, or at the ear.
#[derive(Message, Clone, Copy, Debug)]
pub struct Play {
    sound: Sound,
    at: Option<Vec3>,
    gain: f32,
    pitch: f32,
    after: f32,
}

impl Play {
    pub fn at(sound: Sound, at: Vec3) -> Self {
        Self { at: Some(at), ..Self::here(sound) }
    }
    pub fn here(sound: Sound) -> Self {
        Self { sound, at: None, gain: 1.0, pitch: 1.0, after: 0.0 }
    }
    pub fn gain(self, gain: f32) -> Self {
        Self { gain, ..self }
    }
    pub fn pitch(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }
    pub fn after(self, after: f32) -> Self {
        Self { after, ..self }
    }
}

/// A finished sound.
#[derive(Asset, TypePath, Clone)]
pub struct Clip(Arc<Vec<f32>>);

pub struct Tape(Arc<Vec<f32>>, usize);

impl Iterator for Tape {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.1 += 1;
        self.0.get(self.1 - 1).copied()
    }
}

impl Source for Tape {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.0.len() as f32 / RATE as f32))
    }
}

impl Decodable for Clip {
    type Decoder = Tape;
    fn decoder(&self) -> Tape {
        Tape(self.0.clone(), 0)
    }
}

/// Noise through a low-pass that closes from `bright` to `dull` Hz, dying
/// away over `last` seconds.
fn hiss(out: &mut Vec<f32>, dice: &mut Dice, from: f32, last: f32, bright: f32, dull: f32, gain: f32) {
    let start = (from * RATE as f32) as usize;
    let n = (last * 6.0 * RATE as f32) as usize;
    out.resize(out.len().max(start + n), 0.0);
    let (mut a, mut b) = (0.0, 0.0);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let fade = (-t / last).exp();
        let k = 1.0 - (-std::f32::consts::TAU * (dull + (bright - dull) * fade) / RATE as f32).exp();
        a += (dice.pm() - a) * k;
        b += (a - b) * k;
        out[start + i] += b * fade * gain * (t * 4000.0).min(1.0);
    }
}

/// A struck tone, falling to `sag` of its pitch.
fn ring(out: &mut Vec<f32>, from: f32, last: f32, hertz: f32, sag: f32, gain: f32) {
    let start = (from * RATE as f32) as usize;
    let n = (last * 6.0 * RATE as f32) as usize;
    out.resize(out.len().max(start + n), 0.0);
    let mut phase = 0.0;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let fade = (-t / last).exp();
        phase += hertz * (sag + (1.0 - sag) * fade) / RATE as f32;
        out[start + i] += (phase * std::f32::consts::TAU).sin() * fade * gain * (t * 2000.0).min(1.0);
    }
}

fn synthesise(sound: Sound) -> Vec<f32> {
    let mut o = Vec::new();
    let d = &mut Dice::new(7);
    let strike = |o: &mut Vec<f32>, d: &mut Dice, s: Surface, hard: f32| match s {
        Surface::Steel => {
            for (hz, g) in [(410.0, 0.30), (1090.0, 0.25), (1730.0, 0.18), (2890.0, 0.12)] {
                ring(o, 0.0, 0.12 * hard, hz, 1.0, g);
            }
            hiss(o, d, 0.0, 0.008, 9000.0, 3000.0, 0.8);
        }
        Surface::Wood => {
            ring(o, 0.0, 0.035, 230.0, 0.8, 0.6);
            ring(o, 0.0, 0.020, 610.0, 0.9, 0.3);
            hiss(o, d, 0.0, 0.014, 4000.0, 900.0, 0.8);
        }
        Surface::Glass => {
            for (hz, g) in [(2600.0, 0.22), (4100.0, 0.18), (6300.0, 0.10)] {
                ring(o, 0.0, 0.05 * hard, hz, 1.0, g);
            }
        }
        Surface::Concrete => {
            ring(o, 0.0, 0.018, 160.0, 0.7, 0.5);
            hiss(o, d, 0.0, 0.022, 5000.0, 1200.0, 1.2);
        }
        Surface::Dirt => hiss(o, d, 0.0, 0.035, 1800.0, 500.0, 1.8),
        Surface::Flesh | Surface::Fruit => hiss(o, d, 0.0, 0.040, 1100.0, 300.0, 2.6),
        Surface::Rubber => ring(o, 0.0, 0.045, 120.0, 0.7, 0.8),
    };
    match sound {
        Sound::Case => [(4200.0, 0.0), (5100.0, 0.09), (4700.0, 0.15)].into_iter().for_each(|(hz, t)| ring(&mut o, t, 0.02, hz, 1.0, 0.18)),
        Sound::Knock(s) => strike(&mut o, d, s, 1.0),
        Sound::Strike(s) => {
            strike(&mut o, d, s, 0.8);
            hiss(&mut o, d, 0.0, 0.010, 9000.0, 4000.0, 1.0);
        }
        Sound::Step(s) => match s {
            Surface::Steel | Surface::Wood => strike(&mut o, d, s, 0.4),
            _ => {
                hiss(&mut o, d, 0.0, 0.028, 1600.0, 500.0, 1.6);
                hiss(&mut o, d, 0.05, 0.022, 3500.0, 1500.0, 0.4);
            }
        },
        Sound::Break(s) => {
            for i in 0..9 {
                let t = i as f32 * 0.028 * d.unit().max(0.2);
                match s {
                    Surface::Glass => ring(&mut o, t, 0.05, 2500.0 + 4500.0 * d.unit(), 1.0, 0.14),
                    Surface::Fruit | Surface::Flesh => hiss(&mut o, d, t, 0.05, 1200.0, 300.0, 1.0),
                    _ => hiss(&mut o, d, t, 0.030, 5000.0, 700.0, 0.7),
                }
            }
        }
        Sound::Hit => {
            ring(&mut o, 0.0, 0.05, 110.0, 0.6, 0.9);
            hiss(&mut o, d, 0.0, 0.03, 1500.0, 400.0, 1.4);
        }
        Sound::Click => hiss(&mut o, d, 0.0, 0.004, 8000.0, 4000.0, 1.0),
        Sound::Shot(gun) => {
            // The crack, the thump, and the echo from the walls.
            let (body, low, tail) = match gun {
                PISTOL => (0.028, 190.0, 0.16),
                CARBINE => (0.034, 150.0, 0.24),
                SHOTGUN => (0.050, 95.0, 0.30),
                RIFLE => (0.055, 105.0, 0.42),
                _ => (0.03, 150.0, 0.2),
            };
            hiss(&mut o, d, 0.0, 0.006, 15000.0, 6000.0, 2.6);
            hiss(&mut o, d, 0.0, body, 7000.0, 900.0, 3.0);
            ring(&mut o, 0.0, body * 1.4, low, 0.45, 1.5);
            hiss(&mut o, d, 0.012, tail, 2200.0, 350.0, 1.1);
            hiss(&mut o, d, 0.11, tail, 1300.0, 250.0, 0.5);
        }
        Sound::Rack(_) => {
            for t in [0.0, 0.16] {
                hiss(&mut o, d, t, 0.010, 7000.0, 2500.0, 0.9);
                ring(&mut o, t, 0.014, 1500.0 + 900.0 * t, 0.9, 0.22);
            }
        }
        Sound::Rustle => hiss(&mut o, d, 0.0, 0.05, 2500.0, 1200.0, 0.5),
        Sound::Shell | Sound::MagazineIn => {
            hiss(&mut o, d, 0.0, 0.008, 6000.0, 2000.0, 1.0);
            ring(&mut o, 0.0, 0.012, 720.0, 0.9, 0.3);
        }
        Sound::MagazineOut => hiss(&mut o, d, 0.0, 0.016, 4500.0, 1500.0, 0.8),
        Sound::Ignite => hiss(&mut o, d, 0.0, 0.16, 1500.0, 500.0, 1.6),
        Sound::Hum => {
            ring(&mut o, 0.0, 0.16, 92.0, 1.0, 0.5);
            ring(&mut o, 0.0, 0.16, 186.0, 1.1, 0.3);
        }
        Sound::Punt => {
            ring(&mut o, 0.0, 0.10, 240.0, 0.25, 1.1);
            hiss(&mut o, d, 0.0, 0.06, 6000.0, 700.0, 1.2);
        }
        Sound::Blast => {
            hiss(&mut o, d, 0.0, 0.09, 6000.0, 500.0, 3.2);
            ring(&mut o, 0.0, 0.20, 72.0, 0.4, 1.8);
            hiss(&mut o, d, 0.03, 0.50, 1100.0, 160.0, 2.4);
        }
        Sound::Crack => hiss(&mut o, d, 0.0, 0.007, 14000.0, 7000.0, 1.6),
        Sound::Radio => {
            hiss(&mut o, d, 0.0, 0.05, 6000.0, 5000.0, 0.25);
            ring(&mut o, 0.03, 0.05, 1250.0, 1.0, 0.2);
            ring(&mut o, 0.12, 0.05, 950.0, 1.0, 0.2);
        }
        Sound::Take => {
            ring(&mut o, 0.0, 0.05, 620.0, 1.0, 0.35);
            ring(&mut o, 0.06, 0.07, 930.0, 1.0, 0.35);
        }
        Sound::Door => {
            hiss(&mut o, d, 0.0, 0.16, 2600.0, 700.0, 1.2);
            ring(&mut o, 0.0, 0.05, 130.0, 0.7, 0.7);
            ring(&mut o, 0.72, 0.03, 210.0, 0.7, 0.6);
        }
        Sound::Chime => {
            for (hz, t) in [(523.0, 0.0), (659.0, 0.11), (784.0, 0.22)] {
                ring(&mut o, t, 0.16, hz, 1.0, 0.28);
            }
        }
    }
    // Loud parts bend instead of breaking.
    o.iter_mut().for_each(|s| *s = s.tanh());
    o
}

#[derive(Resource, Default)]
struct Shelf(HashMap<Sound, Handle<Clip>>);

#[derive(Resource, Default)]
struct Later(Vec<Play>);

#[derive(Resource, Default)]
pub struct Muted(pub bool);

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Clip>().init_resource::<Shelf>().init_resource::<Later>().init_resource::<Muted>().add_systems(Update, (blasts, play).chain());
    }
}

fn blasts(mut blasts: MessageReader<Blast>, mut plays: MessageWriter<Play>) {
    for blast in blasts.read() {
        plays.write(Play::at(Sound::Blast, blast.at).gain(3.0).pitch(1.0 / blast.strength.max(0.2).powf(0.25)));
    }
}

fn play(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Time<Virtual>>,
    tuning: Res<Tuning>,
    keys: Res<ButtonInput<KeyCode>>,
    ears: Query<&GlobalTransform, With<Eyes>>,
    mut plays: MessageReader<Play>,
    mut later: ResMut<Later>,
    mut shelf: ResMut<Shelf>,
    mut muted: ResMut<Muted>,
    mut clips: ResMut<Assets<Clip>>,
    mut dice: Local<Dice>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        muted.0 = !muted.0;
    }
    let ear = ears.iter().next().map_or(Vec3::ZERO, |e| e.translation());
    // Sound takes its time over a distance.
    later.0.extend(plays.read().map(|p| Play { after: p.after + p.at.map_or(0.0, |at| at.distance(ear) / 343.0), ..*p }));
    let mut heard = 0;
    later.0.retain_mut(|p| {
        p.after -= time.delta_secs();
        if p.after > 0.0 {
            return true;
        }
        let far = p.at.map_or(0.0, |at| at.distance(ear));
        let gain = p.gain / (1.0 + far / 7.0) * tuning.controls.volume;
        heard += 1;
        if muted.0 || crate::tools::scripted() || gain < 0.004 || heard > 14 {
            return false;
        }
        let clip = shelf.0.entry(p.sound).or_insert_with(|| clips.add(Clip(Arc::new(synthesise(p.sound))))).clone();
        let settings = PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(gain.min(1.5)), speed: p.pitch * game.relative_speed().clamp(0.5, 1.0) * (1.0 + 0.04 * dice.pm()), ..default() };
        commands.spawn((AudioPlayer(clip), settings));
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_sound() {
        for sound in [Sound::Shot(PISTOL), Sound::Shot(RIFLE), Sound::Blast, Sound::Knock(Surface::Steel), Sound::Break(Surface::Glass), Sound::Step(Surface::Dirt), Sound::Hum, Sound::Take, Sound::Door, Sound::Chime] {
            let clip = synthesise(sound);
            assert!(clip.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{sound:?}");
            assert!(clip.iter().any(|s| s.abs() > 0.1), "{sound:?} is silent");
            assert!(clip.last().unwrap().abs() < 0.02, "{sound:?} ends with a click");
        }
    }
}
