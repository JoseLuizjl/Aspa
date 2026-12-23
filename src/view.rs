use super::{
    App, Guide, Issue, LANGS,
    controls::*,
    icons::{self, Icon},
};
use aspa::{audio::Mix, pipeline::Mode};
use eframe::egui::{self, Align2, Context, Key, Rect, Ui, UiBuilder, vec2};
use std::time::Duration;
fn history_margin(width: f32) -> f32 {
    if width >= 600. { 208. } else { 130. }
}
struct Layout {
    compact: bool,
    wide: bool,
    editor: Rect,
    audio: Rect,
    total: f32,
}
impl Layout {
    fn new(bounds: Rect) -> Self {
        let w = bounds.width();
        let compact = w < 558.;
        let wide = w >= 960.;
        let margin = if compact { 14. } else { 24. };
        let panel_h = if compact || wide { 383. } else { 192. };
        let min_h = if compact { 450. } else { 352. };
        let h = (bounds.height() - 28. - if wide { 0. } else { panel_h + 14. }).max(min_h);
        let editor = area(
            bounds.min,
            margin,
            14.,
            if wide { w - 442. } else { w - 2. * margin },
            h,
        );
        let audio = if wide {
            area(bounds.min, w - 400., 14., 376., panel_h)
        } else {
            area(bounds.min, margin, h + 28., editor.width(), panel_h)
        };
        Self {
            compact,
            wide,
            editor,
            audio,
            total: editor.bottom().max(audio.bottom()) - bounds.top() + 14.,
        }
    }
}
impl App {
    pub(super) fn render(&mut self, ctx: &Context) {
        let colors = crate::theme::palette(ctx.style().visuals.dark_mode);
        self.poll();
        self.handle_desktop(ctx);
        if self.active.is_some() || self.cap.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        let mut cancel = false;
        if !self.background.editing()
            && !ctx.memory(|m| m.any_popup_open())
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            match (self.guide, self.captions) {
                (Some(_), _) => self.guide = None,
                _ if self.history.open => self.history.close(),
                (_, true) => self.captions = false,
                _ => cancel = true,
            }
        }
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::NONE.fill(colors.surface))
            .show_separator_line(false)
            .exact_height(62.)
            .show(ctx, |ui| self.header(ui));
        let alert = self
            .error
            .map(|e| e.message(self.lang).to_owned())
            .or_else(|| {
                if self.active.is_some() {
                    return None;
                }
                self.background
                    .notice
                    .as_ref()
                    .map(|n| n.message(self.lang))
            });
        let height = alert.as_ref().map_or(44., |text| {
            let width = (ctx.available_rect().width()
                - history_margin(ctx.available_rect().width()))
            .max(160.);
            let galley =
                ctx.fonts(|f| f.layout(text.clone(), font(14.4, false), colors.red, width));
            (galley.size().y + 12.).clamp(44., 110.)
        });
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::NONE.fill(colors.surface))
            .show_separator_line(false)
            .exact_height(height)
            .show(ctx, |ui| self.footer(ui, alert));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(colors.page))
            .show(ctx, |ui| {
                let size = ui.available_size();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let layout = Layout::new(Rect::from_min_size(
                            ui.next_widget_position(),
                            vec2(ui.available_width(), size.y),
                        ));
                        ui.set_min_height(layout.total);
                        self.composer(ui, &layout, &mut cancel);
                        self.audio_panel(ui, layout.audio, layout.compact || layout.wide);
                    });
            });
        if cancel {
            self.active = None;
        }
        self.show_guide(ctx);
        self.show_captions(ctx);
        self.background_ui(ctx);
        self.history.show(ctx, self.lang);
    }
    fn header(&mut self, ui: &mut Ui) {
        let colors = crate::theme::colors(ui);
        let b = ui.max_rect();
        let w = b.width();
        let compact = w < 558.;
        let edge = if compact { 14. } else { 24. };
        let at = b.min;
        icons::mark(ui, at + vec2(edge, 9.));
        let end = w - edge;
        pick(
            ui,
            area(at, end - 64., 12., 64., 38.),
            "PT / EN / RU",
            &mut self.lang,
            &["PT", "EN", "RU"],
            true,
        );
        ui.painter().rect_filled(
            area(at, end - if compact { 70. } else { 77. }, 21., 1., 20.),
            0,
            colors.line,
        );
        let guide_w = if compact { 39. } else { 109. };
        let guide_x = if compact {
            end - 105.
        } else {
            end - 89. - guide_w
        };
        let label = ["Legendas", "Captions", "Субтитры"][self.lang];
        let cc_w = if compact { 39. } else { 119. };
        let name = ["Atalhos", "Shortcuts", "Клавиши"][self.lang];
        let sw = if w < 610. { 39. } else { 111. };
        let available = guide_x - 16. - cc_w - sw - edge;
        let theme_x = if available >= 168. {
            ui.painter().text(
                at + vec2(edge + 54., 31.),
                Align2::LEFT_CENTER,
                "Aspa",
                font(30., true),
                colors.ink,
            );

            edge + 124.
        } else {
            edge + 56.
        };
        let dark = ui.visuals().dark_mode;
        let hint = if dark {
            ["Usar tema claro", "Use light theme", "Светлая тема"]
        } else {
            ["Usar tema escuro", "Use dark theme", "Тёмная тема"]
        };
        if button(
            ui,
            area(at, theme_x, 13., 36., 36.),
            if dark { Icon::Sun } else { Icon::Moon },
            "",
            hint[self.lang],
            Tone::Quiet,
            true,
        ) {
            ui.ctx().set_theme(if dark {
                egui::Theme::Light
            } else {
                egui::Theme::Dark
            });
            ui.ctx().request_repaint();
            if let Some(path) = &self.theme_path
                && crate::theme::save(path, !dark).is_err()
            {
                self.background.notice = Some(crate::background::Notice::Theme);
            }
        }
        if button(
            ui,
            area(at, guide_x - 16. - cc_w - sw, 13., sw, 36.),
            Icon::Keyboard,
            if sw < 100. { "" } else { name },
            name,
            Tone::Quiet,
            true,
        ) {
            self.background.open();
        }
        if button(
            ui,
            area(at, guide_x - 8. - cc_w, 13., cc_w, 36.),
            Icon::Cc,
            if compact { "" } else { label },
            label,
            if self.captions || self.cap.is_some() {
                Tone::Soft
            } else {
                Tone::Accent
            },
            true,
        ) {
            self.captions = !self.captions;
        }
        if button(
            ui,
            area(at, guide_x, 13., guide_w, 36.),
            Icon::Phones,
            if compact {
                ""
            } else {
                ["Chamadas", "Calls", "Звонки"][self.lang]
            },
            Guide::Calls.title(self.lang),
            if self.guide == Some(Guide::Calls) {
                Tone::Soft
            } else {
                Tone::Quiet
            },
            true,
        ) {
            self.toggle_guide(Guide::Calls);
        }
    }
    fn footer(&mut self, ui: &mut Ui, alert: Option<String>) {
        let colors = crate::theme::colors(ui);
        let r = ui.max_rect();
        let l = self.lang;
        let tr = |a: [&'static str; 3]| a[l];
        let mut color = colors.teal;
        let mut message = String::new();
        if let Some(alert) = alert {
            color = colors.red;
            message = alert;
        } else if self.mix.volume == 0. {
            color = colors.red;
            message = tr([
                "Aumente o volume para ouvir a voz.",
                "Turn up the volume to hear speech.",
                "Увеличьте громкость, чтобы услышать голос.",
            ])
            .into();
        } else {
            if let Some(session) = &self.active {
                message = match session.mode {
                    Mode::Dictate => tr(["Gravando", "Recording", "Запись"]),
                    Mode::Auto => tr(["Ouvindo", "Listening", "Слушаю"]),
                    _ if self.tts.is_some() => tr(["Falando", "Speaking", "Озвучивание"]),
                    _ if self.tr.is_some() => {
                        tr(["Gerando voz…", "Preparing speech…", "Синтез речи…"])
                    }
                    _ => tr(["Traduzindo…", "Translating…", "Перевод…"]),
                }
                .into();
            }
            let mut fields = Vec::new();
            for (name, value) in [
                ("STT", self.stt),
                (tr(["Tradução", "Translation", "Перевод"]), self.tr),
                ("TTS", self.tts),
            ] {
                if let Some(ms) = value {
                    fields.push(format!("{name} {ms} ms"));
                }
            }
            if !self.actual.is_empty() {
                fields.push(self.actual.clone());
            }
            if !fields.is_empty() {
                if !message.is_empty() {
                    message.push_str("   ·   ");
                }
                message.push_str(&fields.join("   ·   "));
            }
            if message.is_empty() {
                #[cfg(target_os = "linux")]
                {
                    message = tr([
                        "Para chamadas, use a saída Aspa_Output e o microfone Aspa_Mic.",
                        "For calls, choose Aspa_Output here and Aspa_Mic in the calling app.",
                        "Для звонков выберите Aspa_Output здесь и Aspa_Mic в приложении.",
                    ])
                    .into();
                }
                #[cfg(windows)]
                if self
                    .outputs
                    .get(self.out)
                    .is_some_and(|d| d.0.to_ascii_lowercase().contains("cable input"))
                {
                    message = tr([
                        "Na chamada, escolha CABLE Output como microfone.",
                        "In your call, use CABLE Output as your microphone.",
                        "Для звонка выберите микрофон CABLE Output.",
                    ])
                    .into();
                } else {
                    color = egui::Color32::from_rgb(237, 146, 30);
                    message = tr([
                        "Use os fones para testar e CABLE Input para falar na chamada.",
                        "Use headphones to test or CABLE Input for calls.",
                        "Для проверки выберите наушники, для звонка — CABLE Input.",
                    ])
                    .into();
                }
            }
        }
        ui.painter()
            .rect_filled(area(r.min, 0., 0., r.width(), 1.), 0, colors.line);
        ui.painter()
            .circle_filled(r.left_center() + vec2(22., 0.), 4., color);
        let label = area(
            r.min,
            37.,
            0.,
            r.width() - history_margin(r.width()),
            r.height(),
        );
        let tint = if color == colors.red {
            colors.red
        } else {
            colors.ink
        };
        let mut job =
            egui::text::LayoutJob::simple(message.clone(), font(14.4, false), tint, label.width());
        if color != colors.red {
            job.wrap.max_rows = 2;
        } else {
            job.wrap.max_rows = 6;
        }
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            label.left_center() - vec2(0., galley.size().y / 2.),
            galley,
            tint,
        );
        ui.interact(label, ui.id().with("status"), egui::Sense::hover())
            .on_hover_text(message);
        let history_label = tr(["Histórico", "History", "История"]);
        let margin = history_margin(r.width());
        if button(
            ui,
            area(
                r.min,
                r.width() - margin + 42.,
                (r.height() - 34.) / 2.,
                margin - 100.,
                34.,
            ),
            Icon::History,
            if r.width() >= 600. { history_label } else { "" },
            history_label,
            Tone::Quiet,
            true,
        ) {
            self.history.open = true;
        }
        if button(
            ui,
            area(r.min, r.width() - 51., (r.height() - 34.) / 2., 34., 34.),
            Icon::Information,
            "",
            Guide::Basics.title(self.lang),
            Tone::Plain,
            true,
        ) {
            self.toggle_guide(Guide::Basics);
        }
    }
    fn composer(&mut self, ui: &mut Ui, layout: &Layout, cancel: &mut bool) {
        let r = layout.editor;
        let at = r.min;
        let w = r.width();
        let compact = layout.compact;
        let l = self.lang;
        let tr = |a: [&'static str; 3]| a[l];
        let dict = self
            .active
            .as_ref()
            .is_some_and(|s| s.mode == Mode::Dictate);
        let live = self.active.as_ref().is_some_and(|s| s.mode == Mode::Auto);
        let idle = self.active.is_none();
        let lang_w = (w - 60.) / 2.;
        let from = tr(["De", "From", "С языка"]);
        let to = tr(["Para", "To", "На язык"]);
        let mut settings = ui.new_child(UiBuilder::new().max_rect(r).id_salt("source"));
        if !idle {
            settings.disable();
        }
        let before = (self.from, self.to);
        for (x, label, num) in [(0., from, &mut self.from), (w - lang_w, to, &mut self.to)] {
            caption(&settings, at + vec2(x, 10.), label);
            pick(
                &mut settings,
                area(at, x, 25., lang_w, 42.),
                label,
                num,
                &LANGS,
                true,
            );
        }
        if button(
            &mut settings,
            area(at, w / 2. - 19., 27., 38., 38.),
            Icon::Swap,
            "",
            tr(["Inverter idiomas", "Swap languages", "Поменять языки"]),
            Tone::Soft,
            true,
        ) {
            std::mem::swap(&mut self.from, &mut self.to);
        }
        if before != (self.from, self.to) {
            self.invalidate();
        }
        let previous_mic = self.mic;
        let names = self.inputs.iter().map(|x| x.0.as_str()).collect::<Vec<_>>();
        pick(
            &mut settings,
            area(at, 0., 77., if compact { w } else { w - 279. }, 38.),
            tr([
                "Selecione o microfone",
                "Select microphone",
                "Выберите микрофон",
            ]),
            &mut self.mic,
            &names,
            false,
        );
        if self.mic != previous_mic
            && matches!(
                self.error,
                Some(Issue::SelectMic | Issue::Mic | Issue::MicLost | Issue::Silence)
            )
        {
            self.error = None;
        }
        let (bw, y) = if compact {
            ((w - 8.) / 2., 123.)
        } else {
            (131., 77.)
        };
        let rec = if dict {
            tr(["Concluir", "Done", "Готово"])
        } else {
            tr(["Ditar", "Dictate", "Диктовка"])
        };
        let chat = if live {
            tr(["Encerrar", "Stop", "Стоп"])
        } else {
            tr(["Conversa", "Auto", "Разговор"])
        };
        let (rec, rec_hint) = self
            .background
            .label(crate::shortcuts::Action::Dictate, rec);
        let (chat, chat_hint) = self
            .background
            .label(crate::shortcuts::Action::Conversation, chat);
        let dictate = button(
            ui,
            area(at, w - 2. * bw - 8., y, bw, 38.),
            Icon::Mic,
            &rec,
            &rec_hint,
            Tone::Soft,
            idle || dict,
        );
        let converse = button(
            ui,
            area(at, w - bw, y, bw, 38.),
            Icon::Live,
            &chat,
            &chat_hint,
            if live { Tone::Warn } else { Tone::Primary },
            idle || live,
        );
        let start = y + 48.;
        let actions = if compact { 96. } else { 44. };
        let box_h = r.height() - start - actions - 12.;
        let enter = self.editor(ui, area(at, 0., start, w, box_h), idle);
        let ok = idle && !self.text.trim().is_empty() && self.text.encode_utf16().count() <= 1000;
        let entries = [
            (
                Icon::Speaker,
                tr(["Falar", "Speak", "Озвучить"]),
                Tone::Primary,
                ok,
            ),
            (
                Icon::Translate,
                tr(["Traduzir", "Translate", "Перевести"]),
                Tone::Outline,
                ok,
            ),
            (
                Icon::Replay,
                tr(["Repetir", "Replay", "Повтор"]),
                Tone::Outline,
                idle && !self.translated.is_empty(),
            ),
            (Icon::Stop, tr(["Parar", "Stop", "Стоп"]), Tone::Warn, !idle),
        ];
        let mut x = 0.;
        let mut hit = [false; 4];
        for (i, (icon, label, tone, enabled)) in entries.into_iter().enumerate() {
            if compact && i == 2 {
                x = 0.;
            }
            let width = if compact {
                (w - 8.) / 2.
            } else {
                (w - 24.) * [1.35, 1.15, 1.05, 0.88][i] / 4.43
            };
            let row = if compact && i > 1 { 52. } else { 0. };
            hit[i] = button(
                ui,
                area(at, x, r.height() - actions + row, width, 44.),
                icon,
                label,
                label,
                tone,
                enabled,
            );
            x += width + 8.;
        }
        if *cancel || hit[3] || (converse && live) {
            *cancel = true;
        } else if dictate && dict {
            if let Some(s) = &self.active {
                s.finish.cancel();
            }
        } else if idle {
            if dictate {
                self.begin(Mode::Dictate);
            } else if converse {
                self.begin(Mode::Auto);
            } else if hit[0] || (enter && ok) {
                self.begin(Mode::Speak);
            } else if hit[1] {
                self.begin(Mode::Translate);
            } else if hit[2] {
                self.begin(Mode::Replay);
            }
        }
    }
    fn invalidate(&mut self) {
        self.translated.clear();
        self.stt = None;
        self.tts = None;
        self.tr = None;
        self.error = None;
        self.actual.clear();
    }
    fn editor(&mut self, ui: &mut Ui, r: Rect, idle: bool) -> bool {
        let colors = crate::theme::colors(ui);
        let l = self.lang;
        let tr = |a: [&'static str; 3]| a[l];
        let w = r.width();
        let h = r.height() / 2.;
        let at = r.min;
        let bottom = area(at, 0., h, w, h);
        let id = egui::Id::new("message");
        let focused = ui.memory(|m| m.has_focus(id));
        let enter = idle
            && !self.background.editing()
            && focused
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        ui.painter().rect_filled(r, 15, colors.surface);
        ui.painter().rect_filled(
            bottom,
            egui::CornerRadius {
                sw: 15,
                se: 15,
                nw: 0,
                ne: 0,
            },
            colors.translation_bg,
        );
        ui.painter().rect_stroke(
            r,
            15,
            egui::Stroke::new(1f32, if focused { colors.green } else { colors.line }),
            egui::StrokeKind::Inside,
        );
        let label = tr(["Mensagem", "Message", "Сообщение"]);
        ui.painter().text(
            at + vec2(19., 24.),
            Align2::LEFT_CENTER,
            label,
            font(15., true),
            colors.ink,
        );
        let len = self.text.encode_utf16().count();
        ui.painter().text(
            at + vec2(w - 49., 24.),
            Align2::RIGHT_CENTER,
            format!("{len} / 1000"),
            font(13.6, false),
            if len > 1000 { colors.red } else { colors.muted },
        );
        if button(
            ui,
            area(at, w - 44., 8., 32., 32.),
            Icon::Clear,
            "",
            tr(["Limpar mensagem", "Clear message", "Очистить сообщение"]),
            Tone::Plain,
            idle && (!self.text.is_empty() || !self.translated.is_empty()),
        ) {
            self.text.clear();
            self.invalidate();
            self.services.memory.clear_ram();
            match super::Services::with_memory(self.services.memory.clone()) {
                Ok(s) => self.services = std::sync::Arc::new(s),
                Err(_) => self.error = Some(Issue::Reset),
            }
            ui.memory_mut(|m| m.request_focus(id));
        }
        let field = area(at, 18., 42., w - 36., h - 50.);
        let mut input = ui.new_child(UiBuilder::new().id_salt("entry").max_rect(field));
        input.shrink_clip_rect(field);

        let changed = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut input, |ui| {
                let response = ui.add(
                    egui::TextEdit::multiline(&mut self.text)
                        .id(id)
                        .frame(false)
                        .font(font(20., false))
                        .text_color(colors.ink)
                        .margin(egui::Margin::ZERO)
                        .desired_width(f32::INFINITY)
                        .desired_rows(1)
                        .min_size(field.size())
                        .interactive(idle)
                        .hint_text(
                            egui::RichText::new(tr([
                                "Digite uma mensagem…",
                                "Type a message…",
                                "Введите сообщение…",
                            ]))
                            .font(font(19., false))
                            .color(colors.placeholder),
                        ),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, idle, label)
                });
                response.changed()
            })
            .inner;
        if changed {
            self.invalidate();
        }
        if idle && self.text.encode_utf16().count() > 1000 {
            self.error = Some(Issue::TooLong);
        }
        ui.painter().text(
            bottom.min + vec2(19., 24.),
            Align2::LEFT_CENTER,
            tr(["Tradução", "Translation", "Перевод"]),
            font(15., true),
            colors.teal,
        );
        copy_translation(
            ui,
            area(bottom.min, w - 44., 8., 32., 32.),
            &self.translated,
            l,
        );
        let out = area(bottom.min, 18., 42., w - 36., h - 50.);
        let mut result = ui.new_child(UiBuilder::new().id_salt("result").max_rect(out));
        result.shrink_clip_rect(out);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut result, |ui| {
                let (msg, color) = if self.translated.is_empty() {
                    (
                        tr([
                            "A tradução aparecerá aqui",
                            "Your translation will appear here",
                            "Здесь появится перевод",
                        ]),
                        colors.translation_hint,
                    )
                } else {
                    (self.translated.as_str(), colors.translation)
                };
                ui.add(
                    egui::Label::new(egui::RichText::new(msg).font(font(20., false)).color(color))
                        .wrap(),
                );
            });
        enter
    }
    fn audio_panel(&mut self, ui: &mut Ui, r: Rect, stack: bool) {
        let colors = crate::theme::colors(ui);
        let l = self.lang;
        let tr = |a: [&'static str; 3]| a[l];
        let w = r.width() - 36.;
        let at = r.min + vec2(18., 0.);
        card(ui, r, 15, colors.surface, colors.line);
        let mut settings = ui.new_child(UiBuilder::new().id_salt("audio").max_rect(r));
        if self.active.is_some() {
            settings.disable();
        }
        let ui = &mut settings;
        icons::draw(ui, at + vec2(10., 26.), Icon::Tune, colors.teal);
        ui.painter().text(
            at + vec2(28., 26.),
            Align2::LEFT_CENTER,
            tr(["Voz e áudio", "Voice & audio", "Голос и звук"]),
            font(18., true),
            colors.ink,
        );
        let reset = tr(["Restaurar", "Reset", "Сбросить"]);
        if button(
            ui,
            area(at, w - 98., 10., 104., 32.),
            Icon::Reset,
            reset,
            reset,
            Tone::Plain,
            true,
        ) {
            self.mix = Mix::default();
        }
        let before = (self.out, self.voice);
        let voice = tr(["Voz", "Voice", "Голос"]);
        let voices = [
            tr(["Automática", "Automatic", "Авто"]),
            "Andrew",
            "Brian",
            "Google",
            aspa::speech::LOCAL_NAME,
        ];
        caption(ui, at + vec2(0., 57.), voice);
        pick(
            ui,
            area(at, 0., 72., if stack { w } else { 141. }, 40.),
            voice,
            &mut self.voice,
            &voices,
            true,
        );
        let (x, y) = if stack { (0., 146.) } else { (155., 72.) };
        caption(
            ui,
            at + vec2(x, y - 15.),
            tr(["Saída de áudio", "Audio output", "Выход звука"]),
        );
        let names = self
            .outputs
            .iter()
            .map(|x| x.0.as_str())
            .collect::<Vec<_>>();
        pick(
            ui,
            area(at, x, y, w - x - 47., 40.),
            tr(["Escolha uma saída", "Select an output", "Выберите выход"]),
            &mut self.out,
            &names,
            false,
        );
        if button(
            ui,
            area(at, w - 40., y, 40., 40.),
            Icon::Refresh,
            "",
            tr([
                "Atualizar microfones e saídas",
                "Refresh devices",
                "Обновить устройства",
            ]),
            Tone::Outline,
            true,
        ) {
            self.refresh();
        }
        if (self.out != before.0
            && matches!(self.error, Some(Issue::SelectOutput | Issue::Playback)))
            || (self.voice != before.1
                && matches!(
                    self.error,
                    Some(
                        Issue::LocalVoice
                            | Issue::LocalSpeech
                            | Issue::Speech
                            | Issue::MicrosoftVoice
                            | Issue::MicrosoftTimeout
                    )
                ))
        {
            self.error = None;
        }
        let sw = if stack { w } else { (w - 36.) / 3. };
        let rect = |i: f32| {
            if stack {
                area(at, 0., 202. + i * 59., sw, 51.)
            } else {
                area(at, (sw + 18.) * i, 129., sw, 51.)
            }
        };
        let mut speed = (self.mix.speed * 100.).round() as i32;
        let mut volume = (self.mix.volume * 100.).round() as i32;
        let mut rate = format!("{:.2}×", self.mix.speed);
        if l != 1 {
            rate = rate.replace('.', ",");
        }
        slider(
            ui,
            rect(0.),
            tr(["Velocidade", "Speed", "Скорость"]),
            rate,
            &mut speed,
            60..=160,
        );
        slider(
            ui,
            rect(1.),
            tr(["Tom", "Pitch", "Тон"]),
            self.mix.pitch.to_string(),
            &mut self.mix.pitch,
            -6..=6,
        );
        slider(
            ui,
            rect(2.),
            tr(["Volume", "Volume", "Громкость"]),
            format!("{volume}%"),
            &mut volume,
            0..=100,
        );
        self.mix.speed = speed as f32 / 100.;
        self.mix.volume = volume as f32 / 100.;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn match_window_sizes() {
        for (width, height) in [(348., 560.), (558., 690.), (672., 714.), (1080., 644.)] {
            let layout = Layout::new(Rect::from_min_size(
                egui::pos2(0., 62.),
                vec2(width, height - 106.),
            ));
            assert!(layout.editor.right() <= width && layout.audio.right() <= width);
            assert!(!layout.editor.intersects(layout.audio));
            assert!(layout.total >= height - 107.);
            assert_eq!(layout.editor.top() == layout.audio.top(), width >= 960.);
            assert_eq!(layout.compact, width < 558.);
        }
    }
}
