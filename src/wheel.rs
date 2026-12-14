use std::f32::consts::{PI, TAU};

use eframe::egui::{self, Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};
use egui_phosphor::regular as icons;

use crate::models::ClipMetadata;
use crate::ui::{pad_theme_accent, ThemePalette};

pub const WHEEL_SIZE: f32 = 450.0;
pub const SLICES_PER_PAGE: usize = 8;

pub enum WheelAction {
    None,
    PlayClip(String),
    StopAll,
    PrevPage,
    NextPage,
    NextCategory,
    EnterSearch,
    ExitSearch,
    Close,
}

/// Draw the 8-slice radial sound wheel inside the transparent overlay viewport.
pub fn draw_radial_wheel(
    ui: &mut egui::Ui,
    clips: &[ClipMetadata],
    category_label: &str,
    page: usize,
    total_pages: usize,
    hovered_idx: &mut Option<usize>,
    pal: &ThemePalette,
) -> WheelAction {
    let mut action = WheelAction::None;
    let rect = ui.available_rect_before_wrap();
    let center = rect.center();
    let outer_r = (rect.width().min(rect.height()) * 0.5) - 6.0;
    let dial_inner_r = outer_r - 16.0;
    let wedge_outer_r = dial_inner_r - 4.0;
    let inner_r = 66.0f32;

    // Handle keyboard shortcuts inside the wheel viewport
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return WheelAction::Close;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Q)) {
        return WheelAction::EnterSearch;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::A)) {
        return WheelAction::PrevPage;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::D)) {
        return WheelAction::NextPage;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Tab) || i.key_pressed(egui::Key::ArrowDown)) {
        return WheelAction::NextCategory;
    }

    let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
    if scroll_y > 8.0 {
        return WheelAction::PrevPage;
    } else if scroll_y < -8.0 {
        return WheelAction::NextPage;
    }

    let num_keys = [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
        egui::Key::Num6,
        egui::Key::Num7,
        egui::Key::Num8,
    ];
    for (idx, key) in num_keys.iter().enumerate() {
        if ctx.input(|i| i.key_pressed(*key)) {
            if let Some(c) = clips.get(idx) {
                return WheelAction::PlayClip(c.id.clone());
            }
        }
    }

    let resp = ui.allocate_rect(rect, Sense::click());
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());

    // Determine hovered slice from pointer angle & distance
    let mut active_slice: Option<usize> = None;
    let mut hovering_hub = false;
    if let Some(pos) = pointer_pos {
        let delta = pos - center;
        let dist = delta.length();
        if dist <= inner_r {
            hovering_hub = true;
        } else if dist <= outer_r + 12.0 && !clips.is_empty() {
            // Angle starting at top (-PI/2) going clockwise
            let mut angle = delta.y.atan2(delta.x) + PI * 0.5;
            if angle < 0.0 {
                angle += TAU;
            }
            let sector = ((angle / TAU) * SLICES_PER_PAGE as f32).floor() as usize;
            let idx = sector.min(SLICES_PER_PAGE - 1);
            if idx < clips.len() {
                active_slice = Some(idx);
            }
        }
    }
    *hovered_idx = active_slice;

    let painter = ui.painter();

    // Multi-pass outer dial chassis + fine precision tick marks
    painter.circle_filled(center, outer_r + 4.0, pal.wheel_backdrop);

    if pal.neon_glow {
        let cyan = pal.primary;
        let magenta = pal.danger;
        // Outer cyan neon bloom + crisp double ring
        painter.circle_stroke(center, outer_r - 1.0, Stroke::new(10.0, cyan.gamma_multiply(0.16)));
        painter.circle_stroke(center, outer_r - 1.0, Stroke::new(4.5, cyan.gamma_multiply(0.38)));
        painter.circle_stroke(center, outer_r - 1.0, Stroke::new(2.0, cyan));
        // Inner magenta neon accent ring
        painter.circle_stroke(center, dial_inner_r + 2.0, Stroke::new(5.0, magenta.gamma_multiply(0.22)));
        painter.circle_stroke(center, dial_inner_r + 2.0, Stroke::new(1.5, magenta.gamma_multiply(0.85)));
    } else {
        painter.circle_stroke(
            center,
            outer_r + 3.0,
            Stroke::new(2.0, Color32::from_black_alpha(140)),
        );
        painter.circle_stroke(
            center,
            outer_r + 1.0,
            Stroke::new(1.0, Color32::from_white_alpha(20)),
        );
        painter.circle_stroke(
            center,
            dial_inner_r,
            Stroke::new(1.0, pal.border_idle.gamma_multiply(0.8)),
        );
    }

    // 72 fine radial dial ticks around the outer bezel
    for t in 0..72 {
        let a = -PI * 0.5 + (t as f32 / 72.0) * TAU;
        let is_major = t % 9 == 0;
        let r0 = if is_major { dial_inner_r + 2.0 } else { dial_inner_r + 5.0 };
        let r1 = outer_r - 6.0;
        let tick_col = if is_major {
            pal.text_muted.gamma_multiply(0.45)
        } else {
            pal.text_muted.gamma_multiply(0.22)
        };
        painter.line_segment(
            [
                Pos2::new(center.x + a.cos() * r0, center.y + a.sin() * r0),
                Pos2::new(center.x + a.cos() * r1, center.y + a.sin() * r1),
            ],
            Stroke::new(1.0, tick_col),
        );
    }

    let step = TAU / SLICES_PER_PAGE as f32;
    let gap = 0.028f32;

    for i in 0..SLICES_PER_PAGE {
        let start_a = -PI * 0.5 + i as f32 * step + gap;
        let end_a = -PI * 0.5 + (i + 1) as f32 * step - gap;
        let mid_a = (start_a + end_a) * 0.5;

        let clip = clips.get(i);
        let is_hovered = active_slice == Some(i) && clip.is_some();
        let accent = if is_hovered {
            pal.primary
        } else {
            clip.map(|c| pad_theme_accent(c.color_index, pal))
                .unwrap_or(pal.border_idle)
        };

        let base_fill = if is_hovered {
            Color32::from_rgba_unmultiplied(pal.primary.r(), pal.primary.g(), pal.primary.b(), 70)
        } else if clip.is_some() {
            pal.wheel_slice_fill
        } else {
            pal.wheel_slice_empty
        };

        let pts_full = wedge_points(center, inner_r + 5.0, wedge_outer_r, start_a, end_a, 14);
        painter.add(egui::Shape::convex_polygon(
            pts_full.clone(),
            base_fill,
            Stroke::NONE,
        ));

        let stroke_col = if is_hovered {
            pal.primary
        } else if pal.neon_glow && clip.is_some() {
            pal.primary.gamma_multiply(0.45)
        } else if clip.is_some() {
            pal.border_idle
        } else {
            pal.border_idle.gamma_multiply(0.55)
        };
        let stroke_w = if is_hovered { 2.0 } else { 1.0 };
        for w in pts_full.windows(2) {
            painter.line_segment([w[0], w[1]], Stroke::new(stroke_w, stroke_col));
        }
        if let (Some(first), Some(last)) = (pts_full.first(), pts_full.last()) {
            painter.line_segment([*last, *first], Stroke::new(stroke_w, stroke_col));
        }

        // Outer dial colored arc with soft bloom
        if clip.is_some() && !pal.neon_glow {
            let arc_pts = arc_points(center, outer_r - 2.0, start_a + 0.02, end_a - 0.02, 14);
            for w in arc_pts.windows(2) {
                painter.line_segment(
                    [w[0], w[1]],
                    Stroke::new(if is_hovered { 8.0 } else { 5.5 }, accent.gamma_multiply(0.25)),
                );
            }
            for w in arc_pts.windows(2) {
                painter.line_segment(
                    [w[0], w[1]],
                    Stroke::new(if is_hovered { 3.5 } else { 2.5 }, accent),
                );
            }
        }

        // Label inside slice
        if let Some(c) = clip {
            let label_r = (inner_r + wedge_outer_r) * 0.51;
            let label_pos = Pos2::new(
                center.x + mid_a.cos() * label_r,
                center.y + mid_a.sin() * label_r,
            );
            let short_name = truncate_label(&c.name, 13);
            let display = if pal.uppercase_labels {
                short_name.to_uppercase()
            } else {
                short_name
            };
            if pal.neon_glow {
                let slice_icon = match i % 4 {
                    0 => icons::SPEAKER_HIGH,
                    1 => icons::WAVEFORM,
                    2 => icons::MUSIC_NOTE,
                    _ => icons::LIGHTNING,
                };
                painter.text(
                    Pos2::new(label_pos.x, label_pos.y - 16.0),
                    egui::Align2::CENTER_CENTER,
                    slice_icon,
                    egui::FontId::proportional(16.0),
                    if is_hovered { pal.danger } else { pal.primary },
                );
                painter.text(
                    Pos2::new(label_pos.x, label_pos.y + 2.0),
                    egui::Align2::CENTER_CENTER,
                    display,
                    egui::FontId::proportional(12.0),
                    if is_hovered { Color32::WHITE } else { pal.text_primary },
                );
                painter.text(
                    Pos2::new(label_pos.x, label_pos.y + 17.0),
                    egui::Align2::CENTER_CENTER,
                    format!("[{}]", i + 1),
                    egui::FontId::monospace(10.0),
                    if is_hovered { pal.primary } else { pal.text_muted },
                );
            } else {
                painter.text(
                    Pos2::new(label_pos.x, label_pos.y - 6.0),
                    egui::Align2::CENTER_CENTER,
                    display,
                    if pal.uppercase_labels {
                        egui::FontId::monospace(11.0)
                    } else {
                        egui::FontId::proportional(12.0)
                    },
                    if is_hovered { Color32::WHITE } else { pal.text_primary },
                );
                painter.text(
                    Pos2::new(label_pos.x, label_pos.y + 10.0),
                    egui::Align2::CENTER_CENTER,
                    format!("[{}]", i + 1),
                    egui::FontId::monospace(10.0),
                    if is_hovered { accent } else { pal.text_muted },
                );
            }
        }
    }

    // Center hub with multi-ring bezel (glowing neon double ring in NeonCyber)
    let hub_fill = if hovering_hub {
        pal.bg_surface_hover
    } else {
        pal.wheel_hub_fill
    };
    if pal.neon_glow {
        painter.circle_stroke(center, inner_r + 2.0, Stroke::new(8.0, pal.primary.gamma_multiply(0.2)));
    } else {
        painter.circle_stroke(
            center,
            inner_r + 3.0,
            Stroke::new(3.0, Color32::from_black_alpha(110)),
        );
    }
    painter.circle_filled(center, inner_r, hub_fill);
    painter.circle_stroke(
        center,
        inner_r,
        Stroke::new(
            2.0,
            if hovering_hub {
                pal.danger
            } else {
                pal.wheel_ring_stroke
            },
        ),
    );
    painter.circle_stroke(
        center,
        inner_r - 4.0,
        Stroke::new(
            1.0,
            if pal.neon_glow {
                pal.primary.gamma_multiply(0.55)
            } else {
                Color32::from_white_alpha(18)
            },
        ),
    );

    if let Some(idx) = active_slice {
        if let Some(c) = clips.get(idx) {
            painter.text(
                Pos2::new(center.x, center.y - 8.0),
                egui::Align2::CENTER_CENTER,
                truncate_label(&c.name, 16),
                egui::FontId::proportional(13.0),
                Color32::WHITE,
            );
            painter.text(
                Pos2::new(center.x, center.y + 12.0),
                egui::Align2::CENTER_CENTER,
                "Click to Play",
                egui::FontId::proportional(10.5),
                pal.primary,
            );
        }
    } else if hovering_hub {
        painter.text(
            Pos2::new(center.x, center.y - 4.0),
            egui::Align2::CENTER_CENTER,
            "Stop All",
            egui::FontId::proportional(13.0),
            pal.danger,
        );
        painter.text(
            Pos2::new(center.x, center.y + 14.0),
            egui::Align2::CENTER_CENTER,
            "Click to silence",
            egui::FontId::proportional(10.0),
            pal.text_muted,
        );
    } else {
        if pal.neon_glow {
            painter.text(
                Pos2::new(center.x, center.y - 12.0),
                egui::Align2::CENTER_CENTER,
                "AJAIRA FM",
                egui::FontId::proportional(14.0),
                pal.primary,
            );
        } else if let Some((badge, col)) = pal.on_air_badge {
            let label = format!("{} • {}", badge, truncate_label(category_label, 10));
            let galley = painter.layout_no_wrap(
                label,
                egui::FontId::proportional(10.5),
                pal.text_primary,
            );
            let total_w = galley.size().x + 10.0;
            let start_x = center.x - total_w * 0.5;
            painter.circle_filled(Pos2::new(start_x + 3.0, center.y - 11.0), 3.0, col);
            painter.galley(
                Pos2::new(start_x + 10.0, center.y - 17.5),
                galley,
                pal.text_primary,
            );
        } else {
            painter.text(
                Pos2::new(center.x, center.y - 12.0),
                egui::Align2::CENTER_CENTER,
                truncate_label(category_label, 14),
                egui::FontId::proportional(12.0),
                pal.text_primary,
            );
        }
        painter.text(
            Pos2::new(center.x, center.y + 8.0),
            egui::Align2::CENTER_CENTER,
            format!("Page {}/{}", page + 1, total_pages.max(1)),
            egui::FontId::monospace(10.5),
            pal.text_muted,
        );
    }

    if resp.clicked() {
        if hovering_hub {
            action = WheelAction::StopAll;
        } else if let Some(idx) = active_slice {
            if let Some(c) = clips.get(idx) {
                action = WheelAction::PlayClip(c.id.clone());
            }
        } else {
            action = WheelAction::Close;
        }
    } else if resp.secondary_clicked() {
        action = WheelAction::Close;
    }

    action
}

/// Draw the Quick Search panel inside the wheel overlay (`Q` to open, `Enter` to play, `Esc` back to wheel).
pub fn draw_wheel_quick_search(
    ui: &mut egui::Ui,
    all_clips: &[ClipMetadata],
    query: &mut String,
    selected_idx: &mut usize,
    focus_input: &mut bool,
    pal: &ThemePalette,
) -> WheelAction {
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return WheelAction::ExitSearch;
    }

    let q = query.trim().to_lowercase();
    let matches: Vec<&ClipMetadata> = all_clips
        .iter()
        .filter(|c| {
            q.is_empty()
                || c.name.to_lowercase().contains(&q)
                || c.tags.iter().any(|t| t.to_lowercase().contains(&q))
        })
        .take(8)
        .collect();

    if !matches.is_empty() {
        if *selected_idx >= matches.len() {
            *selected_idx = 0;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            *selected_idx = (*selected_idx + 1) % matches.len();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            *selected_idx = if *selected_idx == 0 {
                matches.len() - 1
            } else {
                *selected_idx - 1
            };
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            return WheelAction::PlayClip(matches[*selected_idx].id.clone());
        }
    } else {
        *selected_idx = 0;
    }

    let mut action = WheelAction::None;
    let rect = ui.available_rect_before_wrap();
    let panel_rect = egui::Rect::from_center_size(rect.center(), Vec2::new(340.0, 320.0));

    ui.scope_builder(egui::UiBuilder::new().max_rect(panel_rect), |ui| {
        egui::Frame::new()
            .fill(pal.wheel_hub_fill)
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.5, pal.primary))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Quick Search")
                            .size(13.5)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Esc: Wheel  •  Enter: Play")
                                .size(10.5)
                                .color(pal.text_muted),
                        );
                    });
                });
                ui.add_space(8.0);

                let resp = ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Type clip name or tag...")
                        .desired_width(ui.available_width()),
                );
                if *focus_input {
                    resp.request_focus();
                    *focus_input = false;
                }
                if resp.changed() {
                    *selected_idx = 0;
                }

                ui.add_space(8.0);
                if matches.is_empty() {
                    ui.label(RichText::new("No matching clips").size(12.0).color(pal.text_muted));
                } else {
                    for (idx, clip) in matches.iter().enumerate() {
                        let is_sel = idx == *selected_idx;
                        let accent = pad_theme_accent(clip.color_index, pal);
                        let row_fill = if is_sel {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let row_resp = egui::Frame::new()
                            .fill(row_fill)
                            .corner_radius(CornerRadius::same(6))
                            .stroke(if is_sel {
                                Stroke::new(1.0, accent)
                            } else {
                                Stroke::NONE
                            })
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&clip.name)
                                            .size(12.5)
                                            .color(if is_sel { Color32::WHITE } else { pal.text_primary }),
                                    );
                                    if let Some(first_tag) = clip.tags.first() {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(first_tag)
                                                        .size(10.5)
                                                        .color(if is_sel { accent } else { pal.text_muted }),
                                                );
                                            },
                                        );
                                    }
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if row_resp.clicked() {
                            action = WheelAction::PlayClip(clip.id.clone());
                        }
                    }
                }
            });
    });

    action
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", collected.trim_end())
    } else {
        collected
    }
}

fn arc_points(center: Pos2, radius: f32, start_a: f32, end_a: f32, segments: usize) -> Vec<Pos2> {
    let mut pts = Vec::with_capacity(segments + 1);
    for s in 0..=segments {
        let t = s as f32 / segments as f32;
        let a = start_a + (end_a - start_a) * t;
        pts.push(Pos2::new(
            center.x + a.cos() * radius,
            center.y + a.sin() * radius,
        ));
    }
    pts
}

fn wedge_points(
    center: Pos2,
    r_in: f32,
    r_out: f32,
    start_a: f32,
    end_a: f32,
    segments: usize,
) -> Vec<Pos2> {
    let mut pts = Vec::with_capacity((segments + 1) * 2);
    for s in 0..=segments {
        let t = s as f32 / segments as f32;
        let a = start_a + (end_a - start_a) * t;
        pts.push(Pos2::new(
            center.x + a.cos() * r_out,
            center.y + a.sin() * r_out,
        ));
    }
    for s in (0..=segments).rev() {
        let t = s as f32 / segments as f32;
        let a = start_a + (end_a - start_a) * t;
        pts.push(Pos2::new(
            center.x + a.cos() * r_in,
            center.y + a.sin() * r_in,
        ));
    }
    pts
}
