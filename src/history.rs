use crate::{
    LANGS,
    controls::{self, Tone, area, button, card, font},
    icons::{self, Icon},
    theme,
};
use aspa::pipeline::{Mode, Update};
use eframe::egui::{self, Align2, Context, Rect, Ui, vec2};
use std::collections::VecDeque;

const LIMIT: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Captions,
    Stt,
    Tts,
    Translation,
    Conversation,
}

impl Kind {
    fn label(self, lang: usize) -> &'static str {
        match self {
            Self::Captions => ["Legendas ao vivo", "Live Captions", "Субтитры"][lang],
            Self::Stt => "STT",
            Self::Tts => "TTS",
            Self::Translation => ["Tradução", "Translation", "Перевод"][lang],
            Self::Conversation => "STT + TTS",
        }
    }
}

struct Entry {
    id: u64,
    kind: Kind,
    original: String,
    translation: String,
    from: usize,
    to: usize,
    selected: bool,
}

impl Entry {
    fn matches(&self, language: usize, kind: usize, query: &str) -> bool {
        let source = match kind {
            0 => true,
            1 => self.kind == Kind::Captions,
            2 => matches!(self.kind, Kind::Stt | Kind::Conversation),
            3 => matches!(self.kind, Kind::Tts | Kind::Conversation),
            _ => self.kind == Kind::Translation,
        };
        source
            && (language == 0 || language == self.from + 1 || language == self.to + 1)
            && (query.is_empty()
                || self.original.to_lowercase().contains(query)
                || self.translation.to_lowercase().contains(query))
    }
}

#[derive(Default)]
pub(crate) struct History {
    entries: VecDeque<Entry>,
    next: u64,
    feed_start: u64,
    pending: VecDeque<u64>,
    speaking: Option<u64>,
    pub open: bool,
    query: String,
    language: usize,
    kind: usize,
    oldest: usize,
    confirm: Option<u64>,
}

impl History {
    fn add(
        &mut self,
        kind: Kind,
        original: String,
        translation: String,
        from: usize,
        to: usize,
    ) -> u64 {
        if self.entries.len() == LIMIT {
            self.entries.pop_front();
        }
        let id = self.next;
        self.next += 1;
        self.entries.push_back(Entry {
            id,
            kind,
            original,
            translation,
            from,
            to,
            selected: false,
        });
        id
    }

    pub fn record(&mut self, original: String, translation: String, from: usize, to: usize) {
        self.add(Kind::Captions, original, translation, from, to);
    }

    pub fn start_job(&mut self) {
        self.pending.clear();
        self.speaking = None;
    }

    pub fn observe(&mut self, mode: Mode, update: &Update, from: usize, to: usize) {
        match (mode, update) {
            (Mode::Caption(_), Update::Untranslated(src)) => {
                self.record(src.clone(), String::new(), from, from)
            }
            (Mode::Caption(_), Update::Translated(src, dst, _)) => {
                self.record(src.clone(), dst.clone(), from, to)
            }
            (Mode::Dictate | Mode::Auto, Update::Heard(text, _)) => {
                let id = self.add(Kind::Stt, text.clone(), String::new(), from, from);
                if mode == Mode::Auto {
                    self.pending.push_back(id);
                }
            }
            (Mode::Auto, Update::Translated(_, dst, _)) => {
                // Recognition can run ahead of synthesis. Never reinsert a deleted phrase.
                self.speaking = self.pending.pop_front();
                if let Some(item) = self
                    .entries
                    .iter_mut()
                    .find(|e| Some(e.id) == self.speaking)
                {
                    item.translation = dst.clone();
                    item.to = to;
                }
            }
            (Mode::Speak | Mode::Translate, Update::Translated(src, dst, _)) => {
                self.speaking =
                    Some(self.add(Kind::Translation, src.clone(), dst.clone(), from, to));
            }
            (Mode::Replay, Update::Translated(_, dst, _)) => {
                self.speaking =
                    Some(self.add(Kind::Translation, dst.clone(), String::new(), to, to));
            }
            (Mode::Auto | Mode::Speak | Mode::Replay, Update::Playing(..)) => {
                if let Some(item) = self
                    .entries
                    .iter_mut()
                    .find(|e| Some(e.id) == self.speaking)
                {
                    item.kind = if mode == Mode::Auto {
                        Kind::Conversation
                    } else {
                        Kind::Tts
                    };
                }
            }
            _ => {}
        }
    }

    pub fn reset_feed(&mut self) {
        self.feed_start = self.next;
    }

    pub fn live(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .filter(|e| e.id >= self.feed_start && e.kind == Kind::Captions)
            .map(|e| (e.original.as_str(), e.translation.as_str()))
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.confirm = None;
        for item in &mut self.entries {
            item.selected = false;
        }
    }

    fn results(&self) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        let mut rows: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.matches(self.language, self.kind, &query).then_some(i))
            .collect();
        if self.oldest == 0 {
            rows.reverse();
        }
        rows
    }

    pub fn show(&mut self, ctx: &Context, l: usize) {
        if !self.open {
            return;
        }
        let screen = ctx.screen_rect();
        egui::Modal::new("general-history".into())
            .frame(egui::Frame::window(&ctx.style()).shadow(egui::Shadow::NONE))
            .backdrop_color(egui::Color32::from_black_alpha(42))
            .show(ctx, |ui| {
                let size = (screen.size() - vec2(54., 54.)).min(vec2(600., 610.));
                let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                self.panel(ui, r, l);
            });
    }

    fn panel(&mut self, ui: &mut Ui, r: Rect, l: usize) {
        let tr = |a: [&'static str; 3]| a[l];
        let c = theme::colors(ui);
        let w = r.width();
        let at = r.min;
        let compact = w < 475.;
        let title = tr(["Histórico", "History", "История"]);
        icons::draw(ui, at + vec2(11., 17.), Icon::History, c.teal);
        ui.painter().text(
            at + vec2(30., 17.),
            Align2::LEFT_CENTER,
            title,
            font(21., true),
            c.ink,
        );
        if button(
            ui,
            area(at, w - 34., 0., 34., 34.),
            Icon::Clear,
            "",
            tr(["Fechar histórico", "Close history", "Закрыть историю"]),
            Tone::Quiet,
            true,
        ) {
            self.close();
            return;
        }

        let search = area(at, 0., 44., w, 36.);
        card(ui, search, 9, c.surface, c.line);
        let edit = ui.put(
            search.shrink2(vec2(10., 0.)),
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(tr([
                    "Buscar frase ou tradução",
                    "Search phrases and translations",
                    "Поиск фраз и переводов",
                ]))
                .char_limit(160)
                .frame(false)
                .vertical_align(egui::Align::Center),
        );
        if edit.has_focus() {
            ui.painter().rect_stroke(
                search,
                9,
                egui::Stroke::new(1f32, c.teal),
                egui::StrokeKind::Inside,
            );
        }
        let before = (self.kind, self.language, self.oldest);
        let col = if compact {
            (w - 8.) / 2.
        } else {
            (w - 16.) / 3.
        };
        let types = [
            if compact {
                tr(["Fontes", "Sources", "Источники"])
            } else {
                tr(["Todas as fontes", "All sources", "Все источники"])
            },
            Kind::Captions.label(l),
            "STT",
            "TTS",
            Kind::Translation.label(l),
        ];
        let langs = [
            if compact {
                tr(["Idiomas", "Languages", "Языки"])
            } else {
                tr(["Todos os idiomas", "All languages", "Все языки"])
            },
            LANGS[0],
            LANGS[1],
            LANGS[2],
        ];
        let order = [
            tr(["Mais recentes", "Newest first", "Сначала новые"]),
            tr(["Mais antigas", "Oldest first", "Сначала старые"]),
        ];
        controls::pick(
            ui,
            area(at, 0., 88., col, 36.),
            types[0],
            &mut self.kind,
            &types,
            false,
        );
        controls::pick(
            ui,
            area(at, col + 8., 88., col, 36.),
            langs[0],
            &mut self.language,
            &langs,
            false,
        );
        let sort = if compact {
            area(at, 0., 132., w, 36.)
        } else {
            area(at, 2. * (col + 8.), 88., col, 36.)
        };
        controls::pick(
            ui,
            sort,
            tr(["Ordenar", "Sort", "Сортировка"]),
            &mut self.oldest,
            &order,
            false,
        );

        let results = self.results();
        let top = sort.bottom() + 6.;
        let selected = self.entries.iter().filter(|e| e.selected).count();
        let status = if self.confirm.is_some() {
            tr([
                "Apagar todo o histórico?",
                "Delete all history?",
                "Удалить всю историю?",
            ])
        } else if selected > 0 {
            tr(["Selecionadas", "Selected", "Выбрано"])
        } else {
            tr([
                "Até sair do Aspa",
                "Until you quit Aspa",
                "До выхода из Aspa",
            ])
        };
        let count = if selected > 0 {
            selected.to_string()
        } else {
            format!("{} / {}", results.len(), self.entries.len())
        };
        ui.painter().text(
            egui::pos2(r.left(), top + 10.),
            Align2::LEFT_CENTER,
            status,
            font(14., true),
            if self.confirm.is_some() {
                c.red
            } else {
                c.muted
            },
        );
        if self.confirm.is_none() {
            ui.painter().text(
                egui::pos2(r.right(), top + 10.),
                Align2::RIGHT_CENTER,
                count,
                font(14., true),
                c.teal,
            );
        }
        let body = Rect::from_min_max(
            egui::pos2(r.left(), top + 26.),
            r.right_bottom() - vec2(0., 48.),
        );
        card(ui, body, 12, c.page, c.line);
        let mut list = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("history-list")
                .max_rect(body.shrink(6.)),
        );
        list.shrink_clip_rect(body.shrink(4.));
        if results.is_empty() {
            let empty = if self.entries.is_empty() {
                tr(["Histórico vazio", "No history yet", "История пуста"])
            } else {
                tr(["Nenhum resultado", "No matches", "Ничего не найдено"])
            };
            list.painter().text(
                body.center(),
                Align2::CENTER_CENTER,
                empty,
                font(16., true),
                c.muted,
            );
        } else {
            let mut scroll = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .min_scrolled_height(1.);
            if edit.changed() || before != (self.kind, self.language, self.oldest) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show(&mut list, |ui| {
                for i in results {
                    if row(ui, &mut self.entries[i], l) {
                        self.confirm = None;
                    }
                }
            });
        }

        let left = area(at, 0., r.height() - 38., (w - 8.) / 2., 38.);
        let right = left.translate(vec2(left.width() + 8., 0.));
        let all = tr(["Apagar tudo", "Delete all", "Удалить всё"]);
        if let Some(cutoff) = self.confirm {
            let cancel = tr(["Cancelar", "Cancel", "Отмена"]);
            if button(ui, right, Icon::Clear, cancel, cancel, Tone::Quiet, true) {
                self.confirm = None;
            }
            if button(ui, left, Icon::Check, all, all, Tone::Warn, true) {
                self.entries.retain(|e| e.id >= cutoff);
                self.confirm = None;
            }
        } else {
            let delete = tr(["Apagar seleção", "Delete selected", "Удалить выбор"]);
            let short = tr(["Apagar", "Delete", "Удалить"]);
            if button(
                ui,
                left,
                Icon::Trash,
                if compact { short } else { delete },
                delete,
                Tone::Warn,
                selected > 0,
            ) {
                self.entries.retain(|e| !e.selected);
            }
            if button(
                ui,
                right,
                Icon::Trash,
                all,
                all,
                Tone::Quiet,
                !self.entries.is_empty(),
            ) {
                self.confirm = Some(self.next);
            }
        }
    }
}

fn row(ui: &mut Ui, item: &mut Entry, l: usize) -> bool {
    let c = theme::colors(ui);
    let w = ui.available_width();
    let languages = if item.from == item.to {
        LANGS[item.from].to_string()
    } else {
        format!("{} → {}", LANGS[item.from], LANGS[item.to])
    };
    let text = if item.translation.is_empty() {
        &item.original
    } else {
        &item.translation
    };
    let p = ui.painter().clone();
    let meta = p.layout(
        format!("{}  ·  {}", item.kind.label(l), languages),
        font(14., true),
        c.teal,
        w - 50.,
    );
    let main = p.layout(text.clone(), font(17., true), c.ink, w - 50.);
    let extra = (!item.translation.is_empty() && item.translation != item.original)
        .then(|| p.layout(item.original.clone(), font(15., false), c.muted, w - 50.));
    let h = meta.size().y + main.size().y + 24. + extra.as_ref().map_or(0., |g| g.size().y + 3.);
    let (_, r) = ui.allocate_space(vec2(w, h));
    let resp = ui
        .interact(r, ui.id().with(item.id), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        item.selected = !item.selected;
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            item.selected,
            text.as_str(),
        )
    });
    card(
        ui,
        r,
        9,
        if item.selected || resp.hovered() {
            c.tint
        } else {
            c.surface
        },
        if item.selected || resp.has_focus() {
            c.teal
        } else {
            c.surface
        },
    );
    let check = area(r.min, 10., 11., 18., 18.);
    if item.selected {
        p.rect_filled(check, 5, c.teal);
        icons::draw(ui, check.center(), Icon::Check, c.surface);
    } else {
        card(ui, check, 5, c.surface, c.muted);
    }
    let mut pos = r.min + vec2(37., 10.);
    pos.y += meta.size().y + 4.;
    p.galley(r.min + vec2(37., 10.), meta, c.teal);
    let next = pos + vec2(0., main.size().y + 3.);
    p.galley(pos, main, c.ink);
    if let Some(g) = extra {
        p.galley(next, g, c.muted);
    }
    resp.clicked()
}

#[cfg(test)]
mod tests;
