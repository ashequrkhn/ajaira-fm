use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use egui_phosphor::regular as icons;

use crate::models::{format_duration, ClipMetadata, ThemeOption, ACCENT_PALETTE};

pub const BG_WINDOW: Color32 = Color32::from_rgb(0x12, 0x13, 0x18);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x1B, 0x1D, 0x26);
pub const BG_SURFACE_HOVER: Color32 = Color32::from_rgb(0x22, 0x25, 0x31);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x16, 0x18, 0x20);
pub const BORDER_IDLE: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x3B);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF6);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x9C, 0xA3, 0xAF);
pub const COLOR_DANGER: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);
pub const COLOR_PRIMARY: Color32 = Color32::from_rgb(0x4F, 0x46, 0xE5);

pub const METER_SAFE: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const METER_WARM: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const METER_PEAK: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub bg_window: Color32,
    pub bg_panel: Color32,
    pub bg_surface: Color32,
    pub bg_surface_hover: Color32,
    pub border_idle: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub primary: Color32,
    pub primary_text: Color32,
    pub danger: Color32,
    pub pad_accents: [Color32; 3],
    pub wheel_backdrop: Color32,
    pub wheel_slice_fill: Color32,
    pub wheel_slice_empty: Color32,
    pub wheel_hub_fill: Color32,
    pub wheel_ring_stroke: Color32,
    pub segmented_meters: bool,
    pub dot_waveforms: bool,
    pub hardware_bevel: bool,
    pub uppercase_labels: bool,
    pub neon_glow: bool,
    pub on_air_badge: Option<(&'static str, Color32)>,
}

pub fn theme_palette(theme: ThemeOption) -> ThemePalette {
    match theme {
        ThemeOption::BroadcastMidnight => ThemePalette {
            bg_window: Color32::from_rgb(0x0D, 0x0F, 0x14),
            bg_panel: Color32::from_rgb(0x12, 0x15, 0x1C),
            bg_surface: Color32::from_rgb(0x17, 0x1A, 0x22),
            bg_surface_hover: Color32::from_rgb(0x1F, 0x24, 0x30),
            border_idle: Color32::from_rgb(0x28, 0x2E, 0x3D),
            text_primary: Color32::from_rgb(0xF3, 0xF4, 0xF6),
            text_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
            primary: Color32::from_rgb(0xF5, 0x9E, 0x0B),
            primary_text: Color32::from_rgb(0x11, 0x13, 0x18),
            danger: Color32::from_rgb(0xEF, 0x44, 0x44),
            pad_accents: [
                Color32::from_rgb(0xF5, 0x9E, 0x0B), // Warm Amber
                Color32::from_rgb(0x10, 0xB9, 0x81), // Studio Emerald
                Color32::from_rgb(0xEF, 0x44, 0x44), // Broadcast Red
            ],
            wheel_backdrop: Color32::from_rgba_unmultiplied(13, 15, 20, 225),
            wheel_slice_fill: Color32::from_rgba_unmultiplied(23, 26, 34, 240),
            wheel_slice_empty: Color32::from_rgba_unmultiplied(16, 18, 24, 165),
            wheel_hub_fill: Color32::from_rgba_unmultiplied(23, 26, 34, 245),
            wheel_ring_stroke: Color32::from_rgb(0xF5, 0x9E, 0x0B),
            segmented_meters: true,
            dot_waveforms: false,
            hardware_bevel: false,
            uppercase_labels: false,
            neon_glow: false,
            on_air_badge: Some(("ON AIR", Color32::from_rgb(0xEF, 0x44, 0x44))),
        },
        ThemeOption::TactileSynth => ThemePalette {
            bg_window: Color32::from_rgb(0x1C, 0x1C, 0x1F),
            bg_panel: Color32::from_rgb(0x16, 0x16, 0x19),
            bg_surface: Color32::from_rgb(0x25, 0x25, 0x2A),
            bg_surface_hover: Color32::from_rgb(0x2E, 0x2E, 0x35),
            border_idle: Color32::from_rgb(0x3A, 0x3A, 0x44),
            text_primary: Color32::from_rgb(0xF5, 0xF5, 0xF4),
            text_muted: Color32::from_rgb(0xA1, 0xA1, 0xAA),
            primary: Color32::from_rgb(0xFF, 0x55, 0x00),
            primary_text: Color32::WHITE,
            danger: Color32::from_rgb(0xE1, 0x1D, 0x48),
            pad_accents: [
                Color32::from_rgb(0xFF, 0x55, 0x00), // Safety Orange
                Color32::from_rgb(0x14, 0xB8, 0xA6), // Mint Teal
                Color32::from_rgb(0xD4, 0xD4, 0xD8), // Brushed Silver
            ],
            wheel_backdrop: Color32::from_rgba_unmultiplied(28, 28, 31, 230),
            wheel_slice_fill: Color32::from_rgba_unmultiplied(38, 38, 43, 240),
            wheel_slice_empty: Color32::from_rgba_unmultiplied(26, 26, 30, 175),
            wheel_hub_fill: Color32::from_rgba_unmultiplied(34, 34, 38, 248),
            wheel_ring_stroke: Color32::from_rgb(0xFF, 0x55, 0x00),
            segmented_meters: true,
            dot_waveforms: true,
            hardware_bevel: true,
            uppercase_labels: true,
            neon_glow: false,
            on_air_badge: Some(("OP-1", Color32::from_rgb(0x14, 0xB8, 0xA6))),
        },
        ThemeOption::NeonCyber => ThemePalette {
            bg_window: Color32::from_rgb(0x09, 0x0B, 0x12),
            bg_panel: Color32::from_rgb(0x0D, 0x10, 0x1B),
            bg_surface: Color32::from_rgb(0x13, 0x17, 0x26),
            bg_surface_hover: Color32::from_rgb(0x1B, 0x21, 0x36),
            border_idle: Color32::from_rgb(0x24, 0x30, 0x4D),
            text_primary: Color32::from_rgb(0xEC, 0xFE, 0xFF),
            text_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
            primary: Color32::from_rgb(0x22, 0xD3, 0xEE),
            primary_text: Color32::from_rgb(0x09, 0x0B, 0x12),
            danger: Color32::from_rgb(0xEC, 0x48, 0x99),
            pad_accents: [
                Color32::from_rgb(0x22, 0xD3, 0xEE), // Electric Cyan
                Color32::from_rgb(0xEC, 0x48, 0x99), // Hot Magenta
                Color32::from_rgb(0x8B, 0x5C, 0xF6), // Neon Violet
            ],
            wheel_backdrop: Color32::from_rgba_unmultiplied(9, 11, 18, 220),
            wheel_slice_fill: Color32::from_rgba_unmultiplied(19, 23, 38, 230),
            wheel_slice_empty: Color32::from_rgba_unmultiplied(12, 15, 26, 155),
            wheel_hub_fill: Color32::from_rgba_unmultiplied(15, 19, 32, 245),
            wheel_ring_stroke: Color32::from_rgb(0x22, 0xD3, 0xEE),
            segmented_meters: false,
            dot_waveforms: false,
            hardware_bevel: false,
            uppercase_labels: false,
            neon_glow: true,
            on_air_badge: Some(("CYBER FM", Color32::from_rgb(0xEC, 0x48, 0x99))),
        },
        ThemeOption::StudioDark => ThemePalette {
            bg_window: BG_WINDOW,
            bg_panel: BG_PANEL,
            bg_surface: BG_SURFACE,
            bg_surface_hover: BG_SURFACE_HOVER,
            border_idle: BORDER_IDLE,
            text_primary: TEXT_PRIMARY,
            text_muted: TEXT_MUTED,
            primary: COLOR_PRIMARY,
            primary_text: Color32::WHITE,
            danger: COLOR_DANGER,
            pad_accents: [
                Color32::from_rgb(0x4F, 0x46, 0xE5),
                Color32::from_rgb(0x38, 0xBD, 0xF8),
                Color32::from_rgb(0x10, 0xB9, 0x81),
            ],
            wheel_backdrop: Color32::from_rgba_unmultiplied(12, 13, 18, 215),
            wheel_slice_fill: Color32::from_rgba_unmultiplied(27, 29, 38, 230),
            wheel_slice_empty: Color32::from_rgba_unmultiplied(20, 22, 29, 150),
            wheel_hub_fill: Color32::from_rgba_unmultiplied(27, 29, 38, 240),
            wheel_ring_stroke: Color32::from_rgba_unmultiplied(79, 70, 229, 200),
            segmented_meters: false,
            dot_waveforms: false,
            hardware_bevel: false,
            uppercase_labels: false,
            neon_glow: false,
            on_air_badge: None,
        },
    }
}

pub fn pad_theme_accent(clip_color_index: usize, pal: &ThemePalette) -> Color32 {
    pal.pad_accents[clip_color_index % pal.pad_accents.len()]
}

pub fn accent_color(index: usize) -> Color32 {
    let (_, [r, g, b]) = ACCENT_PALETTE[index % ACCENT_PALETTE.len()];
    Color32::from_rgb(r, g, b)
}

/// Register Phosphor icon fonts alongside egui's default fonts.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

/// Apply the selected studio theme palette to egui.
pub fn apply_studio_theme(ctx: &egui::Context, theme: ThemeOption) {
    let p = theme_palette(theme);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = p.bg_window;
    visuals.window_fill = p.bg_surface;
    visuals.extreme_bg_color = Color32::from_rgb(0x0B, 0x0C, 0x10);
    visuals.faint_bg_color = p.bg_surface;

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_idle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.bg_surface_hover;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_idle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = p.bg_surface_hover.gamma_multiply(1.15);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.primary.gamma_multiply(0.7));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = p.primary;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.primary_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = p.primary.gamma_multiply(0.32);
    visuals.selection.stroke = Stroke::new(1.0, p.primary);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0, p.border_idle);

    ctx.set_visuals(visuals);
}

/// Draw one or more vertical `0` to `-100 dB` LED meters side-by-side with a dB scale ruler.
pub fn draw_vertical_db_meters(
    ui: &mut egui::Ui,
    channels: &[(&str, f32)],
    height: f32,
    pal: &ThemePalette,
) {
    let scale_w = 30.0;
    let total_w = ui.available_width();
    let count = channels.len().max(1);
    let col_area_w = (total_w - scale_w).max(40.0);
    let col_w = (col_area_w / count as f32).max(28.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Left dB scale ticks (0, -12, -24, -48, -100)
        let (scale_rect, _) =
            ui.allocate_exact_size(Vec2::new(scale_w, height), Sense::hover());
        let sp = ui.painter_at(scale_rect);
        let ticks = [
            (0.0f32, "0"),
            (-12.0, "-12"),
            (-24.0, "-24"),
            (-48.0, "-48"),
            (-100.0, "-100"),
        ];
        for (db_val, lbl) in ticks {
            let norm = (db_val + 100.0) / 100.0;
            let y = scale_rect.max.y - norm * scale_rect.height();
            sp.text(
                Pos2::new(scale_rect.max.x - 6.0, y),
                egui::Align2::RIGHT_CENTER,
                lbl,
                egui::FontId::monospace(9.0),
                pal.text_muted,
            );
            sp.line_segment(
                [Pos2::new(scale_rect.max.x - 4.0, y), Pos2::new(scale_rect.max.x - 1.0, y)],
                Stroke::new(1.0, pal.border_idle),
            );
        }

        // Meter columns
        for &(label, db) in channels {
            let clamped_db = db.clamp(-100.0, 0.0);
            let norm = ((clamped_db + 100.0) / 100.0).clamp(0.0, 1.0);

            ui.vertical(|ui| {
                ui.set_width(col_w);
                let bar_w = (col_w * 0.44).clamp(12.0, 22.0);
                let (col_rect, _) =
                    ui.allocate_exact_size(Vec2::new(col_w, height), Sense::hover());
                let bar_rect = Rect::from_center_size(
                    col_rect.center(),
                    Vec2::new(bar_w, height),
                );
                let painter = ui.painter_at(bar_rect);

                painter.rect_filled(
                    bar_rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(0x0B, 0x0C, 0x10),
                );
                painter.rect_stroke(
                    bar_rect,
                    CornerRadius::same(4),
                    Stroke::new(1.0, pal.border_idle),
                    StrokeKind::Inside,
                );

                let segments = 22usize;
                let inner = bar_rect.shrink(2.0);
                let seg_step = inner.height() / segments as f32;
                let seg_h = (seg_step - 1.6).max(2.0);
                let lit_count = (norm * segments as f32).round() as usize;

                for i in 0..segments {
                    let frac = (i + 1) as f32 / segments as f32;
                    let y_bottom = inner.max.y - i as f32 * seg_step;
                    let seg_rect = Rect::from_min_max(
                        Pos2::new(inner.min.x, y_bottom - seg_h),
                        Pos2::new(inner.max.x, y_bottom),
                    );
                    let base_col = if frac > 0.94 {
                        METER_PEAK
                    } else if frac > 0.84 {
                        METER_WARM
                    } else {
                        METER_SAFE
                    };
                    let col = if i < lit_count {
                        base_col
                    } else {
                        base_col.gamma_multiply(0.14)
                    };
                    painter.rect_filled(seg_rect, CornerRadius::same(1), col);
                }

                ui.add_space(3.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(label).size(10.5).strong().color(pal.text_primary));
                    let db_str = if clamped_db <= -99.5 {
                        "-100".to_string()
                    } else {
                        format!("{:.0}", clamped_db)
                    };
                    let db_col = if clamped_db > -3.0 {
                        METER_PEAK
                    } else if clamped_db > -12.0 {
                        METER_WARM
                    } else {
                        pal.text_muted
                    };
                    ui.label(RichText::new(format!("{} dB", db_str)).size(9.5).monospace().color(db_col));
                });
            });
        }
    });
}

/// Draw a horizontal `0` to `-100 dB` audio level meter (smooth or segmented LED style).
#[allow(dead_code)]
pub fn draw_db_meter(ui: &mut egui::Ui, label: &str, db: f32, pal: &ThemePalette) {
    let clamped_db = db.clamp(-100.0, 0.0);
    let norm = ((clamped_db + 100.0) / 100.0).clamp(0.0, 1.0);

    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(11.5).color(pal.text_muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = if clamped_db <= -99.5 {
                    "-100 dB".to_string()
                } else {
                    format!("{:.1} dB", clamped_db)
                };
                let text_color = if clamped_db > -3.0 {
                    METER_PEAK
                } else if clamped_db > -12.0 {
                    METER_WARM
                } else {
                    pal.text_muted
                };
                ui.label(RichText::new(text).size(11.0).monospace().color(text_color));
            });
        });

        let height = 10.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let painter = ui.painter_at(rect);

        painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(0x0B, 0x0C, 0x10));
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, pal.border_idle),
            StrokeKind::Inside,
        );

        if pal.segmented_meters {
            let segments = 24usize;
            let inner = rect.shrink(2.0);
            let seg_step = inner.width() / segments as f32;
            let seg_w = (seg_step - 1.5).max(2.0);
            let lit_count = (norm * segments as f32).round() as usize;

            for i in 0..segments {
                let frac = (i + 1) as f32 / segments as f32;
                let seg_rect = Rect::from_min_size(
                    Pos2::new(inner.min.x + i as f32 * seg_step, inner.min.y),
                    Vec2::new(seg_w, inner.height()),
                );
                let base_col = if frac > 0.94 {
                    METER_PEAK
                } else if frac > 0.84 {
                    METER_WARM
                } else {
                    METER_SAFE
                };
                let col = if i < lit_count {
                    base_col
                } else {
                    base_col.gamma_multiply(0.14)
                };
                painter.rect_filled(seg_rect, CornerRadius::same(1), col);
            }
        } else {
            let fill_w = (rect.width() - 2.0) * norm;
            if fill_w > 1.0 {
                let inner = Rect::from_min_size(
                    Pos2::new(rect.min.x + 1.0, rect.min.y + 1.0),
                    Vec2::new(fill_w, rect.height() - 2.0),
                );
                let warm_x = rect.min.x + 1.0 + (rect.width() - 2.0) * 0.88;
                let peak_x = rect.min.x + 1.0 + (rect.width() - 2.0) * 0.97;

                let green_rect = Rect::from_min_max(
                    inner.min,
                    Pos2::new(inner.max.x.min(warm_x), inner.max.y),
                );
                if green_rect.width() > 0.0 {
                    painter.rect_filled(green_rect, CornerRadius::same(3), METER_SAFE);
                }
                if inner.max.x > warm_x {
                    let amber_rect = Rect::from_min_max(
                        Pos2::new(warm_x, inner.min.y),
                        Pos2::new(inner.max.x.min(peak_x), inner.max.y),
                    );
                    if amber_rect.width() > 0.0 {
                        painter.rect_filled(amber_rect, CornerRadius::same(2), METER_WARM);
                    }
                }
                if inner.max.x > peak_x {
                    let red_rect = Rect::from_min_max(Pos2::new(peak_x, inner.min.y), inner.max);
                    if red_rect.width() > 0.0 {
                        painter.rect_filled(red_rect, CornerRadius::same(2), METER_PEAK);
                    }
                }
            }
        }
    });
}

pub enum PadAction {
    None,
    TogglePlayStop,
    Inspect,
    Delete,
}

/// Draw a single studio sound pad card.
pub fn draw_pad_card(
    ui: &mut egui::Ui,
    clip: &ClipMetadata,
    playback: Option<(f32, f32)>,
    card_width: f32,
    pal: &ThemePalette,
) -> PadAction {
    let mut action = PadAction::None;
    let card_height = 148.0;
    let accent = pad_theme_accent(clip.color_index, pal);
    let is_playing = playback.is_some();
    let progress = playback
        .map(|(elapsed, total)| {
            if total > 0.0 {
                (elapsed / total).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .unwrap_or(0.0);

    let (rect, response) = ui.allocate_exact_size(Vec2::new(card_width, card_height), Sense::click());
    let hovered = response.hovered();

    let bg = if hovered {
        pal.bg_surface_hover
    } else {
        pal.bg_surface
    };
    let border = if is_playing {
        Stroke::new(1.75, accent)
    } else if hovered {
        Stroke::new(1.0, pal.primary.gamma_multiply(0.55))
    } else {
        Stroke::new(1.0, pal.border_idle)
    };

    let painter = ui.painter();

    if is_playing {
        let glow_rect = rect.expand(2.0);
        painter.rect_stroke(
            glow_rect,
            CornerRadius::same(14),
            Stroke::new(3.0, accent.gamma_multiply(0.28)),
            StrokeKind::Outside,
        );
    }

    painter.rect_filled(rect, CornerRadius::same(12), bg);
    painter.rect_stroke(rect, CornerRadius::same(12), border, StrokeKind::Inside);

    if pal.hardware_bevel {
        // Tactile recessed hardware inner bevel
        let inner_bevel = rect.shrink(2.0);
        painter.rect_stroke(
            inner_bevel,
            CornerRadius::same(10),
            Stroke::new(1.0, Color32::from_black_alpha(70)),
            StrokeKind::Inside,
        );
        painter.line_segment(
            [
                Pos2::new(rect.min.x + 12.0, rect.max.y - 2.0),
                Pos2::new(rect.max.x - 12.0, rect.max.y - 2.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(18)),
        );
    }

    // Top accent bar (thicker & subtle on hardware theme, sleek strip on others)
    let bar_h = if pal.hardware_bevel { 3.0 } else { 4.0 };
    let bar_col = if is_playing { accent } else { accent.gamma_multiply(0.85) };
    let accent_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 1.0, rect.min.y + 1.0),
        Vec2::new(rect.width() - 2.0, bar_h),
    );
    painter.rect_filled(
        accent_rect,
        CornerRadius {
            nw: 11,
            ne: 11,
            sw: 0,
            se: 0,
        },
        bar_col,
    );

    // Inspect button in top-right, left of Delete
    let inspect_rect = Rect::from_min_size(
        Pos2::new(rect.max.x - 58.0, rect.min.y + 12.0),
        Vec2::splat(22.0),
    );
    let inspect_resp = ui
        .interact(inspect_rect, ui.id().with(("insp", &clip.id)), Sense::click())
        .on_hover_text("Inspect clip (rename, tags, replace audio)");
    let inspect_color = if inspect_resp.hovered() {
        pal.text_primary
    } else {
        pal.text_muted.gamma_multiply(0.8)
    };
    if inspect_resp.hovered() {
        painter.rect_filled(inspect_rect, CornerRadius::same(6), Color32::from_white_alpha(20));
    }
    painter.text(
        inspect_rect.center(),
        egui::Align2::CENTER_CENTER,
        icons::DOTS_THREE,
        egui::FontId::proportional(15.0),
        inspect_color,
    );

    // Delete button in top-right
    let del_rect = Rect::from_min_size(Pos2::new(rect.max.x - 32.0, rect.min.y + 12.0), Vec2::splat(22.0));
    let del_resp = ui
        .interact(del_rect, ui.id().with(("del", &clip.id)), Sense::click())
        .on_hover_text("Delete clip");
    let del_color = if del_resp.hovered() {
        pal.danger
    } else {
        pal.text_muted.gamma_multiply(0.75)
    };
    if del_resp.hovered() {
        painter.rect_filled(del_rect, CornerRadius::same(6), pal.danger.gamma_multiply(0.16));
    }
    painter.text(
        del_rect.center(),
        egui::Align2::CENTER_CENTER,
        icons::TRASH,
        egui::FontId::proportional(14.0),
        del_color,
    );

    if del_resp.clicked() {
        action = PadAction::Delete;
    } else if inspect_resp.clicked() || response.secondary_clicked() {
        action = PadAction::Inspect;
    } else if response.clicked() {
        action = PadAction::TogglePlayStop;
    }

    // Clip Title & Duration
    let title_pos = Pos2::new(rect.min.x + 14.0, rect.min.y + 16.0);
    let max_title_w = rect.width() - 80.0;
    let display_title = if pal.uppercase_labels {
        clip.name.to_uppercase()
    } else {
        clip.name.clone()
    };
    let galley = painter.layout(
        display_title,
        if pal.uppercase_labels {
            egui::FontId::monospace(13.5)
        } else {
            egui::FontId::proportional(15.0)
        },
        pal.text_primary,
        max_title_w,
    );
    painter.galley(title_pos, galley, pal.text_primary);

    painter.text(
        Pos2::new(rect.min.x + 14.0, rect.min.y + 39.0),
        egui::Align2::LEFT_TOP,
        format_duration(clip.duration_secs, false),
        egui::FontId::monospace(11.5),
        pal.text_muted,
    );

    // Play / Stop icon button
    let btn_rect = Rect::from_min_size(Pos2::new(rect.min.x + 14.0, rect.min.y + 68.0), Vec2::splat(34.0));
    let btn_fill = if is_playing {
        accent.gamma_multiply(0.22)
    } else {
        pal.bg_surface_hover
    };
    painter.rect_filled(btn_rect, CornerRadius::same(8), btn_fill);
    if is_playing {
        painter.rect_stroke(btn_rect, CornerRadius::same(8), Stroke::new(1.2, accent), StrokeKind::Inside);
        let sq = Rect::from_center_size(btn_rect.center(), Vec2::splat(11.0));
        painter.rect_filled(sq, CornerRadius::same(2), accent);
    } else {
        let c = btn_rect.center();
        let pts = vec![
            Pos2::new(c.x - 4.0, c.y - 6.0),
            Pos2::new(c.x - 4.0, c.y + 6.0),
            Pos2::new(c.x + 6.0, c.y),
        ];
        painter.add(egui::Shape::convex_polygon(pts, pal.text_primary, Stroke::NONE));
    }

    // Waveform preview (smooth bars or hardware dot-matrix)
    let wave_rect = Rect::from_min_max(
        Pos2::new(btn_rect.max.x + 12.0, rect.min.y + 66.0),
        Pos2::new(rect.max.x - 14.0, rect.min.y + 104.0),
    );
    let bars = &clip.waveform_peaks;
    if !bars.is_empty() && wave_rect.width() > 10.0 {
        let step = wave_rect.width() / bars.len() as f32;
        let bar_w = (step * 0.58).max(1.5);
        let mid_y = wave_rect.center().y;
        let max_half_h = wave_rect.height() * 0.46;

        for (i, &peak) in bars.iter().enumerate() {
            if pal.dot_waveforms && i % 2 == 1 {
                continue;
            }
            let x = wave_rect.min.x + i as f32 * step + step * 0.5;
            let bar_frac = i as f32 / bars.len() as f32;
            let half_h = (peak * max_half_h).max(2.0);
            let col = if is_playing && bar_frac <= progress {
                accent
            } else if is_playing {
                accent.gamma_multiply(0.35)
            } else {
                pal.text_muted.gamma_multiply(0.45)
            };

            if pal.dot_waveforms {
                let dots = ((half_h * 2.0) / 5.0).round().max(1.0) as i32;
                for d in 0..dots {
                    let y_off = (d as f32 - (dots - 1) as f32 * 0.5) * 4.5;
                    painter.circle_filled(Pos2::new(x, mid_y + y_off), 1.6, col);
                }
            } else {
                let bar_rect = Rect::from_center_size(
                    Pos2::new(x, mid_y),
                    Vec2::new(bar_w, half_h * 2.0),
                );
                painter.rect_filled(bar_rect, CornerRadius::same(1), col);
            }
        }
    }

    // Bottom progress bar when playing, or compact tag pills when idle
    if let Some((elapsed, total)) = playback {
        let prog_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + 14.0, rect.max.y - 18.0),
            Pos2::new(rect.max.x - 74.0, rect.max.y - 12.0),
        );
        painter.rect_filled(prog_rect, CornerRadius::same(3), Color32::from_rgb(0x10, 0x11, 0x16));
        let fill_w = prog_rect.width() * progress;
        if fill_w > 1.0 {
            let fill_rect = Rect::from_min_size(prog_rect.min, Vec2::new(fill_w, prog_rect.height()));
            painter.rect_filled(fill_rect, CornerRadius::same(3), accent);
        }
        let time_str = format!(
            "{} / {}",
            format_duration(elapsed, false),
            format_duration(total, false)
        );
        painter.text(
            Pos2::new(rect.max.x - 14.0, rect.max.y - 15.0),
            egui::Align2::RIGHT_CENTER,
            time_str,
            egui::FontId::monospace(10.5),
            pal.text_muted,
        );
    } else if !clip.tags.is_empty() {
        let mut x = rect.min.x + 14.0;
        let max_x = rect.max.x - 14.0;
        let y = rect.max.y - 24.0;
        for (idx, tag) in clip.tags.iter().enumerate() {
            let label_text = if idx == 2 && clip.tags.len() > 3 {
                format!("+{}", clip.tags.len() - 2)
            } else if idx >= 3 {
                break;
            } else {
                tag.clone()
            };
            let galley = painter.layout_no_wrap(
                label_text,
                egui::FontId::proportional(10.0),
                pal.text_muted,
            );
            let pill_w = galley.size().x + 12.0;
            if x + pill_w > max_x {
                break;
            }
            let pill_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(pill_w, 16.0));
            painter.rect_filled(pill_rect, CornerRadius::same(4), pal.bg_surface_hover);
            painter.galley(Pos2::new(x + 6.0, y + 2.0), galley, pal.text_muted);
            x += pill_w + 5.0;
        }
    }

    action
}
