use super::icons::{self, Icon};
use eframe::egui::{self, epaint::text::TextWrapping, *};
pub const WHITE: Color32 = Color32::WHITE;
pub const PAGE: Color32 = Color32::from_rgb(243, 246, 247);
pub const INK: Color32 = Color32::from_rgb(22, 53, 69);
pub const MUTED: Color32 = Color32::from_rgb(78, 105, 119);
pub const TEAL: Color32 = Color32::from_rgb(0, 121, 104);
pub const GREEN: Color32 = Color32::from_rgb(0, 167, 138);
pub const LINE: Color32 = Color32::from_rgb(218, 229, 233);
pub const TINT: Color32 = Color32::from_rgb(220, 241, 236);
pub const RED: Color32 = Color32::from_rgb(198, 64, 62);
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
    let mut style = Style {
        visuals: Visuals::light(),
        ..Default::default()
    };
    style.visuals.panel_fill = PAGE;
    style.visuals.window_fill = WHITE;
    style.visuals.window_stroke = Stroke::new(1f32, LINE);
    style.visuals.window_corner_radius = 14.into();
    style.visuals.override_text_color = Some(INK);
    style.visuals.selection.bg_fill = Color32::from_rgb(177, 230, 219);
    style.visuals.selection.stroke = Stroke::new(1.5f32, TEAL);
    style.visuals.widgets.hovered.weak_bg_fill = TINT;
    style.visuals.widgets.inactive.weak_bg_fill = PAGE;
    style.visuals.widgets.active.weak_bg_fill = TINT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1f32, LINE);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1f32, TEAL);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1f32, TEAL);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1f32, TEAL);
    style.text_styles.insert(TextStyle::Body, font(16., false));
    style.text_styles.insert(TextStyle::Button, font(16., true));
    style
        .text_styles
        .insert(TextStyle::Heading, font(20., true));
    style.spacing.window_margin = 16.into();
    style.spacing.interact_size.y = 32.;
    style.spacing.button_padding = vec2(10., 6.);
    style.spacing.item_spacing = vec2(8., 6.);
    ctx.set_style(style);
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
    ui.painter()
        .text(at, Align2::LEFT_CENTER, text, font(15., false), MUTED);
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
        Primary => (TEAL, WHITE, TEAL),
        Soft => (TINT, TEAL, TINT),
        Outline => (WHITE, INK, LINE),
        Quiet => (PAGE, INK, PAGE),
        Warn => (WHITE, RED, LINE),
        Plain => (Color32::TRANSPARENT, MUTED, Color32::TRANSPARENT),
        Accent => (WHITE, TEAL, LINE),
    };
    if !enabled {
        if matches!(tone, Primary) {
            fill = Color32::from_rgb(123, 184, 175);
            border = fill;
        } else {
            color = color.gamma_multiply(0.56);
            fill = fill.gamma_multiply(0.58);
            border = border.gamma_multiply(0.48);
        }
    } else if hover {
        fill = match tone {
            Primary => Color32::from_rgb(0, 98, 86),
            Warn => Color32::from_rgb(255, 236, 234),
            _ => TINT,
        };
        border = if matches!(tone, Warn) { RED } else { TEAL };
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            11,
            Stroke::new(1.5f32, GREEN),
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
        TEAL
    } else if r.width() < 85. {
        WHITE
    } else {
        LINE
    };
    card(ui, r, 10, WHITE, border);
    let value = items.get(*idx).copied().unwrap_or(label);
    single(
        ui,
        area(r.min, 12., 0., r.width() - 41., r.height()),
        value,
        font(16., bold),
        if items.get(*idx).is_some() {
            INK
        } else {
            MUTED
        },
    );
    icons::draw(ui, r.right_center() - vec2(17., 0.), Icon::Chevron, MUTED);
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
        PopupCloseBehavior::CloseOnClick,
        |ui| {
            let w = (r.width() - 14.).max(55.).min(screen.width() - 30.);
            ui.set_width(w);
            ScrollArea::vertical().max_height(220.).show(ui, |ui| {
                if items.is_empty() {
                    ui.label(label);
                }
                for (i, &name) in items.iter().enumerate() {
                    let select = Button::new(RichText::new(name).font(font(15.5, i == *idx)))
                        .wrap()
                        .selected(i == *idx)
                        .frame(i == *idx);
                    if ui.add_sized([w, 32.], select).clicked() {
                        *idx = i;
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
        TEAL,
    );
    p.rect_filled(
        area(r.min, 0., track - r.top() - 2.4, r.width(), 4.8),
        3,
        LINE,
    );
    p.rect_filled(
        area(r.min, 0., track - r.top() - 2.4, x - r.left(), 4.8),
        3,
        GREEN,
    );
    if resp.has_focus() || resp.hovered() {
        p.circle_filled(pos2(x, track), 11., TINT);
    }
    p.circle(pos2(x, track), 7., WHITE, Stroke::new(2.8f32, TEAL));
}

pub fn copy_translation(ui: &mut Ui, r: Rect, text: &str, lang: usize) {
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
            Stroke::new(1.5f32, GREEN),
            StrokeKind::Outside,
        );
    }
    if copied {
        ui.painter().circle_filled(r.center(), 10., TEAL);
        icons::draw(ui, r.center(), Icon::Check, WHITE);
        ui.painter().text(
            r.left_center() - vec2(3., 0.),
            Align2::RIGHT_CENTER,
            done,
            font(15., true),
            TEAL,
        );
    } else {
        let tint = if !enabled {
            MUTED.gamma_multiply(0.55)
        } else if response.hovered() {
            TEAL
        } else {
            MUTED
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
