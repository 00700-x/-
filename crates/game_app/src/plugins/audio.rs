use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use rand::Rng;

use crate::vfx_rng::VfxRng;

/// 只读音效通知队列（严格单向消费 CombatEvent，绝不回写 game_core）
#[derive(Debug, Clone, Copy)]
pub enum SfxKind {
    Slash,
    Hit,
    ArmorBreak,
    Lightning,
    FireBlast,
    MountainSeal,
    RoomClear,
}

#[derive(Resource, Default)]
pub struct PendingSfx(pub Vec<SfxKind>);

#[derive(Resource)]
struct SfxBank {
    slash: Handle<AudioSource>,
    hit: Handle<AudioSource>,
    armor_break: Handle<AudioSource>,
    lightning: Handle<AudioSource>,
    fire_blast: Handle<AudioSource>,
    mountain_seal: Handle<AudioSource>,
    room_clear: Handle<AudioSource>,
    enabled: bool,
}

pub struct ProceduralAudioPlugin;

impl Plugin for ProceduralAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingSfx>()
            .add_systems(Startup, build_sfx_bank)
            .add_systems(Update, drain_sfx_queue);
    }
}

fn build_sfx_bank(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut make = |samples: Vec<f32>| -> Handle<AudioSource> {
        sources.add(AudioSource {
            bytes: encode_wav_mono_16(&samples, 22_050).into(),
        })
    };

    commands.insert_resource(SfxBank {
        slash: make(synth_brush_slash(22_050)),
        hit: make(synth_hit_thud(22_050)),
        armor_break: make(synth_gong_break(22_050)),
        lightning: make(synth_thunder_zap(22_050)),
        fire_blast: make(synth_fire_burst(22_050)),
        mountain_seal: make(synth_temple_bell(22_050)),
        room_clear: make(synth_guzheng_chime(22_050)),
        enabled: true,
    });
}

fn drain_sfx_queue(
    mut commands: Commands,
    mut queue: ResMut<PendingSfx>,
    bank: Option<Res<SfxBank>>,
    mut vfx_rng: ResMut<VfxRng>,
) {
    let Some(bank) = bank else {
        queue.0.clear();
        return;
    };
    if !bank.enabled || queue.0.is_empty() {
        queue.0.clear();
        return;
    }

    // 每帧最多播放 4 个音效，避免高密度连锁雷爆音
    for sfx in queue.0.drain(..).take(4) {
        let (handle, vol, jitter) = match sfx {
            SfxKind::Slash => (bank.slash.clone(), 0.22, 0.08),
            SfxKind::Hit => (bank.hit.clone(), 0.30, 0.12),
            SfxKind::ArmorBreak => (bank.armor_break.clone(), 0.55, 0.05),
            SfxKind::Lightning => (bank.lightning.clone(), 0.20, 0.14),
            SfxKind::FireBlast => (bank.fire_blast.clone(), 0.32, 0.10),
            SfxKind::MountainSeal => (bank.mountain_seal.clone(), 0.58, 0.03),
            SfxKind::RoomClear => (bank.room_clear.clone(), 0.40, 0.0),
        };
        let speed = if jitter > 0.0 {
            vfx_rng.0.gen_range((1.0 - jitter)..(1.0 + jitter))
        } else {
            1.0
        };
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::new(vol))
                .with_speed(speed),
        ));
    }
}

fn encode_wav_mono_16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let v = (clamped * 32_767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn pseudo_noise(i: usize) -> f32 {
    let x = ((i as u32).wrapping_mul(1664525).wrapping_add(1013904223)) as f32 / u32::MAX as f32;
    x * 2.0 - 1.0
}

fn synth_brush_slash(sr: u32) -> Vec<f32> {
    let n = (sr as f32 * 0.12) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let env = (1.0 - i as f32 / n as f32).powf(1.8);
            let sweep = (2.0 * std::f32::consts::PI * (420.0 - 260.0 * t / 0.12) * t).sin();
            (pseudo_noise(i) * 0.35 + sweep * 0.25) * env
        })
        .collect()
}

fn synth_hit_thud(sr: u32) -> Vec<f32> {
    let n = (sr as f32 * 0.09) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let env = (-t * 36.0).exp();
            let body = (2.0 * std::f32::consts::PI * (150.0 - 80.0 * t / 0.09) * t).sin();
            (body * 0.75 + pseudo_noise(i) * 0.20) * env
        })
        .collect()
}

/// 破甲：古铜锣震鸣
fn synth_gong_break(sr: u32) -> Vec<f32> {
    let n = (sr as f32 * 0.52) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let env = (-t * 5.2).exp();
            let f1 = (2.0 * std::f32::consts::PI * 220.0 * t).sin();
            let f2 = (2.0 * std::f32::consts::PI * 311.0 * t).sin();
            let f3 = (2.0 * std::f32::consts::PI * 468.0 * t).sin();
            let snap = pseudo_noise(i) * (-t * 42.0).exp() * 0.45;
            (f1 * 0.45 + f2 * 0.35 + f3 * 0.22) * env + snap
        })
        .collect()
}

fn synth_thunder_zap(sr: u32) -> Vec<f32> {
    let n = (sr as f32 * 0.14) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let env = (-t * 20.0).exp();
            let crack = pseudo_noise(i) * 0.5;
            let z = (2.0 * std::f32::consts::PI * (980.0 - 650.0 * t / 0.14) * t).sin() * 0.35;
            (crack + z) * env
        })
        .collect()
}

fn synth_fire_burst(sr: u32) -> Vec<f32> {
    let n = (sr as f32 * 0.26) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let env = (-t * 11.0).exp();
            let boom = (2.0 * std::f32::consts::PI * 95.0 * t).sin() * 0.48;
            (boom + pseudo_noise(i) * 0.45) * env
        })
        .collect()
}

/// 镇山大印：古刹钟鸣 + 低频震颤
fn synth_temple_bell(sr: u32) -> Vec<f32> {
    let n = (sr as f32 * 0.85) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let env = (-t * 3.4).exp();
            let b1 = (2.0 * std::f32::consts::PI * 110.0 * t).sin();
            let b2 = (2.0 * std::f32::consts::PI * 221.5 * t).sin();
            let b3 = (2.0 * std::f32::consts::PI * 334.0 * t).sin();
            (b1 * 0.55 + b2 * 0.28 + b3 * 0.16) * env
        })
        .collect()
}

/// 清房：五声音阶古筝清音（宫商角徵）
fn synth_guzheng_chime(sr: u32) -> Vec<f32> {
    let notes = [523.25_f32, 587.33, 659.25, 783.99];
    let n = (sr as f32 * 0.65) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let mut acc = 0.0;
            for (idx, &freq) in notes.iter().enumerate() {
                let start = idx as f32 * 0.09;
                if t >= start {
                    let lt = t - start;
                    let env = (-lt * 6.5).exp();
                    acc += (2.0 * std::f32::consts::PI * freq * lt).sin() * env * 0.26;
                }
            }
            acc
        })
        .collect()
}
