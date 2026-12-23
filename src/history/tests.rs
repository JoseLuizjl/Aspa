use super::*;
use aspa::{capture::Source, speech::Voice};
use egui::{Event, PointerButton, Pos2, RawInput};

#[test]
fn sources_and_languages_follow_the_original_job() {
    let mut h = History::default();
    let mut emit = |mode, update| h.observe(mode, &update, 1, 0);
    emit(Mode::Dictate, Update::Heard("hello".into(), 1));
    emit(Mode::Auto, Update::Heard("yes".into(), 1));
    emit(Mode::Auto, Update::Heard("no".into(), 1));
    emit(
        Mode::Auto,
        Update::Translated("yes".into(), "sim".into(), 1),
    );
    emit(Mode::Auto, Update::Playing(Voice::Local, 1));
    emit(Mode::Auto, Update::Translated("no".into(), "não".into(), 1));
    emit(Mode::Auto, Update::Playing(Voice::Local, 1));
    emit(
        Mode::Speak,
        Update::Translated("one".into(), "um".into(), 1),
    );
    emit(Mode::Speak, Update::Playing(Voice::Local, 1));
    emit(
        Mode::Translate,
        Update::Translated("two".into(), "dois".into(), 1),
    );
    emit(
        Mode::Caption(Source::Brave),
        Update::Translated("bye".into(), "tchau".into(), 1),
    );
    assert_eq!(h.live().collect::<Vec<_>>(), [("bye", "tchau")]);
    for (kind, expected) in [(0, 6), (1, 1), (2, 3), (3, 3), (4, 1)] {
        h.kind = kind;
        assert_eq!(h.results().len(), expected);
    }
    h.kind = 2;
    h.query = "NÃO".into();
    assert_eq!(h.results(), [2]);
    h.language = 3;
    assert!(h.results().is_empty());
}

#[test]
fn eviction_does_not_move_selection_to_another_entry() {
    let mut h = History::default();
    h.record("old".into(), "".into(), 0, 1);
    h.entries[0].selected = true;
    h.reset_feed();
    for i in 1..=LIMIT {
        h.record(i.to_string(), "".into(), 1, 2);
    }
    assert_eq!(h.live().count(), LIMIT);
    assert!(!h.entries.iter().any(|e| e.selected));
    assert_eq!(h.entries[0].original, "1");
}

#[test]
fn select_sort_filter_and_delete_from_the_main_window() {
    let ctx = Context::default();
    let mut app = crate::App::new(&ctx).unwrap();
    app.lang = 0;
    for (a, b) in [
        ("Morning", "Bom dia"),
        ("Hello", "Olá"),
        ("Night", "Boa noite"),
    ] {
        app.history.record(a.into(), b.into(), 1, 0);
    }
    let frame = |app: &mut crate::App, events| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(672., 736.))),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        )
    };
    let locate = |app: &mut crate::App, name: &str| {
        frame(app, vec![]);
        let output = frame(app, vec![]);
        output
            .shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == name => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {name}"))
    };
    let press = |app: &mut crate::App, name: &str| {
        let pos = locate(app, name);
        for pressed in [true, false] {
            frame(
                app,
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
    };
    press(&mut app, "Histórico");
    assert!(app.history.open && !app.captions);
    assert!(locate(&mut app, "Night").y < locate(&mut app, "Morning").y);
    press(&mut app, "Night");
    press(&mut app, "Mais recentes");
    press(&mut app, "Mais antigas");
    assert!(locate(&mut app, "Night").y > locate(&mut app, "Morning").y);
    press(&mut app, "Bom dia");
    press(&mut app, "Apagar seleção");
    assert_eq!(app.history.entries.len(), 1);
    assert_eq!(app.history.entries[0].original, "Hello");
    press(&mut app, "Todas as fontes");
    press(&mut app, "STT");
    locate(&mut app, "Nenhum resultado");
    press(&mut app, "STT");
    press(&mut app, "Legendas ao vivo");
    press(&mut app, "Buscar frase ou tradução");
    frame(&mut app, vec![Event::Text("OLÁ".into())]);
    locate(&mut app, "Hello");
    press(&mut app, "Apagar tudo");
    press(&mut app, "Cancelar");
    assert_eq!(app.history.entries.len(), 1);
    press(&mut app, "Apagar tudo");
    app.history.record("new".into(), "nova".into(), 1, 0);
    press(&mut app, "Apagar tudo");
    assert_eq!(app.history.entries.len(), 1);
    assert_eq!(app.history.entries[0].original, "new");
}

#[test]
fn history_fits_the_compact_window_in_every_language() {
    let ctx = Context::default();
    let mut app = crate::App::new(&ctx).unwrap();
    app.history
        .record("Good morning".into(), "Bom dia".into(), 1, 0);
    app.history.open = true;
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(348., 410.));
    for l in 0..3 {
        app.lang = l;
        for _ in 0..3 {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
        let out = ctx.run(
            RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
        for label in [
            ["Histórico", "History", "История"][l],
            ["Apagar tudo", "Delete all", "Удалить всё"][l],
            "Bom dia",
        ] {
            assert!(out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label && bounds.contains_rect(t.galley.rect.translate(t.pos.to_vec2())))),"{label}");
        }
    }
}
