export type ThemeOption =
  | "BroadcastMidnight"
  | "TactileSynth"
  | "NeonCyber"
  | "StudioDark";

export type BufferSizeOption =
  | "Default"
  | "Samples256"
  | "Samples512"
  | "Samples1024"
  | "Samples2048";

export type WheelHotkeyOption =
  | "CtrlShiftS"
  | "CtrlShiftSpace"
  | "AltSpace"
  | "F9"
  | "F10";

export interface ClipMetadata {
  id: string;
  name: string;
  relative_path: string;
  color_index: number;
  duration_secs: number;
  waveform_peaks: number[];
  tags: string[];
}

export interface IoSettings {
  input_device: string | null;
  output_device: string | null;
  monitor_device: string | null;
  input_level: number;
  output_mic_level: number;
  output_clips_level: number;
  monitor_mic_level: number;
  monitor_clips_level: number;
  overlap_mode: boolean;
  buffer_size: BufferSizeOption;
  wheel_hotkey: WheelHotkeyOption;
  theme: ThemeOption;
  start_with_windows: boolean;
  close_to_tray: boolean;
}

export interface FullStateDto {
  clips: ClipMetadata[];
  categories: string[];
  io: IoSettings;
  input_devices: string[];
  output_devices: string[];
  audio_error: string | null;
  hotkey_error: string | null;
}

export interface MeterSnapshot {
  input_db: number;
  output_total_db: number;
  output_clips_db: number;
  output_mic_db: number;
  monitor_total_db: number;
  monitor_clips_db: number;
  monitor_mic_db: number;
}

export interface ClipPlaybackProgress {
  id: string;
  elapsed_secs: number;
  total_secs: number;
}

export interface TelemetryDto {
  meters: MeterSnapshot;
  active: ClipPlaybackProgress[];
}

export interface ImportPreviewDto {
  import_id: string;
  default_name: string;
  duration_secs: number;
  waveform_peaks: number[];
  color_index: number;
  tags: string[];
}

export const THEME_OPTIONS: { value: ThemeOption; label: string }[] = [
  { value: "BroadcastMidnight", label: "Broadcast Midnight" },
  { value: "TactileSynth", label: "Tactile Synth" },
  { value: "NeonCyber", label: "Neon Cyber FM" },
  { value: "StudioDark", label: "Studio Dark" },
];

export const BUFFER_OPTIONS: { value: BufferSizeOption; label: string }[] = [
  { value: "Default", label: "Auto (Driver)" },
  { value: "Samples256", label: "256 (~5 ms)" },
  { value: "Samples512", label: "512 (~11 ms)" },
  { value: "Samples1024", label: "1024 (~21 ms)" },
  { value: "Samples2048", label: "2048 (~43 ms)" },
];

export const HOTKEY_OPTIONS: { value: WheelHotkeyOption; label: string }[] = [
  { value: "CtrlShiftS", label: "Ctrl + Shift + S" },
  { value: "CtrlShiftSpace", label: "Ctrl + Shift + Space" },
  { value: "AltSpace", label: "Alt + Space" },
  { value: "F9", label: "F9" },
  { value: "F10", label: "F10" },
];

export function formatDuration(secs: number, withTenths = false): string {
  const clamped = Math.max(0, secs);
  const mins = Math.floor(clamped / 60);
  const rem = clamped - mins * 60;
  if (withTenths) {
    return `${mins}:${rem.toFixed(1).padStart(4, "0")}`;
  }
  return `${mins}:${Math.floor(rem).toString().padStart(2, "0")}`;
}

export function themeAccents(theme: ThemeOption): [string, string, string] {
  switch (theme) {
    case "BroadcastMidnight":
      return ["#F59E0B", "#10B981", "#EF4444"];
    case "TactileSynth":
      return ["#FF5500", "#14B8A6", "#D4D4D8"];
    case "NeonCyber":
      return ["#22D3EE", "#EC4899", "#8B5CF6"];
    case "StudioDark":
      return ["#4F46E5", "#38BDF8", "#10B981"];
  }
}
