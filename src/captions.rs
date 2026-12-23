use crate::{
    App, LANGS,
    controls::{self, Tone, area, button, card, font},
    icons::{self, Icon},
};
use aspa::{
    capture::{SOURCES, Source},
    pipeline::Mode,
};
use eframe::egui::{
    self, Align2, Color32, Context, Pos2, Rect, RichText, Stroke, Ui, UiBuilder, vec2,
};

#[derive(Default)]
pub(super) struct CaptionView {
    collapsed: bool,
    jump: bool,
    pub pending: Option<String>,
    pub draft: Option<String>,
}

impl App {
    pub(super) fn show_captions(&mut self, ctx: &Context) {
        if self.captions {
            let screen = ctx.screen_rect();
            let max = (screen.size() - vec2(54., 38.)).max(vec2(282., 334.));
            let size = vec2(524., 536.).min(max);
            let title = ["Legendas ao vivo", "Live captions", "Субтитры"][self.lang];
            egui::Window::new(title)
                .id(egui::Id::new("live-captions"))
                .title_bar(false)
                .collapsible(false)
                .default_pos(screen.center() - size / 2. - vec2(16., 16.))
                .default_size(size)
                .min_size(vec2(282., 334.))
                .max_size(max)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .inner_margin(16)
                        .corner_radius(18),
                )
                .show(ctx, |ui| {
                    let size = ui.available_size().min(max);
                    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    self.caption_panel(ui, r, title);
                });
        }
        if !self.captions {
            self.cap_error = None;
            self.cap = None;
            self.history.reset_feed();
            self.caption_view.draft = None;
            self.caption_view.pending = None;
            self.caption_view.jump = true;
        }
    }

    fn source_row(&mut self, ui: &mut Ui, at: Pos2, width: f32, y: f32, row: f32) {
        let l = self.lang;
        let source_label = ["Fonte de áudio", "Audio source", "Источник звука"][l];
        let output_label = ["Ouvir tradução", "Hear translation", "Озвучка"][l];
        let col = (width - 12.) / 2.;
        controls::caption(ui, at + vec2(0., y + 8.), source_label);
        controls::caption(ui, at + vec2(width - col, y + 8.), output_label);
        let sources = SOURCES.map(|s| s.label(l));
        let mut source = SOURCES.iter().position(|s| *s == self.cap_source).unwrap();
        controls::pick(
            ui,
            area(at, 0., y + 21., col, row),
            source_label,
            &mut source,
            &sources,
            true,
        );
        let mut outputs = vec![["Só texto", "Text only", "Только текст"][l]];
        outputs.extend(self.outputs.iter().map(|(name, _)| name.as_str()));
        let mut output = self.cap_output.as_deref().map_or(0, |name| {
            outputs[1..]
                .iter()
                .position(|&n| n == name)
                .map(|index| index + 1)
                .unwrap_or(usize::MAX)
        });
        let old = output;
        controls::pick(
            ui,
            area(at, width - col, y + 21., col, row),
            output_label,
            &mut output,
            &outputs,
            false,
        );
        if old != output {
            self.cap = None;
            self.cap_error = None;
            self.cap_output = if output == 0 {
                None
            } else {
                Some(outputs[output].to_owned())
            };
        }
        if SOURCES[source] != self.cap_source {
            self.change_source(SOURCES[source]);
        }
    }

    fn change_source(&mut self, source: Source) {
        // A broader capture scope always needs a new click on Start.
        self.cap = None;
        self.history.reset_feed();
        self.cap_error = None;
        self.caption_view.jump = true;
        self.cap_source = source;
    }

    fn caption_panel(&mut self, ui: &mut Ui, r: Rect, title: &str) {
        let colors = crate::theme::colors(ui);
        let l = self.lang;
        let tr = |s: [&'static str; 3]| s[l];
        let w = r.width();
        let short = r.height() < 445.;
        let gap = if short { 9. } else { 14. };
        let live = self.cap.is_some();
        let at = r.min;
        let p = ui.painter().clone();
        let settings_width = if w >= 406. { 132. } else { 34. };
        let settings = if self.caption_view.collapsed {
            tr(["Ajustes", "Settings", "Настройки"])
        } else {
            tr(["Recolher", "Collapse", "Свернуть"])
        };
        if button(
            ui,
            area(at, w - 42. - settings_width, 3., settings_width, 34.),
            Icon::Tune,
            if settings_width > 40. { settings } else { "" },
            settings,
            if self.caption_view.collapsed {
                Tone::Soft
            } else {
                Tone::Quiet
            },
            true,
        ) {
            self.caption_view.collapsed = !self.caption_view.collapsed;
        }
        let tile = area(at, 0., 0., 40., 40.);
        p.rect_filled(tile, 12, colors.tint);
        icons::draw(ui, tile.center(), Icon::Cc, colors.teal);
        controls::single(
            ui,
            area(at, 51., -2., w - 99. - settings_width, 23.),
            title,
            font(19.5, true),
            colors.ink,
        );
        let (state, color) = if self.cap_error.is_some() {
            (tr(["Interrompidas", "Interrupted", "Прерваны"]), colors.red)
        } else if live {
            (tr(["Ativas", "Active", "Включены"]), colors.teal)
        } else {
            (tr(["Desligadas", "Off", "Выключены"]), colors.muted)
        };
        p.circle_filled(at + vec2(55., 31.), 3.4, color);
        p.text(
            at + vec2(65., 31.),
            Align2::LEFT_CENTER,
            state,
            font(14., true),
            color,
        );
        if button(
            ui,
            area(at, w - 34., 3., 34., 34.),
            Icon::Clear,
            "",
            tr(["Fechar legendas", "Close captions", "Закрыть субтитры"]),
            Tone::Quiet,
            true,
        ) {
            self.captions = false;
            return;
        }

        let top = if self.caption_view.collapsed {
            let codes = ["PT", "EN", "RU"];
            let summary = format!(
                "{}   ·   {} → {}",
                self.cap_source.label(l),
                codes[self.cap_from],
                codes[self.cap_to]
            );
            controls::single(
                ui,
                area(at, 0., 46., w, 20.),
                &summary,
                font(14.5, true),
                colors.muted,
            );
            r.top() + 72.
        } else {
            let before = (self.cap_from, self.cap_to);
            let row = if short { 32. } else { 38. };
            let source_y = 40. + gap;
            self.source_row(ui, at, w, source_y, row);
            let from = tr(["Idioma do áudio", "Audio language", "Язык аудио"]);
            let to = tr(["Traduzir para", "Translate to", "Язык перевода"]);
            let y = source_y + 21. + row + gap;
            let col = (w - 52.) / 2.;
            controls::caption(ui, at + vec2(0., y + 8.), from);
            controls::caption(ui, at + vec2(w - col, y + 8.), to);
            let y = y + 22.;
            controls::pick(
                ui,
                area(at, 0., y, col, row),
                from,
                &mut self.cap_from,
                &LANGS,
                true,
            );
            controls::pick(
                ui,
                area(at, w - col, y, col, row),
                to,
                &mut self.cap_to,
                &LANGS,
                true,
            );
            if button(
                ui,
                area(at, col + 8., y + 1., 36., row - 2.),
                Icon::Swap,
                "",
                tr(["Inverter idiomas", "Swap languages", "Поменять языки"]),
                Tone::Soft,
                true,
            ) {
                std::mem::swap(&mut self.cap_from, &mut self.cap_to);
            }
            if before != (self.cap_from, self.cap_to) {
                self.history.reset_feed();
                self.caption_view.jump = true;
                self.cap_error = None;
                if self.cap.take().is_some() {
                    self.begin(Mode::Caption(self.cap_source));
                }
            }

            r.top() + y + row + gap
        };
        let live = self.cap.is_some();
        if !live {
            self.caption_view.draft = None;
            self.caption_view.pending = None;
        }
        let pending = self
            .caption_view
            .pending
            .as_deref()
            .filter(|_| self.show_original);
        let draft = self
            .caption_view
            .draft
            .as_deref()
            .filter(|_| self.show_original && pending.is_none());
        let mut behind = false;
        let footer = r.bottom() - 40.;
        let body = Rect::from_min_max(Pos2::new(r.left(), top), Pos2::new(r.right(), footer - gap));
        card(ui, body, 13, colors.page, colors.line);
        let mut feed = ui.new_child(
            UiBuilder::new()
                .id_salt("transcript")
                .max_rect(body.shrink(7.)),
        );
        feed.shrink_clip_rect(body.shrink(4.));
        if self.history.live().next().is_none() && pending.is_none() && draft.is_none() {
            if let Some(issue) = self.cap_error {
                unavailable(&feed, body, issue.message(l));
            } else {
                empty(&feed, body, live, self.cap_source, l);
            }
        } else {
            if let Some(issue) = self.cap_error {
                let text = issue.message(l);
                egui::Frame::NONE
                    .fill(colors.danger_bg)
                    .inner_margin(8)
                    .corner_radius(8)
                    .show(&mut feed, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(text)
                                    .font(font(15., true))
                                    .color(colors.danger_text),
                            )
                            .wrap(),
                        );
                    });
            }
            let scroll = egui::ScrollArea::vertical()
                .id_salt("lines")
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .min_scrolled_height(1.);
            let jump = std::mem::take(&mut self.caption_view.jump);
            let output = scroll.show(&mut feed, |ui| {
                ui.spacing_mut().item_spacing.y = 8.;
                let mut feed = self.history.live().peekable();
                while let Some((src, dst)) = feed.next() {
                    let latest = feed.peek().is_none() && pending.is_none() && draft.is_none();
                    if dst.is_empty() {
                        phrase(
                            ui,
                            src,
                            tr(["Sem tradução", "Translation unavailable", "Без перевода"]),
                            true,
                            latest,
                        );
                    } else {
                        phrase(ui, src, dst, self.show_original, latest);
                    }
                }
                if let Some(src) = pending {
                    phrase(
                        ui,
                        src,
                        tr(["Traduzindo…", "Translating…", "Перевод…"]),
                        true,
                        true,
                    );
                }
                if let Some(src) = draft {
                    egui::Frame::NONE
                        .inner_margin(11)
                        .corner_radius(10)
                        .fill(colors.tint)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(tr(["Prévia", "Preview", "Черновик"]))
                                    .font(font(14., true))
                                    .color(colors.teal),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(src).font(font(17., false)).color(colors.ink),
                                )
                                .wrap(),
                            );
                        });
                }
                if jump {
                    ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                }
            });
            behind =
                output.content_size.y - output.inner_rect.height() - output.state.offset.y > 3.;
        }

        let action_w = if w < 380. {
            if behind { 86. } else { 106. }
        } else {
            132.
        };
        let jump_width = if !behind {
            0.
        } else if w >= 502. {
            166.
        } else {
            42.
        };
        if behind {
            let hint = tr(["Mais recente", "Jump to latest", "К последней"]);
            if button(
                ui,
                area(
                    at,
                    w - action_w - jump_width,
                    r.height() - 39.,
                    jump_width - 6.,
                    38.,
                ),
                Icon::Latest,
                if jump_width > 50. { hint } else { "" },
                hint,
                Tone::Soft,
                true,
            ) {
                self.caption_view.jump = true;
                ui.ctx().request_repaint();
            }
        }
        let action =
            Rect::from_min_size(Pos2::new(r.right() - action_w, footer), vec2(action_w, 40.));
        let toggle = Rect::from_min_size(
            Pos2::new(r.left(), footer),
            vec2(w - action_w - jump_width - 8., 40.),
        );
        original_switch(
            ui,
            toggle,
            &mut self.show_original,
            tr(["Mostrar original", "Show original", "Оригинал"]),
        );
        let (text, icon, tone) = if live {
            (tr(["Parar", "Stop", "Стоп"]), Icon::Stop, Tone::Warn)
        } else {
            (
                tr(["Iniciar", "Start", "Начать"]),
                Icon::Play,
                Tone::Primary,
            )
        };
        if button(ui, action, icon, text, text, tone, true) {
            if live {
                self.cap = None;
            } else {
                self.begin(Mode::Caption(self.cap_source));
            }
        }
    }
}

fn original_switch(ui: &mut Ui, r: Rect, value: &mut bool, label: &str) {
    let colors = crate::theme::colors(ui);
    let width = ui
        .painter()
        .layout_no_wrap(label.into(), font(15.5, true), colors.ink)
        .size()
        .x;
    let target = Rect::from_min_size(r.min, vec2((width + 50.).min(r.width()), r.height()));
    let response = ui
        .interact(
            target,
            ui.make_persistent_id("original"),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });
    let track = Rect::from_center_size(r.left_center() + vec2(17., 0.), vec2(34., 20.));
    if response.has_focus() || response.hovered() {
        ui.painter().rect_stroke(
            track.expand(2.),
            12,
            Stroke::new(1f32, colors.teal),
            egui::StrokeKind::Outside,
        );
    }
    ui.painter()
        .rect_filled(track, 10, if *value { colors.teal } else { colors.muted });
    ui.painter().circle_filled(
        track.center() + vec2(if *value { 7. } else { -7. }, 0.),
        7.,
        colors.surface,
    );
    controls::single(
        ui,
        area(r.min, 44., 0., r.width() - 44., r.height()),
        label,
        font(15.5, true),
        colors.ink,
    );
}

fn phrase(ui: &mut Ui, src: &str, dst: &str, original: bool, latest: bool) {
    let colors = crate::theme::colors(ui);
    let frame = egui::Frame::NONE
        .inner_margin(11)
        .corner_radius(10)
        .fill(if latest { colors.tint } else { colors.surface });
    let response = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.;
        let color = if latest {
            colors.translation
        } else {
            colors.ink
        };
        ui.add(
            egui::Label::new(RichText::new(dst).font(font(21., true)).color(color))
                .wrap()
                .selectable(true),
        );
        if original && src != dst {
            ui.add(
                egui::Label::new(
                    RichText::new(src)
                        .font(font(17., false))
                        .color(colors.muted),
                )
                .wrap()
                .selectable(true),
            );
        }
    });
    if latest {
        let rect = response.response.rect;
        ui.painter().rect_filled(
            area(rect.min, 0., 10., 3., rect.height() - 20.),
            2,
            colors.teal,
        );
    }
}

fn unavailable(ui: &Ui, r: Rect, message: &str) {
    let colors = crate::theme::colors(ui);
    let ink = colors.danger_text;
    let mut job = egui::text::LayoutJob::simple(
        message.into(),
        font(16., true),
        ink,
        (r.width() - 28.).min(360.),
    );
    job.halign = egui::Align::Center;
    let p = ui.painter();
    let message = p.layout_job(job);
    let icon = r.height() > message.size().y + 72.;
    let top = r.center() - vec2(0., message.size().y / 2.);
    if icon {
        let c = top - vec2(0., 32.);
        p.circle_filled(c, 20., colors.danger_bg);
        icons::draw(ui, c, Icon::Information, ink);
    }
    p.galley(top + vec2(0., if icon { 22. } else { 0. }), message, ink);
}

fn empty(ui: &Ui, r: Rect, live: bool, source: Source, lang: usize) {
    let colors = crate::theme::colors(ui);
    let (title, hint) = if live {
        (
            [
                "Aguardando a primeira fala",
                "Waiting for speech",
                "Ожидание речи",
            ][lang],
            [
                "As legendas aparecem quando alguém falar.",
                "Captions appear when someone speaks.",
                "Субтитры появятся, когда кто-нибудь заговорит.",
            ][lang],
        )
    } else {
        (
            [
                "As falas vão aparecer aqui",
                "Captions will appear here",
                "Здесь появятся субтитры",
            ][lang],
            (match source {
                Source::System => [
                    "Reproduza o vídeo ou entre na chamada e clique em Iniciar.",
                    "Play a video or join a call, then click Start.",
                    "Запустите видео или войдите в звонок и нажмите «Начать».",
                ],
                browser if browser.is_browser() => [
                    "Entre no Meet ou reproduza o vídeo nesse navegador. Depois, clique em Iniciar.",
                    "Open Meet or the video in this browser and click Start.",
                    "Откройте Meet или видео в этом браузере и нажмите «Начать».",
                ],
                _ => [
                    "Abra o app e clique em Iniciar. Para o Meet ou vídeos, escolha o navegador.",
                    "Open the app and click Start. For Meet or videos, select the browser as the source.",
                    "Откройте приложение и нажмите «Начать». Для Meet и видео выберите браузер.",
                ],
            })[lang],
        )
    };
    let p = ui.painter();
    let width = (r.width() - 24.).min(298.);
    let mut job =
        egui::text::LayoutJob::simple(hint.into(), font(15.5, false), colors.muted, width);
    job.halign = egui::Align::Center;
    let hint = p.layout_job(job);
    let show_title = r.height() > hint.size().y + 45.;
    let show_mark = r.height() > hint.size().y + 104.;
    let space = if show_mark { 60. } else { 0. } + if show_title { 28. } else { 0. };
    let start = r.center() - vec2(0., (hint.size().y + space) / 2.);
    if show_mark {
        let c = start + vec2(0., 24.);
        p.circle_filled(c, 24., colors.tint);
        for sign in [-1., 1.] {
            for (i, h) in [4., 8., 13., 6., 9., 3.].into_iter().enumerate() {
                let x = (31. + i as f32 * 5.) * sign;
                p.line_segment(
                    [c + vec2(x, -h), c + vec2(x, h)],
                    Stroke::new(2.4f32, Color32::from_rgb(108, 189, 171)),
                );
            }
        }
        icons::draw(ui, c, Icon::Phones, colors.teal);
    }
    if show_title {
        p.text(
            start + vec2(0., space - 17.),
            Align2::CENTER_CENTER,
            title,
            font(18., true),
            colors.ink,
        );
    }
    p.galley(start + vec2(0., space), hint, colors.muted);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Issue;
    use aspa::pipeline::Session;
    use egui::{Event, PointerButton, RawInput};

    fn frame(
        app: &mut App,
        ctx: &Context,
        screen: Rect,
        events: Vec<Event>,
    ) -> Vec<(String, Rect)> {
        let input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| app.render(ctx))
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let egui::Shape::Text(text) = s.shape {
                    return Some((
                        text.galley.job.text.clone(),
                        text.galley.rect.translate(text.pos.to_vec2()),
                    ));
                }
                None
            })
            .collect()
    }

    fn click(app: &mut App, ctx: &Context, screen: Rect, pos: Pos2) {
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                screen,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }

    #[test]
    fn collapse_and_resume_live_scrolling() {
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.captions = true;
        app.lang = 0;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(672., 736.));
        for i in 0..16 {
            app.history
                .record(format!("Original {i}"), format!("Versão {i}"), 1, 0);
        }
        let locate = |app: &mut App, label: &str| {
            let lines = frame(app, &ctx, screen, vec![]);
            lines
                .iter()
                .find(|(s, _)| s == label)
                .unwrap_or_else(|| panic!("missing {label}"))
                .1
                .center()
        };
        for _ in 0..6 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let collapse = locate(&mut app, "Recolher");
        click(&mut app, &ctx, screen, collapse);
        assert!(app.caption_view.collapsed);
        let text = frame(&mut app, &ctx, screen, vec![]);
        assert!(
            !text
                .iter()
                .any(|(s, _)| s == "Fonte de áudio" || s == "Idioma do áudio")
        );
        assert!(text.iter().any(|(s, _)| s.contains("EN → PT")));
        frame(
            &mut app,
            &ctx,
            screen,
            vec![
                Event::PointerMoved(screen.center()),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., 340.),
                    modifiers: Default::default(),
                },
            ],
        );
        for _ in 0..30 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let prev = locate(&mut app, "Versão 9");
        app.history.record("Next".into(), "Seguinte".into(), 1, 0);
        assert!((locate(&mut app, "Versão 9").y - prev.y).abs() < 2.);
        let jump = locate(&mut app, "Mais recente");
        click(&mut app, &ctx, screen, jump);
        for _ in 0..45 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let lines = frame(&mut app, &ctx, screen, vec![]);
        assert!(!lines.iter().any(|(s, _)| s == "Mais recente"));
        assert!(screen.contains(locate(&mut app, "Seguinte")));
        let settings = locate(&mut app, "Ajustes");
        click(&mut app, &ctx, screen, settings);
        assert!(!app.caption_view.collapsed);
        locate(&mut app, "Fonte de áudio");
    }

    #[test]
    fn caption_controls_preserve_and_clear_history() {
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.lang = 0;
        app.captions = true;
        app.history
            .record("Good morning".into(), "Bom dia".into(), 1, 0);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(672., 736.));
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let text = frame(&mut app, &ctx, screen, vec![]);
        let rect = |label: &str| text.iter().find(|(s, _)| s == label).unwrap().1;
        assert!(rect("Bom dia").height() > rect("Good morning").height());
        click(&mut app, &ctx, screen, rect("Mostrar original").center());
        assert!(!app.show_original);
        let translated = frame(&mut app, &ctx, screen, vec![]);
        assert!(translated.iter().any(|(s, _)| s == "Bom dia"));
        assert!(!translated.iter().any(|(s, _)| s == "Good morning"));
        assert_eq!(app.history.live().count(), 1);
        let swap = Pos2::new(screen.center().x, rect("Idioma do áudio").center().y + 33.);
        click(&mut app, &ctx, screen, swap);
        assert_eq!((app.cap_from, app.cap_to), (0, 1));
        assert!(app.history.live().next().is_none() && app.cap.is_none());
    }

    #[test]
    fn captions_stop_without_losing_text_and_close_with_escape() {
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.lang = 0;
        let (_sender, rx) = crossbeam_channel::unbounded();
        app.cap = Some(Session {
            from: 1,
            to: 0,
            stop: Default::default(),
            finish: Default::default(),
            rx,
            mode: Mode::Caption(Source::Discord),
        });
        app.captions = true;
        app.history.record("Hello".into(), "Olá".into(), 1, 0);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(672., 736.));
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let text = frame(&mut app, &ctx, screen, vec![]);
        assert!(text.iter().any(|(s, _)| s == "Ativas"));
        let stop = text
            .iter()
            .find(|(s, r)| s == "Parar" && r.center().y > screen.center().y + 100.)
            .unwrap()
            .1;
        click(&mut app, &ctx, screen, stop.center());
        assert!(app.cap.is_none());
        assert_eq!(app.history.live().count(), 1);
        frame(
            &mut app,
            &ctx,
            screen,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(!app.captions && app.history.live().next().is_none());
    }

    #[test]
    fn missing_headphones_never_redirect_to_the_call() {
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.cap_output = Some("Disconnected test headphones".into());
        app.begin(Mode::Caption(Source::Slack));
        assert_eq!(app.cap_error, Some(Issue::CaptionOutput));
        assert!(app.cap.is_none() && app.active.is_none());
    }

    #[test]
    fn caption_updates_stay_separate_from_outgoing_speech() {
        use aspa::{pipeline::Update, speech::Voice};
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.error = Some(Issue::SelectMic);
        let (tx, rx) = crossbeam_channel::unbounded();
        app.cap = Some(Session {
            from: 1,
            to: 0,
            stop: Default::default(),
            finish: Default::default(),
            rx,
            mode: Mode::Caption(Source::Teams),
        });
        tx.send(Update::Preview("Hel".into())).unwrap();
        app.poll();
        assert_eq!(app.caption_view.draft.as_deref(), Some("Hel"));
        assert!(app.history.live().next().is_none());
        tx.send(Update::Heard("Hello".into(), 3)).unwrap();
        app.poll();
        assert_eq!(app.caption_view.pending.as_deref(), Some("Hello"));
        assert!(app.caption_view.draft.is_none());
        assert!(app.history.live().next().is_none());
        tx.send(Update::Translated("Hello".into(), "Olá".into(), 5))
            .unwrap();
        tx.send(Update::Playing(Voice::Local, 10)).unwrap();
        tx.send(Update::Done(Err(Issue::CaptureLost.into())))
            .unwrap();
        app.poll();
        assert!(app.caption_view.pending.is_none());
        assert_eq!(app.history.live().next().unwrap().1, "Olá");
        assert!(app.translated.is_empty() && app.actual.is_empty() && app.tts.is_none());
        assert!(app.cap.is_none());
        assert_eq!(app.error, Some(Issue::SelectMic));
        assert_eq!(app.cap_error, Some(Issue::CaptureLost));
    }

    #[test]
    fn changing_source_never_starts_a_broader_capture() {
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        assert_eq!(app.cap_source, Source::Discord);
        assert!(app.cap_output.is_none());
        let (_sender, rx) = crossbeam_channel::unbounded();
        let stop = aspa::stt::Stop::default();
        app.cap = Some(Session {
            from: 1,
            to: 0,
            stop: stop.clone(),
            finish: Default::default(),
            rx,
            mode: Mode::Caption(Source::Discord),
        });
        app.history.record("one".into(), "um".into(), 1, 0);
        app.change_source(Source::System);
        assert!(stop.stopped() && app.cap.is_none() && app.history.live().next().is_none());
        assert_eq!(app.cap_source, Source::System);
    }

    #[test]
    fn errors_and_actions_fit_the_smallest_window() {
        let ctx = Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.captions = true;
        app.cap_error = Some(Issue::DiscordClosed);
        for size in [vec2(672., 736.), vec2(348., 410.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            for lang in 0..3 {
                app.lang = lang;
                for _ in 0..4 {
                    frame(&mut app, &ctx, screen, vec![]);
                }
                let text = frame(&mut app, &ctx, screen, vec![]);
                for label in [
                    Issue::DiscordClosed.message(lang),
                    ["Iniciar", "Start", "Начать"][lang],
                    ["Mostrar original", "Show original", "Оригинал"][lang],
                ] {
                    let rect = text
                        .iter()
                        .find(|(s, _)| s == label)
                        .unwrap_or_else(|| panic!("Missing {label}"))
                        .1;
                    assert!(
                        screen.contains_rect(rect),
                        "{label} at {rect:?} outside {screen:?}"
                    );
                }
            }
        }
    }
}
