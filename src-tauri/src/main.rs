#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod hotkey;
mod models;
mod store;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};

use audio::{AudioEngine, ClipPlaybackProgress};
use hotkey::{toggle_wheel_window, GlobalHotkeyListener};
use models::{
    derive_categories, BufferSizeOption, ClipMetadata, IoSettings, MeterSnapshot,
    SoundboardConfig, ThemeOption, WheelHotkeyOption,
};
use store::{
    build_clip_metadata, compute_waveform_peaks, decode_audio_file, delete_clip_file,
    export_trimmed_wav, load_config, rename_clip_file, save_config, slice_stereo_range,
    unique_clip_path, DecodedAudio, ENGINE_SAMPLE_RATE,
};

struct PendingImport {
    decoded: DecodedAudio,
}

struct AppState {
    root_dir: PathBuf,
    config: Mutex<SoundboardConfig>,
    audio: Mutex<AudioEngine>,
    clip_cache: Mutex<HashMap<String, Arc<Vec<f32>>>>,
    pending_imports: Mutex<HashMap<String, PendingImport>>,
    hotkey: Mutex<Option<GlobalHotkeyListener>>,
}

#[derive(Serialize, Clone)]
struct FullStateDto {
    clips: Vec<ClipMetadata>,
    categories: Vec<String>,
    io: IoSettings,
    input_devices: Vec<String>,
    output_devices: Vec<String>,
    audio_error: Option<String>,
    hotkey_error: Option<String>,
}

#[derive(Serialize)]
struct TelemetryDto {
    meters: MeterSnapshot,
    active: Vec<ClipPlaybackProgress>,
}

#[derive(Serialize)]
struct ImportPreviewDto {
    import_id: String,
    default_name: String,
    duration_secs: f32,
    waveform_peaks: Vec<f32>,
    color_index: usize,
    tags: Vec<String>,
}

fn build_state_dto(state: &AppState) -> FullStateDto {
    let config = state.config.lock().unwrap().clone();
    let categories = derive_categories(&config.clips);
    let audio_error = state.audio.lock().unwrap().last_error();
    let hotkey_error = state
        .hotkey
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|h| h.registration_error.clone());
    FullStateDto {
        clips: config.clips,
        categories,
        io: config.io,
        input_devices: AudioEngine::list_input_devices(),
        output_devices: AudioEngine::list_output_devices(),
        audio_error,
        hotkey_error,
    }
}

fn emit_state_changed(app: &AppHandle, state: &AppState) {
    let dto = build_state_dto(state);
    let _ = app.emit("state-updated", dto);
}

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> FullStateDto {
    build_state_dto(&state)
}

#[tauri::command]
fn get_telemetry(state: State<'_, AppState>) -> TelemetryDto {
    let audio = state.audio.lock().unwrap();
    TelemetryDto {
        meters: audio.meters(),
        active: audio.active_progress(),
    }
}

#[tauri::command]
fn play_clip(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let overlap = state.config.lock().unwrap().io.overlap_mode;
    let cached = state.clip_cache.lock().unwrap().get(&id).cloned();
    if let Some(samples) = cached {
        state.audio.lock().unwrap().play_clip(id, samples, overlap);
        return Ok(());
    }
    let meta = state
        .config
        .lock()
        .unwrap()
        .clips
        .iter()
        .find(|c| c.id == id)
        .cloned()
        .ok_or_else(|| "Clip not found".to_string())?;
    let path = state.root_dir.join(&meta.relative_path);
    let decoded = decode_audio_file(&path, ENGINE_SAMPLE_RATE)?;
    let arc = Arc::new(decoded.samples_stereo);
    state
        .clip_cache
        .lock()
        .unwrap()
        .insert(id.clone(), Arc::clone(&arc));
    state.audio.lock().unwrap().play_clip(id, arc, overlap);
    Ok(())
}

#[tauri::command]
fn stop_clip(state: State<'_, AppState>, id: String) {
    state.audio.lock().unwrap().stop_clip(&id);
}

#[tauri::command]
fn stop_all(state: State<'_, AppState>) {
    state.audio.lock().unwrap().stop_all();
}

#[tauri::command]
fn set_live_gains(
    state: State<'_, AppState>,
    input_level: f32,
    output_mic_level: f32,
    output_clips_level: f32,
    monitor_mic_level: f32,
    monitor_clips_level: f32,
) {
    let mut cfg = state.config.lock().unwrap();
    cfg.io.input_level = input_level;
    cfg.io.output_mic_level = output_mic_level;
    cfg.io.output_clips_level = output_clips_level;
    cfg.io.monitor_mic_level = monitor_mic_level;
    cfg.io.monitor_clips_level = monitor_clips_level;
    state.audio.lock().unwrap().update_gains(&cfg.io);
}

#[tauri::command]
fn save_io_gains(state: State<'_, AppState>) -> Result<(), String> {
    let cfg = state.config.lock().unwrap();
    save_config(&state.root_dir, &cfg)
}

#[tauri::command]
fn set_io_devices(
    app: AppHandle,
    state: State<'_, AppState>,
    input_device: Option<String>,
    output_device: Option<String>,
    monitor_device: Option<String>,
    buffer_size: BufferSizeOption,
) -> Result<FullStateDto, String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.io.input_device = input_device;
        cfg.io.output_device = output_device;
        cfg.io.monitor_device = monitor_device;
        cfg.io.buffer_size = buffer_size;
        state.audio.lock().unwrap().rebuild_streams(&cfg.io);
        save_config(&state.root_dir, &cfg)?;
    }
    let dto = build_state_dto(&state);
    let _ = app.emit("state-updated", dto.clone());
    Ok(dto)
}

#[tauri::command]
fn set_overlap(app: AppHandle, state: State<'_, AppState>, overlap: bool) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.io.overlap_mode = overlap;
        save_config(&state.root_dir, &cfg)?;
    }
    emit_state_changed(&app, &state);
    Ok(())
}

#[tauri::command]
fn set_theme(app: AppHandle, state: State<'_, AppState>, theme: ThemeOption) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.io.theme = theme;
        save_config(&state.root_dir, &cfg)?;
    }
    emit_state_changed(&app, &state);
    Ok(())
}

#[tauri::command]
fn set_wheel_hotkey(
    app: AppHandle,
    state: State<'_, AppState>,
    hotkey: WheelHotkeyOption,
) -> Result<FullStateDto, String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.io.wheel_hotkey = hotkey;
        if let Some(ref mut h) = *state.hotkey.lock().unwrap() {
            h.restart(app.clone(), hotkey);
        }
        save_config(&state.root_dir, &cfg)?;
    }
    let dto = build_state_dto(&state);
    let _ = app.emit("state-updated", dto.clone());
    Ok(dto)
}

#[tauri::command]
fn prepare_import_audio(
    state: State<'_, AppState>,
    path: String,
    replacing_clip_id: Option<String>,
) -> Result<ImportPreviewDto, String> {
    let pb = PathBuf::from(&path);
    let decoded = decode_audio_file(&pb, ENGINE_SAMPLE_RATE)?;
    let duration_secs = decoded.duration_secs().max(0.05);
    let waveform_peaks = compute_waveform_peaks(&decoded.samples_stereo, 120);

    let cfg = state.config.lock().unwrap();
    let existing = replacing_clip_id
        .as_ref()
        .and_then(|id| cfg.clips.iter().find(|c| &c.id == id));

    let (default_name, color_index, tags) = if let Some(c) = existing {
        (c.name.clone(), c.color_index, c.tags.clone())
    } else {
        let stem = pb
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("New Clip")
            .to_string();
        (stem, cfg.clips.len() % 6, Vec::new())
    };
    drop(cfg);

    let import_id = uuid::Uuid::new_v4().to_string();
    state
        .pending_imports
        .lock()
        .unwrap()
        .insert(import_id.clone(), PendingImport { decoded });

    Ok(ImportPreviewDto {
        import_id,
        default_name,
        duration_secs,
        waveform_peaks,
        color_index,
        tags,
    })
}

#[tauri::command]
fn preview_trim_range(
    state: State<'_, AppState>,
    import_id: String,
    start_secs: f32,
    end_secs: f32,
) -> Result<(), String> {
    let imports = state.pending_imports.lock().unwrap();
    let pending = imports
        .get(&import_id)
        .ok_or_else(|| "Import session expired".to_string())?;
    let sliced = slice_stereo_range(
        &pending.decoded.samples_stereo,
        pending.decoded.sample_rate,
        start_secs,
        end_secs,
    )
    .to_vec();
    state.audio.lock().unwrap().play_preview(Arc::new(sliced));
    Ok(())
}

#[tauri::command]
fn stop_preview(state: State<'_, AppState>) {
    state.audio.lock().unwrap().stop_preview();
}

#[tauri::command]
fn discard_import(state: State<'_, AppState>, import_id: String) {
    state.audio.lock().unwrap().stop_preview();
    state.pending_imports.lock().unwrap().remove(&import_id);
}

#[tauri::command]
fn save_imported_clip(
    app: AppHandle,
    state: State<'_, AppState>,
    import_id: String,
    name: String,
    color_index: usize,
    tags: Vec<String>,
    start_secs: f32,
    end_secs: f32,
    replacing_clip_id: Option<String>,
) -> Result<FullStateDto, String> {
    let pending = state
        .pending_imports
        .lock()
        .unwrap()
        .remove(&import_id)
        .ok_or_else(|| "Import session expired".to_string())?;
    state.audio.lock().unwrap().stop_preview();

    let clean_name = if name.trim().is_empty() {
        "Clip".to_string()
    } else {
        name.trim().to_string()
    };
    let cleaned_tags = clean_tags(&tags);
    let (abs_path, rel_path) = unique_clip_path(&state.root_dir, &clean_name);

    let duration_secs = export_trimmed_wav(
        &pending.decoded.samples_stereo,
        pending.decoded.sample_rate,
        start_secs,
        end_secs,
        &abs_path,
    )?;

    let sliced = slice_stereo_range(
        &pending.decoded.samples_stereo,
        pending.decoded.sample_rate,
        start_secs,
        end_secs,
    )
    .to_vec();
    let peaks = compute_waveform_peaks(&sliced, 48);

    {
        let mut cfg = state.config.lock().unwrap();
        if let Some(ref rep_id) = replacing_clip_id {
            state.audio.lock().unwrap().stop_clip(rep_id);
            let old_rel = cfg
                .clips
                .iter()
                .find(|c| &c.id == rep_id)
                .map(|c| c.relative_path.clone());
            if let Some(old) = old_rel {
                if old != rel_path {
                    delete_clip_file(&state.root_dir, &old);
                }
            }
            state
                .clip_cache
                .lock()
                .unwrap()
                .insert(rep_id.clone(), Arc::new(sliced));
            if let Some(clip) = cfg.clips.iter_mut().find(|c| &c.id == rep_id) {
                clip.name = clean_name;
                clip.relative_path = rel_path;
                clip.color_index = color_index;
                clip.duration_secs = duration_secs;
                clip.waveform_peaks = peaks;
                clip.tags = cleaned_tags;
            }
        } else {
            let id = uuid::Uuid::new_v4().to_string();
            let mut meta = build_clip_metadata(
                id.clone(),
                clean_name,
                rel_path,
                color_index,
                duration_secs,
                &sliced,
            );
            meta.tags = cleaned_tags;
            state.clip_cache.lock().unwrap().insert(id, Arc::new(sliced));
            cfg.clips.push(meta);
        }
        save_config(&state.root_dir, &cfg)?;
    }

    let dto = build_state_dto(&state);
    let _ = app.emit("state-updated", dto.clone());
    Ok(dto)
}

#[tauri::command]
fn update_clip_inspect(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    color_index: usize,
    tags: Vec<String>,
) -> Result<FullStateDto, String> {
    let clean_name = if name.trim().is_empty() {
        "Clip".to_string()
    } else {
        name.trim().to_string()
    };
    let cleaned_tags = clean_tags(&tags);
    {
        let mut cfg = state.config.lock().unwrap();
        if let Some(clip) = cfg.clips.iter_mut().find(|c| c.id == id) {
            let new_rel = rename_clip_file(&state.root_dir, &clip.relative_path, &clean_name)?;
            clip.relative_path = new_rel;
            clip.name = clean_name;
            clip.color_index = color_index;
            clip.tags = cleaned_tags;
        }
        save_config(&state.root_dir, &cfg)?;
    }
    let dto = build_state_dto(&state);
    let _ = app.emit("state-updated", dto.clone());
    Ok(dto)
}

#[tauri::command]
fn delete_clip(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<FullStateDto, String> {
    state.audio.lock().unwrap().stop_clip(&id);
    {
        let mut cfg = state.config.lock().unwrap();
        if let Some(pos) = cfg.clips.iter().position(|c| c.id == id) {
            let removed = cfg.clips.remove(pos);
            delete_clip_file(&state.root_dir, &removed.relative_path);
            state.clip_cache.lock().unwrap().remove(&id);
        }
        save_config(&state.root_dir, &cfg)?;
    }
    let dto = build_state_dto(&state);
    let _ = app.emit("state-updated", dto.clone());
    Ok(dto)
}

#[tauri::command]
fn hide_wheel(app: AppHandle) {
    if let Some(wheel) = app.get_webview_window("wheel") {
        let _ = wheel.hide();
    }
}

#[tauri::command]
fn toggle_wheel(app: AppHandle) {
    toggle_wheel_window(&app);
}

#[tauri::command]
fn show_main_window(app: AppHandle) {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
}

fn apply_windows_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        const VALUE_NAME: &str = "Ajaira FM";

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to locate executable: {}", e))?;
            let cmd_val = format!("\"{}\" --minimized", exe.display());
            let status = std::process::Command::new("reg")
                .args(["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &cmd_val, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("Failed to update startup registry: {}", e))?;
            if !status.success() {
                return Err("Windows registry returned an error enabling startup.".to_string());
            }
        } else {
            let exists = std::process::Command::new("reg")
                .args(["query", RUN_KEY, "/v", VALUE_NAME])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("Failed to query startup registry: {}", e))?
                .success();
            if exists {
                let status = std::process::Command::new("reg")
                    .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
                    .map_err(|e| format!("Failed to remove startup registry entry: {}", e))?;
                if !status.success() {
                    return Err("Windows registry returned an error disabling startup.".to_string());
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = enabled;
    Ok(())
}

#[tauri::command]
fn set_app_behavior(
    app: AppHandle,
    state: State<AppState>,
    start_with_windows: bool,
    close_to_tray: bool,
) -> Result<FullStateDto, String> {
    apply_windows_autostart(start_with_windows)?;
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.io.start_with_windows = start_with_windows;
        cfg.io.close_to_tray = close_to_tray;
        save_config(&state.root_dir, &cfg)?;
    }
    let dto = build_state_dto(&state);
    let _ = app.emit("state-updated", dto.clone());
    Ok(dto)
}

fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for t in tags {
        let trimmed = t.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn copy_dir_if_missing(src: &PathBuf, dst: &PathBuf) {
    let Ok(entries) = std::fs::read_dir(src) else {
        return;
    };
    let _ = std::fs::create_dir_all(dst);
    for entry in entries.flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_if_missing(&path, &target);
        } else if !target.exists() {
            let _ = std::fs::copy(&path, &target);
        }
    }
}

fn resolve_root_dir() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("soundboard.json").exists() || cwd.join("clips").is_dir() {
        return cwd;
    }

    let data_dir = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(|base| PathBuf::from(base).join("Ajaira FM"))
        .unwrap_or(cwd);

    let _ = std::fs::create_dir_all(&data_dir);

    if !data_dir.join("soundboard.json").exists() {
        if let Some(exe_dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        {
            let candidates = [
                exe_dir.clone(),
                exe_dir.join("_up_"),
                exe_dir.join("resources"),
            ];
            for res_dir in &candidates {
                let res_clips = res_dir.join("clips");
                if res_clips.is_dir() {
                    copy_dir_if_missing(&res_clips, &data_dir.join("clips"));
                }
                if res_dir.join("soundboard.json").exists() {
                    let mut cfg = load_config(res_dir);
                    cfg.io.input_device = None;
                    cfg.io.output_device = None;
                    cfg.io.monitor_device = None;
                    let _ = save_config(&data_dir, &cfg);
                    break;
                }
            }
        }
    }

    data_dir
}

fn main() {
    let root_dir = resolve_root_dir();
    let mut config = load_config(&root_dir);

    if config.io.input_device.is_none() {
        config.io.input_device = AudioEngine::default_input_device_name();
    }
    if config.io.output_device.is_none() {
        config.io.output_device = AudioEngine::default_output_device_name();
    }
    if config.io.monitor_device.is_none() {
        config.io.monitor_device = AudioEngine::default_output_device_name();
    }

    let audio = AudioEngine::new(&config.io);
    let mut clip_cache = HashMap::new();
    for clip in &config.clips {
        let full_path = root_dir.join(&clip.relative_path);
        if full_path.exists() {
            if let Ok(decoded) = decode_audio_file(&full_path, ENGINE_SAMPLE_RATE) {
                clip_cache.insert(clip.id.clone(), Arc::new(decoded.samples_stereo));
            }
        }
    }

    let initial_hotkey = config.io.wheel_hotkey;

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            root_dir,
            config: Mutex::new(config),
            audio: Mutex::new(audio),
            clip_cache: Mutex::new(clip_cache),
            pending_imports: Mutex::new(HashMap::new()),
            hotkey: Mutex::new(None),
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let close_to_tray = window
                        .app_handle()
                        .state::<AppState>()
                        .config
                        .lock()
                        .map(|c| c.io.close_to_tray)
                        .unwrap_or(false);
                    if close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            } else if window.label() == "wheel" {
                if let tauri::WindowEvent::Focused(false) = event {
                    let _ = window.hide();
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let listener = GlobalHotkeyListener::new(handle, initial_hotkey);
            *app.state::<AppState>().hotkey.lock().unwrap() = Some(listener);

            let menu = MenuBuilder::new(app)
                .text("show", "Show Ajaira FM")
                .text("wheel", "Toggle Hotkey Wheel")
                .separator()
                .text("quit", "Quit Ajaira FM")
                .build()?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Ajaira FM")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app.clone()),
                    "wheel" => toggle_wheel_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle().clone());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            if std::env::args().any(|arg| arg == "--minimized") {
                if let Some(splash) = app.get_webview_window("splash") {
                    let _ = splash.close();
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_telemetry,
            play_clip,
            stop_clip,
            stop_all,
            set_live_gains,
            save_io_gains,
            set_io_devices,
            set_overlap,
            set_theme,
            set_wheel_hotkey,
            prepare_import_audio,
            preview_trim_range,
            stop_preview,
            discard_import,
            save_imported_clip,
            update_clip_inspect,
            delete_clip,
            hide_wheel,
            toggle_wheel,
            show_main_window,
            set_app_behavior,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Ajaira FM");
}
