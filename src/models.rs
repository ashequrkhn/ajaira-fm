use serde::{Deserialize, Serialize};

/// Studio accent color palette for sound pads.
pub const ACCENT_PALETTE: &[(&str, [u8; 3])] = &[
    ("Coral", [248, 113, 113]),   // #F87171
    ("Amber", [245, 158, 11]),    // #F59E0B
    ("Emerald", [16, 185, 129]),  // #10B981
    ("Sky", [56, 189, 248]),      // #38BDF8
    ("Violet", [168, 85, 247]),   // #A855F7
    ("Blue", [59, 130, 246]),     // #3B82F6
];

/// Persistent metadata for a single saved sound clip.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipMetadata {
    pub id: String,
    pub name: String,
    /// Relative path from app root, e.g. `clips/Airhorn.wav`.
    pub relative_path: String,
    pub color_index: usize,
    pub duration_secs: f32,
    /// Normalized peak amplitudes (0.0..=1.0) for pad waveform rendering.
    pub waveform_peaks: Vec<f32>,
    /// User-assigned tags; categories are dynamically derived from all active tags.
    #[serde(default)]
    pub tags: Vec<String>,
}

pub const UNCATEGORIZED_CATEGORY: &str = "Uncategorized";

/// Returns true if a clip has no non-empty tags attached.
pub fn is_uncategorized(clip: &ClipMetadata) -> bool {
    clip.tags.iter().all(|t| t.trim().is_empty())
}

/// Derive sorted unique categories dynamically from all clip tags.
/// Includes `Uncategorized` whenever at least one clip has no tags.
pub fn derive_categories(clips: &[ClipMetadata]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut cats = Vec::new();
    let mut has_uncategorized = false;

    for clip in clips {
        if is_uncategorized(clip) {
            has_uncategorized = true;
            continue;
        }
        for tag in &clip.tags {
            let trimmed = tag.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if seen.insert(key) {
                cats.push(trimmed.to_string());
            }
        }
    }
    cats.sort_by_key(|a| a.to_lowercase());
    if has_uncategorized && !seen.contains(&UNCATEGORIZED_CATEGORY.to_lowercase()) {
        cats.push(UNCATEGORIZED_CATEGORY.to_string());
    }
    cats
}

/// Selectable WASAPI audio buffer size (samples per callback).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BufferSizeOption {
    #[default]
    Default,
    Samples256,
    Samples512,
    Samples1024,
    Samples2048,
}

impl BufferSizeOption {
    pub const ALL: &'static [BufferSizeOption] = &[
        BufferSizeOption::Default,
        BufferSizeOption::Samples256,
        BufferSizeOption::Samples512,
        BufferSizeOption::Samples1024,
        BufferSizeOption::Samples2048,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BufferSizeOption::Default => "Auto (Driver)",
            BufferSizeOption::Samples256 => "256 (~5 ms)",
            BufferSizeOption::Samples512 => "512 (~11 ms)",
            BufferSizeOption::Samples1024 => "1024 (~21 ms)",
            BufferSizeOption::Samples2048 => "2048 (~43 ms)",
        }
    }

    pub fn fixed_frames(self) -> Option<u32> {
        match self {
            BufferSizeOption::Default => None,
            BufferSizeOption::Samples256 => Some(256),
            BufferSizeOption::Samples512 => Some(512),
            BufferSizeOption::Samples1024 => Some(1024),
            BufferSizeOption::Samples2048 => Some(2048),
        }
    }

    pub fn jitter_frames(self) -> usize {
        match self {
            BufferSizeOption::Default => 960,
            BufferSizeOption::Samples256 => 256,
            BufferSizeOption::Samples512 => 512,
            BufferSizeOption::Samples1024 => 1024,
            BufferSizeOption::Samples2048 => 2048,
        }
    }
}

/// Global shortcut key to toggle the radial sound wheel overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WheelHotkeyOption {
    #[default]
    CtrlShiftS,
    CtrlShiftSpace,
    AltSpace,
    F9,
    F10,
}

impl WheelHotkeyOption {
    pub const ALL: &'static [WheelHotkeyOption] = &[
        WheelHotkeyOption::CtrlShiftS,
        WheelHotkeyOption::CtrlShiftSpace,
        WheelHotkeyOption::AltSpace,
        WheelHotkeyOption::F9,
        WheelHotkeyOption::F10,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WheelHotkeyOption::CtrlShiftS => "Ctrl + Shift + S",
            WheelHotkeyOption::CtrlShiftSpace => "Ctrl + Shift + Space",
            WheelHotkeyOption::AltSpace => "Alt + Space",
            WheelHotkeyOption::F9 => "F9",
            WheelHotkeyOption::F10 => "F10",
        }
    }
}

/// Selectable visual theme for Ajaira FM and its hotkey wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeOption {
    #[default]
    BroadcastMidnight,
    TactileSynth,
    NeonCyber,
    StudioDark,
}

impl ThemeOption {
    pub const ALL: &'static [ThemeOption] = &[
        ThemeOption::BroadcastMidnight,
        ThemeOption::TactileSynth,
        ThemeOption::NeonCyber,
        ThemeOption::StudioDark,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeOption::BroadcastMidnight => "Broadcast Midnight",
            ThemeOption::TactileSynth => "Tactile Synth",
            ThemeOption::NeonCyber => "Neon Cyber FM",
            ThemeOption::StudioDark => "Studio Dark",
        }
    }
}

/// Persistent I/O device and gain settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoSettings {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub monitor_device: Option<String>,
    /// Input microphone gain multiplier (0.0..=1.5).
    pub input_level: f32,
    /// Monitor mix: microphone gain multiplier (0.0..=1.5).
    pub monitor_mic_level: f32,
    /// Monitor mix: soundboard clips gain multiplier (0.0..=1.5).
    pub monitor_clips_level: f32,
    /// Allow multiple clips to play simultaneously.
    pub overlap_mode: bool,
    /// Selectable WASAPI audio buffer size.
    #[serde(default)]
    pub buffer_size: BufferSizeOption,
    /// Global shortcut key to open/close the radial wheel overlay.
    #[serde(default)]
    pub wheel_hotkey: WheelHotkeyOption,
    /// Visual theme for the app and radial wheel.
    #[serde(default)]
    pub theme: ThemeOption,
}

impl Default for IoSettings {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            monitor_device: None,
            input_level: 1.0,
            monitor_mic_level: 0.0,
            monitor_clips_level: 1.0,
            overlap_mode: true,
            buffer_size: BufferSizeOption::Default,
            wheel_hotkey: WheelHotkeyOption::CtrlShiftS,
            theme: ThemeOption::BroadcastMidnight,
        }
    }
}

/// Root configuration stored in `soundboard.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SoundboardConfig {
    pub clips: Vec<ClipMetadata>,
    pub io: IoSettings,
}

/// Real-time dBFS meter readings (0.0 dB down to -100.0 dB).
#[derive(Debug, Clone, Copy)]
pub struct MeterSnapshot {
    pub input_db: f32,
    pub output_total_db: f32,
    pub output_clips_db: f32,
    pub output_mic_db: f32,
    pub monitor_total_db: f32,
    pub monitor_clips_db: f32,
    pub monitor_mic_db: f32,
}

impl Default for MeterSnapshot {
    fn default() -> Self {
        Self {
            input_db: -100.0,
            output_total_db: -100.0,
            output_clips_db: -100.0,
            output_mic_db: -100.0,
            monitor_total_db: -100.0,
            monitor_clips_db: -100.0,
            monitor_mic_db: -100.0,
        }
    }
}

/// Format seconds as `M:SS` or `M:SS.d` when `with_tenths` is true.
pub fn format_duration(secs: f32, with_tenths: bool) -> String {
    let clamped = secs.max(0.0);
    let mins = (clamped / 60.0).floor() as u32;
    let rem = clamped - (mins as f32 * 60.0);
    if with_tenths {
        format!("{}:{:04.1}", mins, rem)
    } else {
        format!("{}:{:02}", mins, rem.floor() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_clip(name: &str, tags: &[&str]) -> ClipMetadata {
        ClipMetadata {
            id: name.to_string(),
            name: name.to_string(),
            relative_path: format!("clips/{}.wav", name),
            color_index: 0,
            duration_secs: 1.0,
            waveform_peaks: vec![],
            tags: tags.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn derive_categories_dynamic_add_and_remove() {
        let mut clips = vec![
            dummy_clip("A", &["Meme", "Bangla"]),
            dummy_clip("B", &["bangla", "SFX"]),
            dummy_clip("C", &[]),
        ];
        assert_eq!(
            derive_categories(&clips),
            vec!["Bangla", "Meme", "SFX", "Uncategorized"]
        );

        // Removing "SFX" from the only clip that has it deletes the "SFX" category
        clips[1].tags.retain(|t| t != "SFX");
        // Tagging the untagged clip removes "Uncategorized"
        clips[2].tags.push("Meme".to_string());
        assert_eq!(derive_categories(&clips), vec!["Bangla", "Meme"]);
    }
}
