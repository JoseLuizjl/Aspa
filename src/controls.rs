use super::icons::{self, Icon};
use eframe::egui::{self, epaint::text::TextWrapping, *};
pub fn font(size: f32, bold: bool) -> FontId {
    FontId::new(
        if size >= 25. { size * 0.95 } else { size * 0.9 },
        if bold {
            FontFamily::Name("Semibold".into())
        } else {
            FontFamily::Proportional
        },
    )
}
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let regular = FontFamily::Proportional;
    let strong = FontFamily::Name("Semibold".into());
    fonts
        .families
        .insert(strong.clone(), fonts.families[&regular].clone());
    #[cfg(windows)]
    let dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("Fonts");
    #[cfg(windows)]
    let files = ["segoeui.ttf", "seguisb.ttf"];
    #[cfg(target_os = "linux")]
    let dir = std::path::Path::new("/usr/share/fonts/truetype/dejavu");
    #[cfg(target_os = "linux")]
    let files = ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf"];
    for (family, file) in [regular, strong].into_iter().zip(files) {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .insert(0, file.into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    for mode in [Theme::Light, Theme::Dark] {
        let colors = crate::theme::palette(mode == Theme::Dark);
        let mut style = Style {
            visuals: if mode == Theme::Dark {
                Visuals::dark()
            } else {
                Visuals::light()
            },
            ..Default::default()
        };
        style.visuals.panel_fill = colors.page;
        style.visuals.window_fill = colors.surface;
        style.visuals.window_stroke = Stroke::new(1f32, colors.line);
        style.visuals.window_corner_radius = 14.into();
        style.visuals.override_text_color = Some(colors.ink);
        style.visuals.selection.bg_fill = colors.selection;
        style.visuals.selection.stroke = Stroke::new(1.5f32, colors.teal);
        style.visuals.widgets.hovered.weak_bg_fill = colors.tint;
        style.visuals.widgets.inactive.weak_bg_fill = colors.page;
        style.visuals.widgets.active.weak_bg_fill = colors.tint;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1f32, colors.line);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1f32, colors.teal);
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1f32, colors.teal);
        style.visuals.widgets.active.fg_stroke = Stroke::new(1f32, colors.teal);
        style.text_styles.insert(TextStyle::Body, font(16., false));
        style.text_styles.insert(TextStyle::Button, font(16., true));
        style
            .text_styles
            .insert(TextStyle::Heading, font(20., true));
        style.spacing.window_margin = 16.into();
        style.spacing.interact_size.y = 32.;
        style.spacing.button_padding = vec2(10., 6.);
        style.spacing.item_spacing = vec2(8., 6.);
        ctx.set_style_of(mode, style);
    }
}
pub fn area(origin: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(origin + vec2(x, y), vec2(w.max(1.), h))
}
pub fn card(ui: &Ui, r: Rect, radius: u8, fill: Color32, stroke: Color32) {
    ui.painter().rect(
        r,
        radius,
        fill,
        Stroke::new(1f32, stroke),
        StrokeKind::Inside,
    );
}
pub fn caption(ui: &Ui, at: Pos2, text: &str) {
    let colors = crate::theme::colors(ui);
    ui.painter().text(
        at,
        Align2::LEFT_CENTER,
        text,
        font(15., false),
        colors.muted,
    );
}
pub fn single(ui: &Ui, r: Rect, text: &str, f: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), f, color);
    job.wrap = TextWrapping {
        max_width: r.width(),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        r.left_center() - vec2(0., galley.size().y / 2.),
        galley,
        color,
    );
}
#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Soft,
    Outline,
    Quiet,
    Warn,
    Plain,
    Accent,
}
pub fn button(
    ui: &mut Ui,
    r: Rect,
    icon: Icon,
    label: &str,
    hint: &str,
    tone: Tone,
    enabled: bool,
) -> bool {
    let colors = crate::theme::colors(ui);
    use Tone::*;
    let enabled = enabled && ui.is_enabled();
    let resp = ui.interact(
        r,
        ui.make_persistent_id(hint),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, hint));
    let hover = enabled && resp.hovered();
    let (mut fill, mut color, mut border) = match tone {
        Primary => (colors.teal, colors.surface, colors.teal),
        Soft => (colors.tint, colors.teal, colors.tint),
        Outline => (colors.surface, colors.ink, colors.line),
        Quiet => (colors.page, colors.ink, colors.page),
        Warn => (colors.surface, colors.red, colors.line),
        Plain => (Color32::TRANSPARENT, colors.muted, Color32::TRANSPARENT),
        Accent => (colors.surface, colors.teal, colors.line),
    };
    if !enabled {
        if matches!(tone, Primary) {
            fill = colors.disabled;
            border = fill;
        } else {
            color = color.gamma_multiply(0.56);
            fill = fill.gamma_multiply(0.58);
            border = border.gamma_multiply(0.48);
        }
    } else if hover {
        fill = match tone {
            Primary => colors.pressed,
            Warn => colors.danger_bg,
            _ => colors.tint,
        };
        border = if matches!(tone, Warn) {
            colors.red
        } else {
            colors.teal
        };
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            11,
            Stroke::new(1.5f32, colors.green),
            StrokeKind::Outside,
        );
    }
    card(ui, r, 10, fill, border);
    let size = if matches!(tone, Plain) { 14.5 } else { 16. };
    let f = font(size, true);
    let width = ui
        .painter()
        .layout_no_wrap(label.into(), f.clone(), color)
        .size()
        .x;
    if label.is_empty() || width + 31. > r.width() {
        icons::draw(ui, r.center(), icon, color);
    } else {
        let left = r.center().x - (width + 27.) / 2.;
        icons::draw(ui, pos2(left + 10., r.center().y), icon, color);
        ui.painter().text(
            pos2(left + 27., r.center().y),
            Align2::LEFT_CENTER,
            label,
            f,
            color,
        );
    }
    let clicked = enabled && resp.clicked();
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(hint);
    } else {
        resp.on_hover_text(hint);
    }
    clicked
}
pub fn pick(ui: &mut Ui, r: Rect, label: &str, idx: &mut usize, items: &[&str], bold: bool) {
    let colors = crate::theme::colors(ui);
    let id = ui.make_persistent_id(label);
    let popup = id.with("menu");
    let response = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), label));
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let open = ui.memory(|m| m.is_popup_open(popup));
    let border = if open || response.has_focus() || response.hovered() {
        colors.teal
    } else if r.width() < 85. {
        colors.surface
    } else {
        colors.line
    };
    card(ui, r, 10, colors.surface, border);
    let value = items.get(*idx).copied().unwrap_or(label);
    single(
        ui,
        area(r.min, 12., 0., r.width() - 41., r.height()),
        value,
        font(16., bold),
        if items.get(*idx).is_some() {
            colors.ink
        } else {
            colors.muted
        },
    );
    icons::draw(
        ui,
        r.right_center() - vec2(17., 0.),
        Icon::Chevron,
        colors.muted,
    );
    let screen = ui.ctx().screen_rect();
    let above = r.bottom() + ((items.len() as f32) * 38. + 20.).min(245.) > screen.bottom()
        && r.center().y > screen.center().y;
    let side = if above {
        AboveOrBelow::Above
    } else {
        AboveOrBelow::Below
    };
    egui::popup::popup_above_or_below_widget(
        ui,
        popup,
        &response,
        side,
        PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            let w = (r.width() - 14.).max(64.).min(screen.width() - 30.);
            ui.set_width(w);
            ScrollArea::vertical().max_height(220.).show(ui, |ui| {
                if items.is_empty() {
                    ui.label(label);
                }
                ui.spacing_mut().item_spacing.y = 0.;
                for (i, &name) in items.iter().enumerate() {
                    let selected = i == *idx;
                    let width = ui.available_width();
                    let text = ui.painter().layout(
                        name.to_owned(),
                        font(15.5, selected),
                        colors.ink,
                        (width - 36.).max(24.),
                    );
                    let size = vec2(width, (text.size().y + 12.).max(38.));
                    let (row, item) = ui.allocate_exact_size(size, Sense::click());
                    item.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::SelectableLabel,
                            ui.is_enabled(),
                            selected,
                            name,
                        )
                    });
                    let hover = item.hovered() || item.has_focus();
                    let painter = ui.painter();
                    if selected || hover {
                        let fill = match (selected, hover) {
                            (true, true) => colors.selected_hover,
                            (true, false) => colors.selected,
                            _ => colors.tint,
                        };
                        painter.rect_filled(row.shrink2(vec2(0., 1.)), 6, fill);
                    }
                    if i > 0 {
                        painter.hline(
                            row.shrink(6.).x_range(),
                            row.top(),
                            Stroke::new(1f32, colors.line),
                        );
                    }
                    painter.galley(
                        row.left_center() + vec2(8., -text.size().y * 0.5),
                        text,
                        colors.ink,
                    );
                    if selected {
                        icons::draw(
                            ui,
                            row.right_center() - vec2(14., 0.),
                            Icon::Check,
                            colors.teal,
                        );
                    }
                    if item.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        *idx = i;
                        ui.memory_mut(|m| m.close_popup());
                        ui.ctx().request_repaint();
                    }
                }
            });
        },
    );
    if !open {
        response.on_hover_text(format!("{label}\n{value}"));
    }
}
pub fn slider(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    display: String,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
) {
    let colors = crate::theme::colors(ui);
    let (lo, hi) = (*range.start(), *range.end());
    let rail = r.shrink2(vec2(8., 0.));
    let resp = ui
        .interact(r, ui.make_persistent_id(name), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::slider(ui.is_enabled(), *value as f64, name));
    if let Some(p) = resp.interact_pointer_pos() {
        *value = egui::remap_clamp(p.x, rail.left()..=rail.right(), lo as f32..=hi as f32).round()
            as i32;
    }
    if resp.has_focus() {
        for (key, step) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                *value = (*value + step).clamp(lo, hi);
            }
        }
    }
    let track = r.center().y + 10.;
    let x = egui::remap_clamp(*value as f32, lo as f32..=hi as f32, rail.x_range());
    let p = ui.painter();
    caption(ui, r.min + vec2(0., 9.), name);
    p.text(
        r.right_top() + vec2(0., 9.),
        Align2::RIGHT_CENTER,
        display,
        font(14.5, true),
        colors.teal,
    );
    p.rect_filled(
        area(r.min, 0., track - r.top() - 2.4, r.width(), 4.8),
        3,
        colors.line,
    );
    p.rect_filled(
        area(r.min, 0., track - r.top() - 2.4, x - r.left(), 4.8),
        3,
        colors.green,
    );
    if resp.has_focus() || resp.hovered() {
        p.circle_filled(pos2(x, track), 11., colors.tint);
    }
    p.circle(
        pos2(x, track),
        7.,
        colors.surface,
        Stroke::new(2.8f32, colors.teal),
    );
}

pub fn copy_translation(ui: &mut Ui, r: Rect, text: &str, lang: usize) {
    let colors = crate::theme::colors(ui);
    let label = ["Copiar tradução", "Copy translation", "Скопировать перевод"][lang];
    let done = ["Copiado", "Copied", "Скопировано"][lang];
    let id = ui.make_persistent_id("translation-copy");
    let enabled = !text.is_empty() && ui.is_enabled();
    let response = ui.interact(
        r,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let now = ui.input(|i| i.time);
    let key = id.with("confirmation");
    let translation = Id::new(text);
    let mut confirmation = ui.data(|d| d.get_temp::<(Id, f64)>(key));
    if enabled && response.clicked() {
        ui.ctx().copy_text(text.to_owned());
        let receipt = (translation, now + 1.5);
        ui.data_mut(|d| d.insert_temp(key, receipt));
        confirmation = Some(receipt);
    }
    let copied = if let Some((source, until)) = confirmation {
        if enabled && source == translation && until > now {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(until - now));
            true
        } else {
            ui.data_mut(|d| d.remove::<(Id, f64)>(key));
            false
        }
    } else {
        false
    };
    let hint = if copied { done } else { label };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, hint));
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            10,
            Stroke::new(1.5f32, colors.green),
            StrokeKind::Outside,
        );
    }
    if copied {
        ui.painter().circle_filled(r.center(), 10., colors.teal);
        icons::draw(ui, r.center(), Icon::Check, colors.surface);
        ui.painter().text(
            r.left_center() - vec2(3., 0.),
            Align2::RIGHT_CENTER,
            done,
            font(15., true),
            colors.teal,
        );
    } else {
        let tint = if !enabled {
            colors.muted.gamma_multiply(0.55)
        } else if response.hovered() {
            colors.teal
        } else {
            colors.muted
        };
        icons::draw(ui, r.center(), Icon::Copy, tint);
    }
    if enabled {
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(hint);
    }
}

#[cfg(test)]
mod copy_tests {
    use super::*;

    #[test]
    fn copy_confirms_the_current_translation_and_expires() {
        let ctx = Context::default();
        setup(&ctx);
        let pos = pos2(204., 40.);
        let frame = |time, click: Option<bool>, text: &str| {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = click {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            } else {
                events.clear();
                events.push(Event::PointerGone);
            }
            let input = RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    copy_translation(ui, Rect::from_center_size(pos, vec2(32., 32.)), text, 0);
                });
            });
            let confirmation = output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.job.text=="Copiado"));
            let command = output
                .platform_output
                .commands
                .iter()
                .find_map(|cmd| match cmd {
                    OutputCommand::CopyText(value) => Some(value.clone()),
                    _ => None,
                });
            (confirmation, command)
        };
        frame(0., None, "");
        frame(0.1, Some(true), "");
        assert_eq!(frame(0.2, Some(false), ""), (false, None));
        assert_eq!(frame(0.25, None, "Olá"), (false, None));
        frame(0.3, Some(true), "Olá");
        assert_eq!(frame(0.4, Some(false), "Olá"), (true, Some("Olá".into())));
        assert_eq!(frame(1., None, "Olá"), (true, None));
        frame(1.1, Some(true), "Olá");
        assert_eq!(frame(1.2, Some(false), "Olá"), (true, Some("Olá".into())));
        assert_eq!(frame(2., None, "Olá"), (true, None));
        assert_eq!(frame(2.8, None, "Olá"), (false, None));
        frame(3., Some(true), "Olá");
        frame(3.1, Some(false), "Olá");
        assert_eq!(frame(3.2, None, "Hello"), (false, None));
    }
}

#[cfg(test)]
mod picker_tests {
    use super::*;

    #[test]
    fn one_click_near_the_divider_selects_and_closes_the_menu() {
        let ctx = Context::default();
        setup(&ctx);
        let mut selected = 0;
        let mut frame = |pos: Pos2, press: Option<bool>| {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = press {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let output = ctx.run(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        pick(
                            ui,
                            area(Pos2::ZERO, 20., 20., 180., 40.),
                            "To",
                            &mut selected,
                            &["Português", "English", "Русский"],
                            true,
                        );
                    });
                },
            );
            (selected, output.shapes)
        };
        let trigger = pos2(70., 40.);
        frame(trigger, None);
        frame(trigger, Some(true));
        frame(trigger, Some(false));
        frame(trigger, None);
        // Allow the popup fade-in to finish before checking its colors.
        for _ in 0..12 {
            frame(trigger, None);
        }
        let (_, shapes) = frame(trigger, None);
        let center = shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == "English" => {
                    Some(t.pos.y + t.galley.size().y / 2.)
                }
                _ => None,
            })
            .expect("visible second option");
        let dividers = shapes.iter().filter(|s| matches!(&s.shape, Shape::LineSegment {points, stroke} if stroke.color == crate::theme::LIGHT.line && points[0].y == points[1].y)).count();
        assert_eq!(dividers, 2);
        let target = pos2(181., center - 17.);
        let (_, hovered) = frame(target, None);
        frame(target, Some(true));
        assert_eq!(frame(target, Some(false)).0, 1);
        assert!(!ctx.memory(|m| m.any_popup_open()));
        assert!(hovered.iter().any(
            |s| matches!(&s.shape, Shape::Rect(r) if r.rect.contains(target) && r.fill == crate::theme::LIGHT.tint)
        ));
    }
}
