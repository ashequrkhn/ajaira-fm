use std::fs;
use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavSpec, WavWriter};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::models::{ClipMetadata, SoundboardConfig};

pub const CLIPS_SUBDIR: &str = "clips";
pub const CONFIG_FILENAME: &str = "soundboard.json";
pub const ENGINE_SAMPLE_RATE: u32 = 48_000;

/// Decoded stereo audio buffer at `sample_rate` Hz.
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub samples_stereo: Vec<f32>,
    pub sample_rate: u32,
}

impl DecodedAudio {
    pub fn duration_secs(&self) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        (self.samples_stereo.len() / 2) as f32 / self.sample_rate as f32
    }
}

/// Load `soundboard.json` from `root`, or return defaults if missing.
pub fn load_config(root: &Path) -> SoundboardConfig {
    let path = root.join(CONFIG_FILENAME);
    match fs::read_to_string(&path) {
        Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
        Err(_) => SoundboardConfig::default(),
    }
}

/// Save `soundboard.json` to `root`.
pub fn save_config(root: &Path, config: &SoundboardConfig) -> Result<(), String> {
    let path = root.join(CONFIG_FILENAME);
    let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("Failed to write {}: {}", path.display(), e))
}

/// Sanitize a user-provided clip name into a safe Windows filename stem.
pub fn sanitize_clip_filename(name: &str) -> String {
    let sanitized: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = sanitized.trim_matches(|c| c == '.' || c == ' ');
    if trimmed.is_empty() {
        "clip".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Generate a unique path in `<root>/clips/<name>.wav` and its relative path.
pub fn unique_clip_path(root: &Path, name: &str) -> (PathBuf, String) {
    let clips_dir = root.join(CLIPS_SUBDIR);
    let stem = sanitize_clip_filename(name);
    let mut candidate = format!("{}.wav", stem);
    let mut counter = 2usize;

    while clips_dir.join(&candidate).exists() {
        candidate = format!("{}_{}.wav", stem, counter);
        counter += 1;
    }

    let abs = clips_dir.join(&candidate);
    let rel = format!("{}/{}", CLIPS_SUBDIR, candidate);
    (abs, rel)
}

/// Delete a clip's `.wav` file from `<root>/<relative_path>`.
pub fn delete_clip_file(root: &Path, relative_path: &str) {
    let path = root.join(relative_path);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

/// Rename a clip's `.wav` file on disk inside `clips/` when the clip is renamed.
pub fn rename_clip_file(root: &Path, old_rel_path: &str, new_name: &str) -> Result<String, String> {
    let old_abs = root.join(old_rel_path);
    if !old_abs.exists() {
        return Ok(old_rel_path.to_string());
    }
    let desired_stem = sanitize_clip_filename(new_name);
    let current_stem = old_abs
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if current_stem == desired_stem {
        return Ok(old_rel_path.to_string());
    }
    let (new_abs, new_rel) = unique_clip_path(root, new_name);
    fs::rename(&old_abs, &new_abs)
        .map_err(|e| format!("Failed to rename clip file: {}", e))?;
    Ok(new_rel)
}

/// Decode any supported audio file (`.mp3`, `.wav`, `.ogg`, `.flac`, `.m4a`, `.aac`)
/// into interleaved stereo `f32` samples resampled to `target_rate` Hz.
pub fn decode_audio_file(path: &Path, target_rate: u32) -> Result<DecodedAudio, String> {
    let file = fs::File::open(path)
        .map_err(|e| format!("Could not open '{}': {}", path.display(), e))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or invalid audio file: {}", e))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "No audio track found in file".to_string())?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    let source_rate = codec_params.sample_rate.unwrap_or(target_rate);

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Failed to initialize audio decoder: {}", e))?;

    let mut stereo_samples: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => return Err(format!("Error reading audio packet: {}", e)),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let channels = spec.channels.count().max(1);

                let buf = sample_buf.get_or_insert_with(|| {
                    SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
                });
                buf.copy_interleaved_ref(decoded);
                let data = buf.samples();

                match channels {
                    1 => {
                        for &s in data {
                            stereo_samples.push(s);
                            stereo_samples.push(s);
                        }
                    }
                    2 => {
                        stereo_samples.extend_from_slice(data);
                    }
                    n => {
                        for frame in data.chunks_exact(n) {
                            stereo_samples.push(frame[0]);
                            stereo_samples.push(frame[1]);
                        }
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(format!("Audio decode error: {}", e)),
        }
    }

    if stereo_samples.is_empty() {
        return Err("Decoded audio file contains no samples".to_string());
    }

    let resampled = if source_rate != target_rate {
        resample_stereo(&stereo_samples, source_rate, target_rate)
    } else {
        stereo_samples
    };

    Ok(DecodedAudio {
        samples_stereo: resampled,
        sample_rate: target_rate,
    })
}

/// Linear-interpolation resampler for interleaved stereo `f32` audio.
pub fn resample_stereo(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || input.len() < 2 {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let out_frames = ((in_frames as f64) * (to_rate as f64) / (from_rate as f64)).round() as usize;
    if out_frames == 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(out_frames * 2);
    let ratio = from_rate as f64 / to_rate as f64;

    for i in 0..out_frames {
        let src_pos = i as f64 * ratio;
        let idx0 = (src_pos.floor() as usize).min(in_frames - 1);
        let idx1 = (idx0 + 1).min(in_frames - 1);
        let frac = (src_pos - idx0 as f64) as f32;

        let l0 = input[idx0 * 2];
        let r0 = input[idx0 * 2 + 1];
        let l1 = input[idx1 * 2];
        let r1 = input[idx1 * 2 + 1];

        out.push(l0 + (l1 - l0) * frac);
        out.push(r0 + (r1 - r0) * frac);
    }

    out
}

/// Slice `[start_secs..end_secs]` from interleaved stereo `f32` audio.
pub fn slice_stereo_range(
    samples_stereo: &[f32],
    sample_rate: u32,
    start_secs: f32,
    end_secs: f32,
) -> &[f32] {
    let total_frames = samples_stereo.len() / 2;
    if total_frames == 0 {
        return &[];
    }
    let start_frame = ((start_secs.max(0.0) * sample_rate as f32).round() as usize)
        .min(total_frames.saturating_sub(1));
    let end_frame = ((end_secs.max(0.0) * sample_rate as f32).round() as usize)
        .clamp(start_frame + 1, total_frames);

    &samples_stereo[start_frame * 2..end_frame * 2]
}

/// Write interleaved stereo `f32` audio to a 16-bit PCM `.wav` file, creating parent dirs.
pub fn export_trimmed_wav(
    samples_stereo: &[f32],
    sample_rate: u32,
    start_secs: f32,
    end_secs: f32,
    dest_path: &Path,
) -> Result<f32, String> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create clips directory: {}", e))?;
    }

    let sliced = slice_stereo_range(samples_stereo, sample_rate, start_secs, end_secs);
    if sliced.is_empty() {
        return Err("Trimmed audio selection is empty".to_string());
    }

    let spec = WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };

    let mut writer = WavWriter::create(dest_path, spec)
        .map_err(|e| format!("Failed to create WAV file '{}': {}", dest_path.display(), e))?;

    for &sample in sliced {
        let clamped = sample.clamp(-1.0, 1.0);
        let pcm = (clamped * i16::MAX as f32) as i16;
        writer
            .write_sample(pcm)
            .map_err(|e| format!("Failed writing WAV sample: {}", e))?;
    }

    writer
        .finalize()
        .map_err(|e| format!("Failed finalizing WAV file: {}", e))?;

    let duration = (sliced.len() / 2) as f32 / sample_rate as f32;
    Ok(duration)
}

/// Compute `num_bars` normalized peak values (`0.0..=1.0`) for waveform visualization.
pub fn compute_waveform_peaks(samples_stereo: &[f32], num_bars: usize) -> Vec<f32> {
    if samples_stereo.is_empty() || num_bars == 0 {
        return vec![0.0; num_bars];
    }

    let total_frames = samples_stereo.len() / 2;
    let frames_per_bar = (total_frames / num_bars).max(1);
    let mut peaks = Vec::with_capacity(num_bars);

    for bar in 0..num_bars {
        let start_frame = (bar * total_frames) / num_bars;
        let end_frame = (((bar + 1) * total_frames) / num_bars)
            .max(start_frame + frames_per_bar)
            .min(total_frames);

        let mut max_amp = 0.0f32;
        for frame in start_frame..end_frame {
            let l = samples_stereo[frame * 2].abs();
            let r = samples_stereo[frame * 2 + 1].abs();
            max_amp = max_amp.max(l.max(r));
        }
        peaks.push(max_amp.clamp(0.0, 1.0));
    }

    // Normalize relative to clip max so quiet clips still show a readable waveform.
    let global_max = peaks.iter().copied().fold(0.0f32, f32::max);
    if global_max > 0.001 {
        for p in &mut peaks {
            *p = (*p / global_max).clamp(0.05, 1.0);
        }
    }
    peaks
}

/// Build `ClipMetadata` for a newly exported clip.
pub fn build_clip_metadata(
    id: String,
    name: String,
    relative_path: String,
    color_index: usize,
    duration_secs: f32,
    sliced_samples: &[f32],
) -> ClipMetadata {
    ClipMetadata {
        id,
        name,
        relative_path,
        color_index,
        duration_secs,
        waveform_peaks: compute_waveform_peaks(sliced_samples, 48),
        tags: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_replaces_invalid_windows_chars() {
        assert_eq!(sanitize_clip_filename("Air:horn/1*"), "Air_horn_1_");
        assert_eq!(sanitize_clip_filename("   ...   "), "clip");
        assert_eq!(sanitize_clip_filename("Victory!"), "Victory!");
    }

    #[test]
    fn export_and_redecode_trimmed_wav() {
        let temp_dir = std::env::temp_dir().join(format!("soundboard_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();

        // Generate 2 seconds of 440Hz stereo sine wave at 48kHz
        let total_frames = ENGINE_SAMPLE_RATE as usize * 2;
        let mut samples = Vec::with_capacity(total_frames * 2);
        for i in 0..total_frames {
            let t = i as f32 / ENGINE_SAMPLE_RATE as f32;
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5;
            samples.push(s);
            samples.push(s);
        }

        let (abs_path, rel_path) = unique_clip_path(&temp_dir, "Test Tone");
        assert_eq!(rel_path, "clips/Test Tone.wav");

        let dur = export_trimmed_wav(&samples, ENGINE_SAMPLE_RATE, 0.5, 1.5, &abs_path).unwrap();
        assert!((dur - 1.0).abs() < 0.02);
        assert!(abs_path.exists());

        let decoded = decode_audio_file(&abs_path, ENGINE_SAMPLE_RATE).unwrap();
        assert!((decoded.duration_secs() - 1.0).abs() < 0.02);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
