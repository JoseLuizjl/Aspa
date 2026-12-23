#![cfg_attr(windows, windows_subsystem = "windows")]
use aspa::{
    audio::{Mix, devices},
    capture::Source,
    pipeline::{Job, Mode, Services, Session, Update},
    speech::Voice,
};
mod background;
mod captions;
mod controls;
mod guide;
use aspa::issue::Issue;
use guide::Guide;
#[cfg_attr(target_os = "linux", path = "linux_desktop.rs")]
mod desktop;
mod icons;
mod memory_ui;
mod shortcuts;
mod view;
use eframe::egui;
use std::{collections::VecDeque, sync::Arc};
type Devices = Vec<(String, aspa::audio::Device)>;
fn main_viewport() -> egui::ViewportBuilder {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/Aspa.ico"),
        image::ImageFormat::Ico,
    )
    .expect("Invalid embedded Aspa icon");
    egui::ViewportBuilder::default()
        .with_inner_size([672., 736.])
        .with_min_inner_size([348., 410.])
        .with_icon(egui::IconData {
            width: img.width(),
            height: img.height(),
            rgba: img.into_rgba8().into_raw(),
        })
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: main_viewport(),
        ..Default::default()
    };
    eframe::run_native(
        "Aspa",
        opts,
        Box::new(|cc| {
            let mut app = App::new(&cc.egui_ctx)?;
            app.load_memory();
            app.background = background::Background::install(cc, app.lang);
            Ok(Box::new(app))
        }),
    )
}
struct App {
    background: background::Background,
    services: Arc<Services>,
    storage: memory_ui::Settings,
    inputs: Devices,
    outputs: Devices,
    mic: usize,
    out: usize,
    lang: usize,
    from: usize,
    to: usize,
    voice: usize,
    mix: Mix,
    text: String,
    translated: String,
    history: VecDeque<(String, String)>,
    cap_source: Source,
    cap_output: Option<String>,
    cap_from: usize,
    cap_to: usize,
    active: Option<Session>,
    cap: Option<Session>,
    captions: bool,
    show_original: bool,
    guide: Option<Guide>,
    error: Option<Issue>,
    cap_error: Option<Issue>,
    stt: Option<u128>,
    tr: Option<u128>,
    tts: Option<u128>,
    actual: String,
}
impl App {
    fn new(ctx: &egui::Context) -> anyhow::Result<Self> {
        controls::setup(ctx);
        let mut app = Self {
            background: background::Background::default(),
            services: Arc::new(Services::new()?),
            storage: memory_ui::Settings::default(),
            inputs: vec![],
            outputs: vec![],
            mic: 0,
            out: 0,
            lang: desktop::ui_language(),
            from: 0,
            to: 1,
            voice: 0,
            mix: Mix::default(),
            text: String::new(),
            translated: String::new(),
            history: VecDeque::new(),
            cap_source: Source::default(),
            cap_output: None,
            cap_from: 1,
            cap_to: 0,
            active: None,
            cap: None,
            captions: false,
            show_original: true,
            guide: None,
            error: None,
            cap_error: None,
            stt: None,
            tr: None,
            tts: None,
            actual: String::new(),
        };
        app.refresh();
        Ok(app)
    }
    fn refresh(&mut self) {
        if matches!(
            self.error,
            Some(
                Issue::Devices
                    | Issue::Mic
                    | Issue::MicLost
                    | Issue::Playback
                    | Issue::SelectMic
                    | Issue::SelectOutput
            )
        ) {
            self.error = None;
        }
        for (input, list, idx) in [
            (true, &mut self.inputs, &mut self.mic),
            (false, &mut self.outputs, &mut self.out),
        ] {
            let old = list.get(*idx).map(|v| v.0.clone());
            match devices(input) {
                Ok(dev) => {
                    *idx = old
                        .and_then(|name| dev.iter().position(|d| d.0 == name))
                        .unwrap_or(if list.is_empty() { 0 } else { usize::MAX });
                    *list = dev;
                }
                Err(_) => self.error = Some(Issue::Devices),
            }
        }
    }
    fn begin(&mut self, mode: Mode) {
        let cap = mode.captions();
        if cap && self.cap.is_some() || !cap && self.active.is_some() {
            return;
        }
        let output = if cap {
            match &self.cap_output {
                None => None,
                Some(name) => {
                    let mut matches = self.outputs.iter().filter(|(n, _)| n == name);
                    let Some((_, device)) = matches.next().filter(|_| matches.next().is_none())
                    else {
                        self.cap_error = Some(Issue::CaptionOutput);
                        return;
                    };
                    Some(device.clone())
                }
            }
        } else {
            self.outputs.get(self.out).map(|d| d.1.clone())
        };
        let job = Job {
            mode,
            from: if cap { self.cap_from } else { self.from },
            to: if cap { self.cap_to } else { self.to },
            voice: [
                Voice::Auto,
                Voice::Andrew,
                Voice::Brian,
                Voice::Google,
                Voice::Local,
            ][self.voice],
            mix: self.mix,
            input: self.inputs.get(self.mic).map(|d| d.1.clone()),
            output,
            text: if mode == Mode::Replay {
                self.translated.clone()
            } else {
                self.text.clone()
            },
            services: self.services.clone(),
        };
        if cap {
            self.cap_error = None;
            self.cap = Some(job.start());
        } else {
            self.error = None;
            self.stt = None;
            self.tts = None;
            self.tr = None;
            self.actual.clear();
            self.active = Some(job.start());
        }
    }
    fn poll(&mut self) {
        for cap in [false, true] {
            let slot = if cap { &mut self.cap } else { &mut self.active };
            let Some(s) = slot.as_ref() else {
                continue;
            };
            let mode = s.mode;
            for update in s.rx.try_iter() {
                match update {
                    Update::Heard(text, ms) if !cap => {
                        self.text = text;
                        self.translated.clear();
                        self.stt = Some(ms);
                        self.tr = None;
                        self.tts = None;
                    }
                    Update::Heard(..) => {}
                    Update::Translated(src, dst, _) if cap => {
                        if self.history.len() >= 80 {
                            self.history.pop_front();
                        }
                        self.history.push_back((src, dst));
                    }
                    Update::Translated(src, dst, ms) => {
                        if mode != Mode::Replay {
                            self.text = src;
                        }
                        self.translated = dst;
                        self.tr = Some(ms);
                    }
                    Update::Playing(..) if cap => {}
                    Update::Playing(voice, ms) => {
                        self.tts = Some(ms);
                        self.actual = if voice == Voice::Local {
                            aspa::speech::LOCAL_NAME.into()
                        } else {
                            format!("{voice:?}")
                        };
                    }
                    Update::Done(result) => {
                        if let Err(e) = result {
                            *(if cap {
                                &mut self.cap_error
                            } else {
                                &mut self.error
                            }) = Some(Issue::from_error(&e));
                        }
                        *slot = None;
                        break;
                    }
                }
            }
        }
    }
}
const LANGS: [&str; 3] = ["Português", "English", "Русский"];
impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.services.memory.close();
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(672., 736.),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
    }

    fn click(app: &mut App, ctx: &egui::Context, x: f32, y: f32) {
        let pos = egui::pos2(x, y);
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }
    #[test]
    fn startup_language_only_affects_the_interface() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        assert_eq!(app.lang, desktop::ui_language());
        for lang in [app.lang, (app.lang + 1) % 3] {
            app.lang = lang;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(672., 736.),
                    )),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
            let label = ["Legendas", "Captions", "Субтитры"][lang];
            assert!(output.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(text) if text.galley.job.text == label)
            }));
            assert_eq!((app.from, app.to, app.cap_from, app.cap_to), (0, 1, 1, 0));
        }
    }

    #[test]
    fn editor_actions_and_audio_reset() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.text = "Olá".into();
        app.translated = "Hello".into();
        app.mix.speed = 1.5;
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![]);
        click(&mut app, &ctx, 336., 122.);
        assert_eq!((app.from, app.to), (1, 0));
        assert!(app.translated.is_empty());
        click(&mut app, &ctx, 620., 224.);
        assert!(app.text.is_empty());
        click(&mut app, &ctx, 580., 512.);
        assert_eq!(app.mix.speed, 1.);
        click(&mut app, &ctx, 401., 31.);
        assert!(app.captions);
        assert!(app.active.is_none() && app.cap.is_none());
    }

    #[test]
    fn calls_and_info_open_different_guides() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        for _ in 0..2 {
            frame(&mut app, &ctx, vec![]);
        }
        click(&mut app, &ctx, 505., 31.);
        assert_eq!(app.guide, Some(Guide::Calls));
        frame(&mut app, &ctx, vec![]);
        click(&mut app, &ctx, 638., 714.);
        assert_eq!(app.guide, Some(Guide::Basics));
        for lang in 0..3 {
            app.lang = lang;
            assert_ne!(Guide::Basics.title(lang), Guide::Calls.title(lang));
            frame(&mut app, &ctx, vec![]);
        }
        click(&mut app, &ctx, 638., 714.);
        assert_eq!(app.guide, None);
    }

    #[test]
    fn main_window_uses_the_embedded_aspa_logo() {
        let icon = main_viewport().icon.expect("Missing window icon");
        assert_eq!((icon.width, icon.height), (256, 256));
        let (pixels, _) = icon.rgba.as_chunks::<4>();
        assert!(pixels.contains(&[0, 168, 129, 255]));
        assert!(pixels.contains(&[16, 68, 87, 255]));
    }

    #[test]
    fn audio_panel_shows_google_only_as_the_selected_voice() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.voice = 3;
        app.outputs.clear();
        app.inputs.clear();
        for lang in 0..3 {
            app.lang = lang;
            frame(&mut app, &ctx, vec![]);
            let output = ctx.run(egui::RawInput::default(), |ctx| app.render(ctx));
            let mentions: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(text) if text.galley.job.text.contains("Google") => {
                        Some(text.galley.job.text.as_str())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(mentions, ["Google"]);
        }
    }

    #[test]
    fn missing_devices_report_the_right_action() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.inputs.clear();
        app.outputs.clear();
        for (mode, issue) in [
            (Mode::Speak, Issue::SelectOutput),
            (Mode::Dictate, Issue::SelectMic),
        ] {
            app.begin(mode);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while app.active.is_some() && std::time::Instant::now() < deadline {
                app.poll();
                std::thread::yield_now();
            }
            assert_eq!(app.error, Some(issue));
            assert!(app.cap_error.is_none());
        }
    }

    #[test]
    fn guide_content_and_localized_errors_fit_the_window() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        app.lang = 0;
        let routing = if cfg!(windows) {
            "VB-CABLE"
        } else {
            "aspa-mic start"
        };
        for (guide, expected, excluded) in [
            (Guide::Calls, routing, "Privacidade"),
            (Guide::Basics, "Privacidade", routing),
        ] {
            app.guide = Some(guide);
            for _ in 0..3 {
                frame(&mut app, &ctx, vec![]);
            }
            let output = ctx.run(egui::RawInput::default(), |ctx| app.render(ctx));
            let texts: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                })
                .collect();
            assert!(
                texts.iter().any(|text| text.contains(expected)),
                "{expected}"
            );
            assert!(
                !texts.iter().any(|text| text.contains(excluded)),
                "{excluded}"
            );
        }
        app.guide = None;
        app.error = Some(Issue::Runtime);
        for lang in 0..3 {
            app.lang = lang;
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(348., 410.));
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
            let mut found = false;
            for s in output.shapes {
                if let egui::Shape::Text(text) = s.shape
                    && text.galley.job.text == Issue::Runtime.message(lang)
                {
                    assert!(!text.galley.elided);
                    assert!(
                        bounds
                            .contains_rect(egui::Rect::from_min_size(text.pos, text.galley.size()))
                    );
                    found = true;
                }
            }
            assert!(found);
        }
    }

    #[test]
    fn shortcut_panel_and_rebinding() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![]);
        click(&mut app, &ctx, 255., 31.);
        assert!(app.background.editing());
        for lang in 0..3 {
            app.lang = lang;
            frame(&mut app, &ctx, vec![]);
        }
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(!app.background.editing());
        assert!(app.active.is_none());
    }
    #[test]
    fn render_languages_and_captions() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx).unwrap();
        for lang in 0..3 {
            app.lang = lang;
            app.captions = true;
            let output = ctx.run(Default::default(), |ctx| app.render(ctx));
            assert!(!output.shapes.is_empty());
            assert!(app.active.is_none() && app.cap.is_none());
        }
    }
}
