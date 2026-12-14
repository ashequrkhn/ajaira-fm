use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};
use egui_phosphor::regular as icons;

use crate::audio::AudioEngine;
use crate::hotkey::{cursor_pos_logical, style_overlay_window, GlobalHotkeyListener};
use crate::models::{
    derive_categories, format_duration, is_uncategorized, SoundboardConfig, ThemeOption,
    WheelHotkeyOption, ACCENT_PALETTE, UNCATEGORIZED_CATEGORY,
};
use crate::store::{
    build_clip_metadata, compute_waveform_peaks, decode_audio_file, delete_clip_file,
    export_trimmed_wav, load_config, rename_clip_file, save_config, slice_stereo_range,
    unique_clip_path, DecodedAudio, ENGINE_SAMPLE_RATE,
};
use crate::ui::{
    accent_color, apply_studio_theme, draw_pad_card, draw_vertical_db_meters, setup_fonts,
    theme_palette, PadAction, BG_SURFACE, BORDER_IDLE, COLOR_DANGER, COLOR_PRIMARY, TEXT_MUTED,
    TEXT_PRIMARY,
};
use crate::wheel::{
    draw_radial_wheel, draw_wheel_quick_search, WheelAction, SLICES_PER_PAGE, WHEEL_SIZE,
};

struct ImportClipModal {
    clip_name: String,
    color_index: usize,
    decoded: DecodedAudio,
    waveform_peaks: Vec<f32>,
    start_secs: f32,
    end_secs: f32,
    total_secs: f32,
    dragging_handle: Option<TrimHandle>,
    tags: Vec<String>,
    new_tag_input: String,
    replacing_clip_id: Option<String>,
    error: Option<String>,
}

struct InspectClipModal {
    clip_id: String,
    name: String,
    color_index: usize,
    tags: Vec<String>,
    new_tag_input: String,
    error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrimHandle {
    Start,
    End,
}

pub struct SoundboardApp {
    root_dir: PathBuf,
    config: SoundboardConfig,
    audio: AudioEngine,
    clip_cache: HashMap<String, Arc<Vec<f32>>>,
    search_query: String,
    search_popup_open: bool,
    search_bar_rect: Option<Rect>,
    selected_category: Option<String>,
    category_filter_search: String,
    show_io_panel: bool,
    input_devices: Vec<String>,
    output_devices: Vec<String>,
    import_modal: Option<ImportClipModal>,
    inspect_modal: Option<InspectClipModal>,
    hotkey_listener: GlobalHotkeyListener,
    wheel_open: bool,
    wheel_pos: Pos2,
    wheel_page: usize,
    wheel_category: Option<String>,
    wheel_hovered_idx: Option<usize>,
    wheel_search_mode: bool,
    wheel_search_query: String,
    wheel_search_selected: usize,
    wheel_search_focus: bool,
    status_message: Option<String>,
}

impl SoundboardApp {
    pub fn new(cc: &eframe::CreationContext<'_>, root_dir: PathBuf) -> Self {
        setup_fonts(&cc.egui_ctx);
        let mut config = load_config(&root_dir);
        apply_studio_theme(&cc.egui_ctx, config.io.theme);
        let input_devices = AudioEngine::list_input_devices();
        let output_devices = AudioEngine::list_output_devices();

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

        let hotkey_listener =
            GlobalHotkeyListener::new(cc.egui_ctx.clone(), config.io.wheel_hotkey);
        let initial_status = hotkey_listener.registration_error.clone();

        Self {
            root_dir,
            config,
            audio,
            clip_cache,
            search_query: String::new(),
            search_popup_open: false,
            search_bar_rect: None,
            selected_category: None,
            category_filter_search: String::new(),
            show_io_panel: true,
            input_devices,
            output_devices,
            import_modal: None,
            inspect_modal: None,
            hotkey_listener,
            wheel_open: false,
            wheel_pos: Pos2::new(200.0, 200.0),
            wheel_page: 0,
            wheel_category: None,
            wheel_hovered_idx: None,
            wheel_search_mode: false,
            wheel_search_query: String::new(),
            wheel_search_selected: 0,
            wheel_search_focus: false,
            status_message: initial_status,
        }
    }

    fn save_current_config(&mut self) {
        if let Err(e) = save_config(&self.root_dir, &self.config) {
            self.status_message = Some(e);
        }
    }

    fn refresh_devices(&mut self) {
        self.input_devices = AudioEngine::list_input_devices();
        self.output_devices = AudioEngine::list_output_devices();
    }

    /// Ensure `selected_category` still exists; if its last tag was removed/renamed, reset to All Clips.
    fn sync_selected_category(&mut self) {
        if let Some(ref sel) = self.selected_category {
            let cats = derive_categories(&self.config.clips);
            if !cats.iter().any(|c| c.eq_ignore_ascii_case(sel)) {
                self.selected_category = None;
            }
        }
    }

    fn open_import_modal_from_path(&mut self, path: &Path, replacing_clip_id: Option<String>) {
        match decode_audio_file(path, ENGINE_SAMPLE_RATE) {
            Ok(decoded) => {
                let total_secs = decoded.duration_secs().max(0.05);
                let existing = replacing_clip_id
                    .as_ref()
                    .and_then(|id| self.config.clips.iter().find(|c| &c.id == id));

                let (clip_name, color_index, tags) = if let Some(c) = existing {
                    (c.name.clone(), c.color_index, c.tags.clone())
                } else {
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("New Clip")
                        .to_string();
                    (
                        stem,
                        self.config.clips.len() % ACCENT_PALETTE.len(),
                        Vec::new(),
                    )
                };

                let waveform_peaks = compute_waveform_peaks(&decoded.samples_stereo, 120);
                self.import_modal = Some(ImportClipModal {
                    clip_name,
                    color_index,
                    decoded,
                    waveform_peaks,
                    start_secs: 0.0,
                    end_secs: total_secs,
                    total_secs,
                    dragging_handle: None,
                    tags,
                    new_tag_input: String::new(),
                    replacing_clip_id,
                    error: None,
                });
                self.status_message = None;
            }
            Err(e) => {
                self.status_message = Some(format!("Failed to load audio: {}", e));
            }
        }
    }

    fn trigger_file_picker(&mut self, replacing_clip_id: Option<String>) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Audio Files",
                &["mp3", "wav", "ogg", "flac", "m4a", "aac"],
            )
            .pick_file()
        {
            self.open_import_modal_from_path(&path, replacing_clip_id);
        }
    }

    fn open_inspect_modal(&mut self, clip_id: &str) {
        if let Some(clip) = self.config.clips.iter().find(|c| c.id == clip_id) {
            self.inspect_modal = Some(InspectClipModal {
                clip_id: clip.id.clone(),
                name: clip.name.clone(),
                color_index: clip.color_index,
                tags: clip.tags.clone(),
                new_tag_input: String::new(),
                error: None,
            });
        }
    }

    fn save_modal_clip(&mut self) {
        let Some(modal) = self.import_modal.take() else {
            return;
        };
        let name = if modal.clip_name.trim().is_empty() {
            "Clip".to_string()
        } else {
            modal.clip_name.trim().to_string()
        };

        let cleaned_tags = clean_tags(&modal.tags);

        if let Some(ref replace_id) = modal.replacing_clip_id {
            self.audio.stop_clip(replace_id);
            let old_rel = self
                .config
                .clips
                .iter()
                .find(|c| &c.id == replace_id)
                .map(|c| c.relative_path.clone());

            let (abs_path, rel_path) = unique_clip_path(&self.root_dir, &name);
            match export_trimmed_wav(
                &modal.decoded.samples_stereo,
                modal.decoded.sample_rate,
                modal.start_secs,
                modal.end_secs,
                &abs_path,
            ) {
                Ok(duration_secs) => {
                    if let Some(old) = old_rel {
                        if old != rel_path {
                            delete_clip_file(&self.root_dir, &old);
                        }
                    }
                    let sliced = slice_stereo_range(
                        &modal.decoded.samples_stereo,
                        modal.decoded.sample_rate,
                        modal.start_secs,
                        modal.end_secs,
                    )
                    .to_vec();
                    let peaks = compute_waveform_peaks(&sliced, 48);
                    self.clip_cache
                        .insert(replace_id.clone(), Arc::new(sliced));
                    if let Some(clip) = self
                        .config
                        .clips
                        .iter_mut()
                        .find(|c| &c.id == replace_id)
                    {
                        clip.name = name;
                        clip.relative_path = rel_path.clone();
                        clip.color_index = modal.color_index;
                        clip.duration_secs = duration_secs;
                        clip.waveform_peaks = peaks;
                        clip.tags = cleaned_tags;
                    }
                    self.sync_selected_category();
                    self.save_current_config();
                    self.audio.stop_preview();
                    self.status_message = Some(format!("Updated audio in {}", rel_path));
                }
                Err(e) => {
                    let mut retry_modal = modal;
                    retry_modal.error = Some(e);
                    self.import_modal = Some(retry_modal);
                }
            }
            return;
        }

        let (abs_path, rel_path) = unique_clip_path(&self.root_dir, &name);
        match export_trimmed_wav(
            &modal.decoded.samples_stereo,
            modal.decoded.sample_rate,
            modal.start_secs,
            modal.end_secs,
            &abs_path,
        ) {
            Ok(duration_secs) => {
                let sliced = slice_stereo_range(
                    &modal.decoded.samples_stereo,
                    modal.decoded.sample_rate,
                    modal.start_secs,
                    modal.end_secs,
                )
                .to_vec();

                let id = uuid::Uuid::new_v4().to_string();
                let mut meta = build_clip_metadata(
                    id.clone(),
                    name,
                    rel_path.clone(),
                    modal.color_index,
                    duration_secs,
                    &sliced,
                );
                meta.tags = cleaned_tags;
                self.clip_cache.insert(id, Arc::new(sliced));
                self.config.clips.push(meta);
                self.save_current_config();
                self.audio.stop_preview();
                self.status_message = Some(format!("Saved clip to {}", rel_path));
            }
            Err(e) => {
                let mut retry_modal = modal;
                retry_modal.error = Some(e);
                self.import_modal = Some(retry_modal);
            }
        }
    }

    fn delete_clip(&mut self, id: &str) {
        self.audio.stop_clip(id);
        if let Some(pos) = self.config.clips.iter().position(|c| c.id == id) {
            let removed = self.config.clips.remove(pos);
            delete_clip_file(&self.root_dir, &removed.relative_path);
            self.clip_cache.remove(id);
            self.sync_selected_category();
            self.save_current_config();
            self.status_message = Some(format!("Removed '{}'", removed.name));
        }
    }

    fn toggle_play_stop(&mut self, id: &str, currently_playing: bool) {
        if currently_playing {
            self.audio.stop_clip(id);
            return;
        }
        if let Some(samples) = self.clip_cache.get(id) {
            self.audio
                .play_clip(id.to_string(), Arc::clone(samples), self.config.io.overlap_mode);
        } else if let Some(meta) = self.config.clips.iter().find(|c| c.id == id) {
            let path = self.root_dir.join(&meta.relative_path);
            match decode_audio_file(&path, ENGINE_SAMPLE_RATE) {
                Ok(decoded) => {
                    let arc = Arc::new(decoded.samples_stereo);
                    self.clip_cache.insert(id.to_string(), Arc::clone(&arc));
                    self.audio
                        .play_clip(id.to_string(), arc, self.config.io.overlap_mode);
                }
                Err(e) => {
                    self.status_message = Some(format!("Could not play '{}': {}", meta.name, e));
                }
            }
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        let pal = theme_palette(self.config.io.theme);
        let categories = derive_categories(&self.config.clips);
        let cat_counts: HashMap<String, usize> = {
            let mut map = HashMap::new();
            for clip in &self.config.clips {
                if is_uncategorized(clip) {
                    *map.entry(UNCATEGORIZED_CATEGORY.to_lowercase()).or_insert(0) += 1;
                } else {
                    for tag in &clip.tags {
                        let key = tag.trim().to_lowercase();
                        if !key.is_empty() {
                            *map.entry(key).or_insert(0) += 1;
                        }
                    }
                }
            }
            map
        };

        egui::TopBottomPanel::top("top_bar")
            .exact_height(56.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .stroke(Stroke::new(1.0, pal.border_idle)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("AJAIRA FM")
                            .size(17.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    if let Some((badge, col)) = pal.on_air_badge {
                        egui::Frame::new()
                            .fill(col.gamma_multiply(0.18))
                            .corner_radius(CornerRadius::same(6))
                            .stroke(Stroke::new(1.0, col.gamma_multiply(0.8)))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(badge).size(10.0).strong().color(col));
                            });
                    }
                    ui.add_space(8.0);

                    // Unified Search input
                    let search_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text(format!("{} Search clips, tags...", icons::MAGNIFYING_GLASS))
                            .desired_width(160.0),
                    );
                    self.search_bar_rect = Some(search_resp.rect);
                    if search_resp.gained_focus() || search_resp.changed() {
                        self.search_popup_open = !self.search_query.trim().is_empty();
                    }

                    if !self.search_query.is_empty() && ui.small_button(icons::X).clicked() {
                        self.search_query.clear();
                        self.search_popup_open = false;
                    }

                    ui.add_space(4.0);

                    // Category / Tags dropdown menu
                    let cat_label = match &self.selected_category {
                        Some(cat) => format!("{} {}", icons::TAG, cat),
                        None => "All Clips".to_string(),
                    };
                    egui::ComboBox::from_id_salt("category_filter_combo")
                        .width(105.0)
                        .truncate()
                        .selected_text(cat_label)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(self.selected_category.is_none(), "All Clips")
                                .clicked()
                            {
                                self.selected_category = None;
                            }
                            ui.separator();
                            ui.label(RichText::new("Tags").size(11.0).strong().color(pal.text_muted));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.category_filter_search)
                                    .hint_text("Filter tags...")
                                    .desired_width(150.0),
                            );
                            ui.add_space(4.0);
                            let tag_q = self.category_filter_search.trim().to_lowercase();
                            egui::ScrollArea::vertical()
                                .max_height(220.0)
                                .show(ui, |ui| {
                                    let mut any = false;
                                    for cat in &categories {
                                        if !tag_q.is_empty()
                                            && !cat.to_lowercase().contains(&tag_q)
                                        {
                                            continue;
                                        }
                                        any = true;
                                        let count = cat_counts
                                            .get(&cat.to_lowercase())
                                            .copied()
                                            .unwrap_or(0);
                                        let is_sel = self
                                            .selected_category
                                            .as_ref()
                                            .is_some_and(|s| s.eq_ignore_ascii_case(cat));
                                        let label = format!("{} ({})", cat, count);
                                        if ui.selectable_label(is_sel, label).clicked() {
                                            self.selected_category = Some(cat.clone());
                                        }
                                    }
                                    if !any {
                                        ui.label(
                                            RichText::new("No matching tags")
                                                .size(11.5)
                                                .color(pal.text_muted),
                                        );
                                    }
                                });
                        });

                    ui.add_space(4.0);
                    if ui
                        .selectable_label(
                            self.config.io.overlap_mode,
                            RichText::new("Overlap").size(12.5),
                        )
                        .on_hover_text("Allow multiple clips to play at the same time")
                        .clicked()
                    {
                        self.config.io.overlap_mode = !self.config.io.overlap_mode;
                        self.save_current_config();
                    }

                    if ui
                        .selectable_label(
                            self.show_io_panel,
                            RichText::new(format!("{} I/O", icons::SLIDERS_HORIZONTAL)).size(12.5),
                        )
                        .clicked()
                    {
                        self.show_io_panel = !self.show_io_panel;
                    }

                    // Global Wheel Hotkey selector
                    let mut hotkey_changed = false;
                    egui::ComboBox::from_id_salt("wheel_hotkey_combo")
                        .width(96.0)
                        .truncate()
                        .selected_text(format!("{} {}", icons::CROSSHAIR, self.config.io.wheel_hotkey.label()))
                        .show_ui(ui, |ui| {
                            for &opt in WheelHotkeyOption::ALL {
                                let is_sel = self.config.io.wheel_hotkey == opt;
                                if ui.selectable_label(is_sel, opt.label()).clicked() {
                                    self.config.io.wheel_hotkey = opt;
                                    hotkey_changed = true;
                                }
                            }
                        });
                    if hotkey_changed {
                        self.hotkey_listener
                            .restart(ctx.clone(), self.config.io.wheel_hotkey);
                        if let Some(ref err) = self.hotkey_listener.registration_error {
                            self.status_message = Some(err.clone());
                        } else {
                            self.status_message = Some(format!(
                                "Wheel shortcut set to {}",
                                self.config.io.wheel_hotkey.label()
                            ));
                        }
                        self.save_current_config();
                    }

                    // Theme Switcher dropdown
                    let mut theme_changed = false;
                    egui::ComboBox::from_id_salt("theme_combo")
                        .width(108.0)
                        .truncate()
                        .selected_text(format!("{} {}", icons::PALETTE, self.config.io.theme.label()))
                        .show_ui(ui, |ui| {
                            for &opt in ThemeOption::ALL {
                                let is_sel = self.config.io.theme == opt;
                                if ui.selectable_label(is_sel, opt.label()).clicked() {
                                    self.config.io.theme = opt;
                                    theme_changed = true;
                                }
                            }
                        });
                    if theme_changed {
                        apply_studio_theme(ctx, self.config.io.theme);
                        self.save_current_config();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let add_btn = egui::Button::new(
                            RichText::new(format!("{} Add Clip", icons::PLUS))
                                .color(pal.primary_text)
                                .strong(),
                        )
                        .fill(pal.primary)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(96.0, 32.0));
                        if ui.add(add_btn).clicked() {
                            self.trigger_file_picker(None);
                        }

                        ui.add_space(6.0);

                        let stop_btn = egui::Button::new(
                            RichText::new(format!("{} Stop All", icons::STOP))
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(pal.danger)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(90.0, 32.0));
                        if ui
                            .add(stop_btn)
                            .on_hover_text("Silence all playing clips (Esc)")
                            .clicked()
                        {
                            self.audio.stop_all();
                        }
                    });
                });
            });
    }

    /// Unified "big search" dropdown showing matching Clips, matching Tags, and matching Categories.
    fn render_search_popup(&mut self, ctx: &egui::Context) {
        if !self.search_popup_open {
            return;
        }
        let query = self.search_query.trim().to_lowercase();
        if query.is_empty() {
            self.search_popup_open = false;
            return;
        }
        let Some(anchor) = self.search_bar_rect else {
            return;
        };

        let matching_clips: Vec<_> = self
            .config
            .clips
            .iter()
            .filter(|c| c.name.to_lowercase().contains(&query))
            .take(6)
            .cloned()
            .collect();

        let matching_tagged: Vec<(String, String, String)> = self
            .config
            .clips
            .iter()
            .filter_map(|c| {
                c.tags
                    .iter()
                    .find(|t| t.to_lowercase().contains(&query))
                    .map(|t| (c.id.clone(), c.name.clone(), t.clone()))
            })
            .take(6)
            .collect();

        let matching_cats: Vec<String> = derive_categories(&self.config.clips)
            .into_iter()
            .filter(|cat| cat.to_lowercase().contains(&query))
            .take(6)
            .collect();

        let mut play_clip_id: Option<String> = None;
        let mut pick_category: Option<String> = None;
        let mut close_popup = false;

        let area_resp = egui::Area::new(egui::Id::new("big_search_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(anchor.min.x, anchor.max.y + 6.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(BG_SURFACE)
                    .corner_radius(CornerRadius::same(10))
                    .stroke(Stroke::new(1.0, BORDER_IDLE))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(360.0);

                        if matching_clips.is_empty()
                            && matching_tagged.is_empty()
                            && matching_cats.is_empty()
                        {
                            ui.label(
                                RichText::new("No matching clips, tags, or categories")
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
                            return;
                        }

                        // 1. Clips section (green tint)
                        if !matching_clips.is_empty() {
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(16, 185, 129, 24))
                                .corner_radius(CornerRadius::same(8))
                                .stroke(Stroke::new(
                                    1.0,
                                    Color32::from_rgba_unmultiplied(16, 185, 129, 70),
                                ))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("Clips")
                                            .size(11.5)
                                            .strong()
                                            .color(accent_color(2)),
                                    );
                                    for clip in &matching_clips {
                                        if ui
                                            .selectable_label(false, &clip.name)
                                            .clicked()
                                        {
                                            play_clip_id = Some(clip.id.clone());
                                            close_popup = true;
                                        }
                                    }
                                });
                            ui.add_space(6.0);
                        }

                        // 2. Tags section (blue tint)
                        if !matching_tagged.is_empty() {
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(56, 189, 248, 24))
                                .corner_radius(CornerRadius::same(8))
                                .stroke(Stroke::new(
                                    1.0,
                                    Color32::from_rgba_unmultiplied(56, 189, 248, 70),
                                ))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("Tags")
                                            .size(11.5)
                                            .strong()
                                            .color(accent_color(3)),
                                    );
                                    for (id, name, tag) in &matching_tagged {
                                        ui.horizontal(|ui| {
                                            if ui.selectable_label(false, name).clicked() {
                                                play_clip_id = Some(id.clone());
                                                close_popup = true;
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!("tag {}", tag))
                                                            .size(11.0)
                                                            .color(TEXT_MUTED),
                                                    );
                                                },
                                            );
                                        });
                                    }
                                });
                            ui.add_space(6.0);
                        }

                        // 3. Categories section (amber tint)
                        if !matching_cats.is_empty() {
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 24))
                                .corner_radius(CornerRadius::same(8))
                                .stroke(Stroke::new(
                                    1.0,
                                    Color32::from_rgba_unmultiplied(245, 158, 11, 70),
                                ))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("Categories")
                                            .size(11.5)
                                            .strong()
                                            .color(accent_color(1)),
                                    );
                                    for cat in &matching_cats {
                                        if ui.selectable_label(false, cat).clicked() {
                                            pick_category = Some(cat.clone());
                                            close_popup = true;
                                        }
                                    }
                                });
                        }
                    });
            });

        // Close popup if clicked outside both search bar and popup area
        if ctx.input(|i| i.pointer.any_click()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !anchor.contains(pos) && !area_resp.response.rect.contains(pos) {
                    close_popup = true;
                }
            }
        }

        if let Some(id) = play_clip_id {
            self.toggle_play_stop(&id, false);
        }
        if let Some(cat) = pick_category {
            self.selected_category = Some(cat);
            self.search_query.clear();
        }
        if close_popup {
            self.search_popup_open = false;
        }
    }

    fn render_io_panel(&mut self, ctx: &egui::Context) {
        if !self.show_io_panel {
            return;
        }

        let pal = theme_palette(self.config.io.theme);
        let meters = self.audio.meters();
        let mut rebuild_needed = false;
        let mut gains_changed = false;

        egui::SidePanel::right("io_mixer_panel")
            .resizable(true)
            .default_width(335.0)
            .min_width(310.0)
            .max_width(440.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .inner_margin(egui::Margin::same(14))
                    .stroke(Stroke::new(1.0, pal.border_idle)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("I/O MIXER")
                                .size(13.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Refresh").clicked() {
                                self.refresh_devices();
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Buffer:").size(11.5).color(TEXT_MUTED));
                        egui::ComboBox::from_id_salt("buffer_size_combo")
                            .width(ui.available_width())
                            .selected_text(self.config.io.buffer_size.label())
                            .show_ui(ui, |ui| {
                                for &opt in crate::models::BufferSizeOption::ALL {
                                    let is_sel = self.config.io.buffer_size == opt;
                                    if ui.selectable_label(is_sel, opt.label()).clicked() {
                                        self.config.io.buffer_size = opt;
                                        rebuild_needed = true;
                                    }
                                }
                            });
                    });
                    ui.add_space(10.0);

                    // 1. INPUT (Mic)
                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0, pal.border_idle))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} INPUT (Microphone)", icons::MICROPHONE))
                                    .size(12.0)
                                    .strong()
                                    .color(accent_color(2)),
                            );
                            ui.add_space(6.0);

                            let selected_in = self
                                .config
                                .io
                                .input_device
                                .as_deref()
                                .unwrap_or("Default Input");
                            egui::ComboBox::from_id_salt("input_device_combo")
                                .width(ui.available_width())
                                .truncate()
                                .selected_text(selected_in)
                                .show_ui(ui, |ui| {
                                    for dev in &self.input_devices {
                                        let is_sel =
                                            self.config.io.input_device.as_deref() == Some(dev);
                                        if ui.selectable_label(is_sel, dev).clicked() {
                                            self.config.io.input_device = Some(dev.clone());
                                            rebuild_needed = true;
                                        }
                                    }
                                });

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Input Level").size(12.0).color(TEXT_MUTED));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0}%",
                                                self.config.io.input_level * 100.0
                                            ))
                                            .size(11.5)
                                            .monospace()
                                            .color(TEXT_PRIMARY),
                                        );
                                    },
                                );
                            });
                            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.config.io.input_level, 0.0..=1.5)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                gains_changed = true;
                            }

                            ui.add_space(8.0);
                            draw_vertical_db_meters(
                                ui,
                                &[("Mic In", meters.input_db)],
                                92.0,
                                &pal,
                            );
                        });

                    ui.add_space(10.0);

                    // 2. OUTPUT (Destination)
                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0, pal.border_idle))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} OUTPUT (Main Destination)", icons::SPEAKER_HIGH))
                                    .size(12.0)
                                    .strong()
                                    .color(accent_color(3)),
                            );
                            ui.add_space(6.0);

                            let selected_out = self
                                .config
                                .io
                                .output_device
                                .as_deref()
                                .unwrap_or("Default Output");
                            egui::ComboBox::from_id_salt("output_device_combo")
                                .width(ui.available_width())
                                .truncate()
                                .selected_text(selected_out)
                                .show_ui(ui, |ui| {
                                    for dev in &self.output_devices {
                                        let is_sel =
                                            self.config.io.output_device.as_deref() == Some(dev);
                                        if ui.selectable_label(is_sel, dev).clicked() {
                                            self.config.io.output_device = Some(dev.clone());
                                            rebuild_needed = true;
                                        }
                                    }
                                });

                            ui.add_space(10.0);
                            draw_vertical_db_meters(
                                ui,
                                &[
                                    ("Total", meters.output_total_db),
                                    ("Clips", meters.output_clips_db),
                                    ("Mic", meters.output_mic_db),
                                ],
                                110.0,
                                &pal,
                            );
                        });

                    ui.add_space(10.0);

                    // 3. MONITOR (Local Mix)
                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0, pal.border_idle))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} MONITOR (Local Mix)", icons::HEADPHONES))
                                    .size(12.0)
                                    .strong()
                                    .color(accent_color(4)),
                            );
                            ui.add_space(6.0);

                            let selected_mon = self
                                .config
                                .io
                                .monitor_device
                                .as_deref()
                                .unwrap_or("Default Output");
                            egui::ComboBox::from_id_salt("monitor_device_combo")
                                .width(ui.available_width())
                                .truncate()
                                .selected_text(selected_mon)
                                .show_ui(ui, |ui| {
                                    for dev in &self.output_devices {
                                        let is_sel =
                                            self.config.io.monitor_device.as_deref() == Some(dev);
                                        if ui.selectable_label(is_sel, dev).clicked() {
                                            self.config.io.monitor_device = Some(dev.clone());
                                            rebuild_needed = true;
                                        }
                                    }
                                });

                            if self.config.io.output_device == self.config.io.monitor_device {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Tip: Set Monitor to Headphones if Output is a Virtual Cable.")
                                        .size(10.5)
                                        .color(TEXT_MUTED),
                                );
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Monitor Mic").size(12.0).color(TEXT_MUTED));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0}%",
                                                self.config.io.monitor_mic_level * 100.0
                                            ))
                                            .size(11.5)
                                            .monospace()
                                            .color(TEXT_PRIMARY),
                                        );
                                    },
                                );
                            });
                            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.config.io.monitor_mic_level,
                                        0.0..=1.5,
                                    )
                                    .show_value(false),
                                )
                                .changed()
                            {
                                gains_changed = true;
                            }

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Monitor Soundboard")
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0}%",
                                                self.config.io.monitor_clips_level * 100.0
                                            ))
                                            .size(11.5)
                                            .monospace()
                                            .color(TEXT_PRIMARY),
                                        );
                                    },
                                );
                            });
                            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.config.io.monitor_clips_level,
                                        0.0..=1.5,
                                    )
                                    .show_value(false),
                                )
                                .changed()
                            {
                                gains_changed = true;
                            }

                            ui.add_space(10.0);
                            draw_vertical_db_meters(
                                ui,
                                &[
                                    ("Total", meters.monitor_total_db),
                                    ("Clips", meters.monitor_clips_db),
                                    ("Mic", meters.monitor_mic_db),
                                ],
                                110.0,
                                &pal,
                            );
                        });
                });
            });

        if rebuild_needed {
            self.audio.rebuild_streams(&self.config.io);
            if let Some(err) = &self.audio.last_error {
                self.status_message = Some(err.clone());
            }
            self.save_current_config();
        } else if gains_changed {
            self.audio.update_gains(&self.config.io);
            self.save_current_config();
        }
    }

    fn render_pad_grid(&mut self, ctx: &egui::Context) {
        let active_list = self.audio.active_progress();
        let active_map: HashMap<String, (f32, f32)> = active_list
            .into_iter()
            .map(|p| (p.id, (p.elapsed_secs, p.total_secs)))
            .collect();

        let query = self.search_query.trim().to_lowercase();
        let selected_cat = self.selected_category.as_ref().map(|s| s.to_lowercase());

        let clips_snapshot: Vec<_> = self
            .config
            .clips
            .iter()
            .filter(|c| {
                let matches_cat = match &selected_cat {
                    Some(cat) if cat == &UNCATEGORIZED_CATEGORY.to_lowercase() => {
                        is_uncategorized(c)
                    }
                    Some(cat) => c.tags.iter().any(|t| t.trim().to_lowercase() == *cat),
                    None => true,
                };
                let matches_query = query.is_empty()
                    || c.name.to_lowercase().contains(&query)
                    || c.tags.iter().any(|t| t.to_lowercase().contains(&query));
                matches_cat && matches_query
            })
            .cloned()
            .collect();

        let mut toggle_target: Option<(String, bool)> = None;
        let mut inspect_target: Option<String> = None;
        let mut delete_target: Option<String> = None;

        let pal = theme_palette(self.config.io.theme);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_window)
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                if clips_snapshot.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(60.0);
                            let msg = if self.config.clips.is_empty() {
                                "No clips yet — click '+ Add Clip' or drag & drop an audio file anywhere"
                            } else {
                                "No clips match the current filter"
                            };
                            ui.label(RichText::new(msg).size(15.0).color(TEXT_MUTED));
                        });
                    });
                    return;
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let avail_w = ui.available_width();
                    let spacing = 12.0;
                    let cols = ((avail_w + spacing) / (230.0 + spacing)).floor().max(1.0) as usize;
                    let card_w =
                        ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(160.0);

                    for row in clips_snapshot.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = spacing;
                            for clip in row {
                                let playback = active_map.get(&clip.id).copied();
                                match draw_pad_card(ui, clip, playback, card_w, &pal) {
                                    PadAction::TogglePlayStop => {
                                        toggle_target =
                                            Some((clip.id.clone(), playback.is_some()));
                                    }
                                    PadAction::Inspect => {
                                        inspect_target = Some(clip.id.clone());
                                    }
                                    PadAction::Delete => {
                                        delete_target = Some(clip.id.clone());
                                    }
                                    PadAction::None => {}
                                }
                            }
                        });
                        ui.add_space(spacing);
                    }
                });
            });

        if let Some((id, is_playing)) = toggle_target {
            self.toggle_play_stop(&id, is_playing);
        }
        if let Some(id) = inspect_target {
            self.open_inspect_modal(&id);
        }
        if let Some(id) = delete_target {
            self.delete_clip(&id);
        }
    }

    fn render_inspect_modal(&mut self, ctx: &egui::Context) {
        if self.inspect_modal.is_none() {
            return;
        }

        let existing_categories = derive_categories(&self.config.clips);
        let mut save_clicked = false;
        let mut cancel_clicked = false;
        let mut delete_clicked = false;
        let mut change_audio_for_id: Option<String> = None;

        let current_rel_path = self
            .inspect_modal
            .as_ref()
            .and_then(|m| self.config.clips.iter().find(|c| c.id == m.clip_id))
            .map(|c| c.relative_path.clone())
            .unwrap_or_default();

        if let Some(ref mut modal) = self.inspect_modal {
            egui::Window::new("Inspect Clip")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(480.0, 420.0))
                .show(ctx, |ui| {
                    ui.label(RichText::new("Clip Name").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut modal.name)
                            .desired_width(ui.available_width()),
                    );

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Pad Color:").size(12.0).color(TEXT_MUTED));
                        for (idx, (label, _)) in ACCENT_PALETTE.iter().enumerate() {
                            let col = accent_color(idx);
                            let selected = modal.color_index == idx;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            ui.painter().rect_filled(rect, CornerRadius::same(6), col);
                            if selected {
                                ui.painter().rect_stroke(
                                    rect.expand(2.0),
                                    CornerRadius::same(7),
                                    Stroke::new(2.0, Color32::WHITE),
                                    StrokeKind::Outside,
                                );
                            }
                            if resp.on_hover_text(*label).clicked() {
                                modal.color_index = idx;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("File: {}", current_rel_path))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Change Audio...").clicked() {
                                change_audio_for_id = Some(modal.clip_id.clone());
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Tags (Categories update automatically)")
                            .size(12.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    // Editable list of current tags
                    let mut remove_idx: Option<usize> = None;
                    egui::ScrollArea::vertical()
                        .max_height(130.0)
                        .show(ui, |ui| {
                            if modal.tags.is_empty() {
                                ui.label(
                                    RichText::new("No tags assigned yet")
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                            for (idx, tag) in modal.tags.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(tag).desired_width(220.0),
                                    );
                                    if ui.small_button("×").clicked() {
                                        remove_idx = Some(idx);
                                    }
                                });
                            }
                        });
                    if let Some(idx) = remove_idx {
                        modal.tags.remove(idx);
                    }

                    ui.add_space(6.0);
                    // Add new tag row
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut modal.new_tag_input)
                                .hint_text("Add tag (e.g. bangla, meme)...")
                                .desired_width(240.0),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.button("+ Add Tag").clicked() || enter {
                            let candidate = modal.new_tag_input.trim().to_string();
                            if !candidate.is_empty()
                                && !modal
                                    .tags
                                    .iter()
                                    .any(|t| t.trim().eq_ignore_ascii_case(&candidate))
                            {
                                modal.tags.push(candidate);
                            }
                            modal.new_tag_input.clear();
                        }
                    });

                    // Quick-add chips from existing categories
                    let suggestions: Vec<_> = existing_categories
                        .iter()
                        .filter(|cat| {
                            !modal
                                .tags
                                .iter()
                                .any(|t| t.trim().eq_ignore_ascii_case(cat))
                        })
                        .take(8)
                        .cloned()
                        .collect();
                    if !suggestions.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Existing:").size(11.0).color(TEXT_MUTED));
                            for cat in suggestions {
                                if ui.small_button(format!("+ {}", cat)).clicked() {
                                    modal.tags.push(cat);
                                }
                            }
                        });
                    }

                    if let Some(ref err) = modal.error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).color(COLOR_DANGER).size(12.0));
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let del_btn = egui::Button::new(
                            RichText::new("Delete Clip").color(Color32::WHITE),
                        )
                        .fill(COLOR_DANGER)
                        .corner_radius(CornerRadius::same(8));
                        if ui.add(del_btn).clicked() {
                            delete_clicked = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let save_btn = egui::Button::new(
                                RichText::new("Save Changes").color(Color32::WHITE).strong(),
                            )
                            .fill(COLOR_PRIMARY)
                            .corner_radius(CornerRadius::same(8));
                            if ui.add(save_btn).clicked() {
                                save_clicked = true;
                            }
                            if ui.button("Cancel").clicked() {
                                cancel_clicked = true;
                            }
                        });
                    });
                });
        }

        if let Some(id) = change_audio_for_id {
            self.inspect_modal = None;
            self.trigger_file_picker(Some(id));
            return;
        }
        if cancel_clicked {
            self.inspect_modal = None;
            return;
        }
        if delete_clicked {
            if let Some(modal) = self.inspect_modal.take() {
                self.delete_clip(&modal.clip_id);
            }
            return;
        }
        if save_clicked {
            if let Some(modal) = self.inspect_modal.take() {
                let new_name = if modal.name.trim().is_empty() {
                    "Clip".to_string()
                } else {
                    modal.name.trim().to_string()
                };
                let cleaned_tags = clean_tags(&modal.tags);
                let mut rename_err: Option<String> = None;

                if let Some(clip) = self
                    .config
                    .clips
                    .iter_mut()
                    .find(|c| c.id == modal.clip_id)
                {
                    match rename_clip_file(&self.root_dir, &clip.relative_path, &new_name) {
                        Ok(new_rel) => {
                            clip.relative_path = new_rel;
                            clip.name = new_name.clone();
                            clip.color_index = modal.color_index;
                            clip.tags = cleaned_tags;
                        }
                        Err(e) => rename_err = Some(e),
                    }
                }

                if let Some(e) = rename_err {
                    let mut retry = modal;
                    retry.error = Some(e);
                    self.inspect_modal = Some(retry);
                } else {
                    self.sync_selected_category();
                    self.save_current_config();
                    self.status_message = Some(format!("Updated '{}'", new_name));
                }
            }
        }
    }

    fn render_import_modal(&mut self, ctx: &egui::Context) {
        if self.import_modal.is_none() {
            return;
        }

        let mut save_clicked = false;
        let mut cancel_clicked = false;
        let mut preview_clicked = false;
        let mut stop_preview_clicked = false;

        let is_preview_playing = self
            .audio
            .active_progress()
            .iter()
            .any(|p| p.id == "__preview__");

        if let Some(ref mut modal) = self.import_modal {
            let title = if modal.replacing_clip_id.is_some() {
                "Replace & Trim Audio Clip"
            } else {
                "Add & Trim Audio Clip"
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(560.0, 440.0))
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Clip Name (saved to clips/<name>.wav)")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut modal.clip_name)
                            .desired_width(ui.available_width()),
                    );

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Pad Color:").size(12.5).color(TEXT_MUTED));
                        for (idx, (label, _)) in ACCENT_PALETTE.iter().enumerate() {
                            let col = accent_color(idx);
                            let selected = modal.color_index == idx;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            ui.painter().rect_filled(rect, CornerRadius::same(6), col);
                            if selected {
                                ui.painter().rect_stroke(
                                    rect.expand(2.0),
                                    CornerRadius::same(7),
                                    Stroke::new(2.0, Color32::WHITE),
                                    StrokeKind::Outside,
                                );
                            }
                            if resp.on_hover_text(*label).clicked() {
                                modal.color_index = idx;
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tags:").size(12.0).color(TEXT_MUTED));
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut modal.new_tag_input)
                                .hint_text("Add tag...")
                                .desired_width(140.0),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.small_button("+").clicked() || enter {
                            let t = modal.new_tag_input.trim().to_string();
                            if !t.is_empty()
                                && !modal
                                    .tags
                                    .iter()
                                    .any(|x| x.trim().eq_ignore_ascii_case(&t))
                            {
                                modal.tags.push(t);
                            }
                            modal.new_tag_input.clear();
                        }
                        let mut remove_t: Option<usize> = None;
                        for (idx, tag) in modal.tags.iter().enumerate() {
                            if ui.small_button(format!("{} ×", tag)).clicked() {
                                remove_t = Some(idx);
                            }
                        }
                        if let Some(i) = remove_t {
                            modal.tags.remove(i);
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Trim Waveform (drag handles or use sliders)")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);

                    // Interactive waveform trimmer
                    let wave_w = ui.available_width();
                    let wave_h = 96.0;
                    let (wave_rect, wave_resp) =
                        ui.allocate_exact_size(Vec2::new(wave_w, wave_h), Sense::click_and_drag());
                    let painter = ui.painter_at(wave_rect);

                    painter.rect_filled(
                        wave_rect,
                        CornerRadius::same(8),
                        Color32::from_rgb(0x0E, 0x0F, 0x14),
                    );
                    painter.rect_stroke(
                        wave_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, BORDER_IDLE),
                        StrokeKind::Inside,
                    );

                    let start_frac = (modal.start_secs / modal.total_secs).clamp(0.0, 1.0);
                    let end_frac = (modal.end_secs / modal.total_secs).clamp(0.0, 1.0);
                    let start_x = wave_rect.min.x + start_frac * wave_rect.width();
                    let end_x = wave_rect.min.x + end_frac * wave_rect.width();
                    let accent = accent_color(modal.color_index);

                    let bars = &modal.waveform_peaks;
                    if !bars.is_empty() {
                        let step = wave_rect.width() / bars.len() as f32;
                        let bar_w = (step * 0.6).max(1.5);
                        let mid_y = wave_rect.center().y;
                        let max_half = wave_rect.height() * 0.42;

                        for (i, &peak) in bars.iter().enumerate() {
                            let x = wave_rect.min.x + i as f32 * step + step * 0.5;
                            let frac = i as f32 / bars.len() as f32;
                            let in_range = frac >= start_frac && frac <= end_frac;
                            let col = if in_range {
                                accent
                            } else {
                                Color32::from_rgb(0x37, 0x3C, 0x4A)
                            };
                            let half_h = (peak * max_half).max(2.0);
                            let r = Rect::from_center_size(
                                Pos2::new(x, mid_y),
                                Vec2::new(bar_w, half_h * 2.0),
                            );
                            painter.rect_filled(r, CornerRadius::same(1), col);
                        }
                    }

                    if start_x > wave_rect.min.x {
                        let left_dim = Rect::from_min_max(
                            wave_rect.min,
                            Pos2::new(start_x, wave_rect.max.y),
                        );
                        painter.rect_filled(
                            left_dim,
                            CornerRadius::ZERO,
                            Color32::from_black_alpha(110),
                        );
                    }
                    if end_x < wave_rect.max.x {
                        let right_dim = Rect::from_min_max(
                            Pos2::new(end_x, wave_rect.min.y),
                            wave_rect.max,
                        );
                        painter.rect_filled(
                            right_dim,
                            CornerRadius::ZERO,
                            Color32::from_black_alpha(110),
                        );
                    }

                    painter.line_segment(
                        [
                            Pos2::new(start_x, wave_rect.min.y),
                            Pos2::new(start_x, wave_rect.max.y),
                        ],
                        Stroke::new(2.5, Color32::WHITE),
                    );
                    painter.line_segment(
                        [
                            Pos2::new(end_x, wave_rect.min.y),
                            Pos2::new(end_x, wave_rect.max.y),
                        ],
                        Stroke::new(2.5, Color32::WHITE),
                    );

                    if wave_resp.drag_started() {
                        if let Some(pos) = wave_resp.interact_pointer_pos() {
                            let dist_start = (pos.x - start_x).abs();
                            let dist_end = (pos.x - end_x).abs();
                            modal.dragging_handle = Some(if dist_start <= dist_end {
                                TrimHandle::Start
                            } else {
                                TrimHandle::End
                            });
                        }
                    }
                    if wave_resp.dragged() {
                        if let (Some(handle), Some(pos)) =
                            (modal.dragging_handle, wave_resp.interact_pointer_pos())
                        {
                            let frac =
                                ((pos.x - wave_rect.min.x) / wave_rect.width()).clamp(0.0, 1.0);
                            let t = frac * modal.total_secs;
                            let min_gap = 0.05f32.min(modal.total_secs * 0.5);
                            match handle {
                                TrimHandle::Start => {
                                    modal.start_secs =
                                        t.clamp(0.0, (modal.end_secs - min_gap).max(0.0));
                                }
                                TrimHandle::End => {
                                    modal.end_secs = t.clamp(
                                        (modal.start_secs + min_gap).min(modal.total_secs),
                                        modal.total_secs,
                                    );
                                }
                            }
                        }
                    }
                    if wave_resp.drag_stopped() {
                        modal.dragging_handle = None;
                    }

                    ui.add_space(8.0);
                    let min_gap = 0.05f32.min(modal.total_secs * 0.5);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Start:").size(12.0).color(TEXT_MUTED));
                        ui.add(
                            egui::Slider::new(
                                &mut modal.start_secs,
                                0.0..=(modal.end_secs - min_gap).max(0.0),
                            )
                            .show_value(false),
                        );
                        ui.label(
                            RichText::new(format_duration(modal.start_secs, true))
                                .monospace()
                                .size(12.0),
                        );
                    });

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("End:  ").size(12.0).color(TEXT_MUTED));
                        ui.add(
                            egui::Slider::new(
                                &mut modal.end_secs,
                                (modal.start_secs + min_gap).min(modal.total_secs)
                                    ..=modal.total_secs,
                            )
                            .show_value(false),
                        );
                        ui.label(
                            RichText::new(format_duration(modal.end_secs, true))
                                .monospace()
                                .size(12.0),
                        );
                    });

                    ui.add_space(4.0);
                    let selected_dur = (modal.end_secs - modal.start_secs).max(0.0);
                    ui.label(
                        RichText::new(format!(
                            "Selected length: {} (of {})",
                            format_duration(selected_dur, true),
                            format_duration(modal.total_secs, true)
                        ))
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );

                    if let Some(ref err) = modal.error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).color(COLOR_DANGER).size(12.0));
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if is_preview_playing {
                            if ui.button("■ Stop Preview").clicked() {
                                stop_preview_clicked = true;
                            }
                        } else if ui.button("▶ Preview Selection").clicked() {
                            preview_clicked = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let save_btn = egui::Button::new(
                                RichText::new("Save Clip").color(Color32::WHITE).strong(),
                            )
                            .fill(COLOR_PRIMARY)
                            .corner_radius(CornerRadius::same(8));
                            if ui.add(save_btn).clicked() {
                                save_clicked = true;
                            }
                            if ui.button("Cancel").clicked() {
                                cancel_clicked = true;
                            }
                        });
                    });
                });
        }

        if preview_clicked {
            if let Some(ref modal) = self.import_modal {
                let sliced = slice_stereo_range(
                    &modal.decoded.samples_stereo,
                    modal.decoded.sample_rate,
                    modal.start_secs,
                    modal.end_secs,
                )
                .to_vec();
                self.audio.play_preview(Arc::new(sliced));
            }
        }
        if stop_preview_clicked {
            self.audio.stop_preview();
        }
        if cancel_clicked {
            self.audio.stop_preview();
            self.import_modal = None;
        }
        if save_clicked {
            self.save_modal_clip();
        }
    }

    fn render_wheel_overlay(&mut self, ctx: &egui::Context) {
        if !self.wheel_open {
            return;
        }

        let categories = derive_categories(&self.config.clips);
        let cat_label = self
            .wheel_category
            .clone()
            .unwrap_or_else(|| "All Clips".to_string());

        let filtered: Vec<_> = self
            .config
            .clips
            .iter()
            .filter(|c| match &self.wheel_category {
                None => true,
                Some(cat) if cat.eq_ignore_ascii_case(UNCATEGORIZED_CATEGORY) => {
                    is_uncategorized(c)
                }
                Some(cat) => c
                    .tags
                    .iter()
                    .any(|t| t.trim().eq_ignore_ascii_case(cat)),
            })
            .cloned()
            .collect();

        let total_pages = filtered.len().div_ceil(SLICES_PER_PAGE).max(1);
        if self.wheel_page >= total_pages {
            self.wheel_page = 0;
        }
        let start = self.wheel_page * SLICES_PER_PAGE;
        let end = (start + SLICES_PER_PAGE).min(filtered.len());
        let page_clips = &filtered[start..end];

        let vp_id = egui::ViewportId::from_hash_of("soundboard_wheel_overlay");
        let builder = egui::ViewportBuilder::default()
            .with_title("Ajaira FM Wheel")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_inner_size([WHEEL_SIZE, WHEEL_SIZE])
            .with_position(self.wheel_pos);

        let mut action = WheelAction::None;
        let mut hovered_idx = self.wheel_hovered_idx;
        let search_mode = self.wheel_search_mode;
        let all_clips = self.config.clips.clone();
        let mut search_query = self.wheel_search_query.clone();
        let mut search_selected = self.wheel_search_selected;
        let mut search_focus = self.wheel_search_focus;

        let pal = theme_palette(self.config.io.theme);

        ctx.show_viewport_immediate(vp_id, builder, |wheel_ctx, _class| {
            if wheel_ctx.input(|i| i.viewport().close_requested()) {
                action = WheelAction::Close;
                return;
            }
            style_overlay_window(
                "Ajaira FM Wheel",
                WHEEL_SIZE,
                wheel_ctx.pixels_per_point(),
                !search_mode,
                225,
            );
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(wheel_ctx, |ui| {
                    if search_mode {
                        action = draw_wheel_quick_search(
                            ui,
                            &all_clips,
                            &mut search_query,
                            &mut search_selected,
                            &mut search_focus,
                            &pal,
                        );
                    } else {
                        action = draw_radial_wheel(
                            ui,
                            page_clips,
                            &cat_label,
                            self.wheel_page,
                            total_pages,
                            &mut hovered_idx,
                            &pal,
                        );
                    }
                });
        });

        self.wheel_hovered_idx = hovered_idx;
        self.wheel_search_query = search_query;
        self.wheel_search_selected = search_selected;
        self.wheel_search_focus = search_focus;

        match action {
            WheelAction::None => {}
            WheelAction::PlayClip(id) => {
                self.toggle_play_stop(&id, false);
                self.wheel_open = false;
                self.wheel_search_mode = false;
                self.wheel_search_query.clear();
            }
            WheelAction::StopAll => {
                self.audio.stop_all();
                self.wheel_open = false;
                self.wheel_search_mode = false;
            }
            WheelAction::PrevPage => {
                self.wheel_page = if self.wheel_page == 0 {
                    total_pages - 1
                } else {
                    self.wheel_page - 1
                };
            }
            WheelAction::NextPage => {
                self.wheel_page = (self.wheel_page + 1) % total_pages;
            }
            WheelAction::NextCategory => {
                self.wheel_page = 0;
                if categories.is_empty() {
                    self.wheel_category = None;
                } else {
                    self.wheel_category = match &self.wheel_category {
                        None => Some(categories[0].clone()),
                        Some(curr) => {
                            let idx = categories
                                .iter()
                                .position(|c| c.eq_ignore_ascii_case(curr));
                            match idx {
                                Some(i) if i + 1 < categories.len() => {
                                    Some(categories[i + 1].clone())
                                }
                                _ => None,
                            }
                        }
                    };
                }
            }
            WheelAction::EnterSearch => {
                self.wheel_search_mode = true;
                self.wheel_search_query.clear();
                self.wheel_search_selected = 0;
                self.wheel_search_focus = true;
            }
            WheelAction::ExitSearch => {
                self.wheel_search_mode = false;
                self.wheel_search_query.clear();
            }
            WheelAction::Close => {
                self.wheel_open = false;
                self.wheel_search_mode = false;
                self.wheel_search_query.clear();
            }
        }
    }

    fn render_status_bar(&self, ctx: &egui::Context) {
        let active_count = self
            .audio
            .active_progress()
            .iter()
            .filter(|p| p.id != "__preview__")
            .count();
        let cat_count = derive_categories(&self.config.clips).len();

        let pal = theme_palette(self.config.io.theme);

        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .inner_margin(egui::Margin::symmetric(16, 4))
                    .stroke(Stroke::new(1.0, pal.border_idle)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} clips  •  {} categories  •  {} playing  •  Right-click or '...' to inspect",
                            self.config.clips.len(),
                            cat_count,
                            active_count
                        ))
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                    if let Some(ref msg) = self.status_message {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(msg).size(11.5).color(TEXT_PRIMARY));
                        });
                    }
                });
            });
    }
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

impl eframe::App for SoundboardApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));

        if self.hotkey_listener.take_triggered() {
            if self.wheel_open {
                self.wheel_open = false;
            } else {
                let (cx, cy) = cursor_pos_logical(ctx);
                self.wheel_pos = Pos2::new(
                    (cx - WHEEL_SIZE * 0.5).max(0.0),
                    (cy - WHEEL_SIZE * 0.5).max(0.0),
                );
                self.wheel_open = true;
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("soundboard_wheel_overlay"),
                    egui::ViewportCommand::Focus,
                );
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.wheel_open {
                self.wheel_open = false;
            } else if self.search_popup_open {
                self.search_popup_open = false;
            } else if self.import_modal.is_some() {
                self.audio.stop_preview();
                self.import_modal = None;
            } else if self.inspect_modal.is_some() {
                self.inspect_modal = None;
            } else {
                self.audio.stop_all();
            }
        }

        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            if let Some(ref path) = file.path {
                self.open_import_modal_from_path(path, None);
            }
        }

        self.render_top_bar(ctx);
        self.render_status_bar(ctx);
        self.render_io_panel(ctx);
        self.render_pad_grid(ctx);
        self.render_search_popup(ctx);
        self.render_inspect_modal(ctx);
        self.render_import_modal(ctx);
        self.render_wheel_overlay(ctx);

        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering_files {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(150));
            painter.rect_stroke(
                screen.shrink(16.0),
                CornerRadius::same(14),
                Stroke::new(2.5, COLOR_PRIMARY),
                StrokeKind::Inside,
            );
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop audio file to add & trim",
                egui::FontId::proportional(22.0),
                TEXT_PRIMARY,
            );
        }
    }
}
