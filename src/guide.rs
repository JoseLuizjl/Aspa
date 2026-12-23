use crate::{App, controls, icons::Icon};
use eframe::egui::{self, Context, RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Guide {
    Calls,
    Basics,
}

impl Guide {
    pub fn title(self, lang: usize) -> &'static str {
        (match self {
            Self::Calls => ["Chamadas e vídeos", "Calls and videos", "Звонки и видео"],
            Self::Basics => ["Como usar o Aspa", "Using Aspa", "Как пользоваться Aspa"],
        })[lang]
    }
}

impl App {
    pub(super) fn toggle_guide(&mut self, guide: Guide) {
        self.guide = (self.guide != Some(guide)).then_some(guide);
    }

    pub(super) fn show_guide(&mut self, ctx: &Context) {
        let colors = crate::theme::palette(ctx.style().visuals.dark_mode);
        let Some(guide) = self.guide else { return };
        let screen = ctx.screen_rect();
        egui::Modal::new(egui::Id::new("guide"))
            .frame(egui::Frame::window(&ctx.style()).shadow(egui::Shadow::NONE))
            .backdrop_color(egui::Color32::TRANSPARENT)
            .show(ctx, |ui| {
                ui.visuals_mut().interact_cursor = Some(egui::CursorIcon::PointingHand);
                let width = (screen.width() - 58.).min(418.);
                ui.set_width(width);
                ui.set_max_height(screen.height() - 48.);
                let (header, _) =
                    ui.allocate_exact_size(egui::vec2(width, 34.), egui::Sense::hover());
                ui.painter().text(
                    header.left_center(),
                    egui::Align2::LEFT_CENTER,
                    guide.title(self.lang),
                    controls::font(20., true),
                    colors.ink,
                );
                if controls::button(
                    ui,
                    egui::Rect::from_center_size(
                        header.right_center() - egui::vec2(17., 0.),
                        egui::vec2(34., 34.),
                    ),
                    Icon::Clear,
                    "",
                    ["Fechar", "Close", "Закрыть"][self.lang],
                    controls::Tone::Quiet,
                    true,
                ) {
                    self.guide = None;
                }
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt(guide.title(self.lang))
                    .max_height((screen.height() - 108.).max(140.))
                    .show(ui, |ui| match guide {
                        Guide::Calls => calls(ui, self.lang),
                        Guide::Basics => {
                            self.memory_controls(ui);
                            if basics(ui, self.lang) {
                                self.guide = None;
                                self.background.open();
                            }
                        }
                    });
            });
    }
}

fn section(ui: &mut Ui, title: &str, body: &str) {
    let colors = crate::theme::colors(ui);
    ui.add_space(4.);
    ui.label(RichText::new(title).strong().color(colors.teal));
    ui.label(body);
}

#[cfg(target_os = "linux")]
fn calls(ui: &mut Ui, lang: usize) {
    let tr = |a: [&'static str; 3]| a[lang];
    section(
        ui,
        tr([
            "Para falar na chamada",
            "Speak in a call",
            "Разговор в звонке",
        ]),
        tr([
            "Antes de abrir o Aspa, execute aspa-mic start. Na versão portátil, use ./aspa-mic start na pasta do programa. No Aspa, escolha a saída Aspa_Output. Na chamada, use Aspa_Mic como microfone e os fones como saída.",
            "Before opening Aspa, run aspa-mic start. For the portable build, run ./aspa-mic start in the Aspa folder. Choose Aspa_Output in Aspa. In the call, use Aspa_Mic as the microphone and headphones as the speakers.",
            "Перед запуском Aspa выполните aspa-mic start. Для переносной версии выполните ./aspa-mic start в папке Aspa. В Aspa выберите выход Aspa_Output. Для звонка выберите микрофон Aspa_Mic и наушники.",
        ]),
    );
    section(
        ui,
        tr(["Legendas", "Captions", "Субтитры"]),
        tr([
            "Coloque o áudio para tocar e escolha o app ou navegador em Legendas. Som do PC capta tudo na saída padrão. Nesse modo, use outra saída para ouvir a tradução.",
            "Start playback and choose the app or browser in Captions. PC audio captures everything on the default output. Use another output to hear the translation.",
            "Включите звук и выберите приложение или браузер в разделе «Субтитры». В режиме «Звук ПК» Aspa слышит всё на основном выходе. Для перевода выберите другой выход.",
        ]),
    );
}

#[cfg(windows)]
fn calls(ui: &mut Ui, lang: usize) {
    let tr = |a: [&'static str; 3]| a[lang];
    section(
        ui,
        tr([
            "Legendas em chamadas e vídeos",
            "Follow a call or video",
            "Субтитры для звонков и видео",
        ]),
        tr([
            "Em Legendas, escolha Discord, Teams ou Slack. Para o Google Meet e vídeos, escolha o navegador. Som do PC inclui os outros aplicativos, menos o Aspa.",
            "In Captions, select Discord, Teams or Slack. For Google Meet and videos, select the browser. PC audio includes all apps except Aspa.",
            "В субтитрах выберите Discord, Teams или Slack. Для Google Meet и видео выберите браузер. Звук ПК включает все приложения, кроме Aspa.",
        ]),
    );
    section(
        ui,
        tr([
            "Para ouvir a tradução",
            "Listen to the translation",
            "Как услышать перевод",
        ]),
        tr([
            "Escolha os idiomas. Em Ouvir tradução, selecione seus fones ou deixe em Só texto. Clique em Iniciar.",
            "Choose both languages. Under Hear translation, select your headphones or leave Text only selected. Click Start.",
            "Выберите языки. В разделе «Озвучка» выберите наушники или оставьте «Только текст». Нажмите «Начать».",
        ]),
    );
    section(
        ui,
        tr([
            "Para falar na chamada",
            "Speak in the call",
            "Как говорить в звонке",
        ]),
        tr([
            "Instale o VB-CABLE e reinicie o Windows. No Aspa, escolha seu microfone e selecione CABLE Input em Saída de áudio. Mantenha o fone como saída padrão do PC.",
            "Install VB-CABLE and restart Windows. In Aspa, choose your microphone and set Audio output to CABLE Input. Keep your headphones as the default PC output.",
            "Установите VB-CABLE и перезагрузите Windows. В Aspa выберите микрофон и выход CABLE Input. Оставьте наушники выходом ПК по умолчанию.",
        ]),
    );
    section(
        ui,
        tr([
            "No app da chamada",
            "In your calling app",
            "В приложении для звонков",
        ]),
        tr([
            "Nas configurações de áudio da chamada, escolha CABLE Output como microfone e seus fones como saída. No Discord, abra Voz e vídeo. No Aspa, clique em Conversa ou digite e clique em Falar.",
            "In your call’s audio settings, choose CABLE Output as the microphone and headphones as the speakers. In Discord, open Voice & Video. In Aspa, click Auto or type a message and click Speak.",
            "В настройках звонка выберите микрофон CABLE Output и наушники. В Discord откройте «Голос и видео». В Aspa нажмите «Разговор» или введите текст и нажмите «Озвучить».",
        ]),
    );
}
fn basics(ui: &mut Ui, lang: usize) -> bool {
    let tr = |a: [&'static str; 3]| a[lang];
    section(
        ui,
        tr(["Escrever", "Typing", "Ввод текста"]),
        tr([
            "Digite a mensagem e clique em Traduzir para conferir o texto. Pressione Enter para ouvir a tradução ou Shift + Enter para pular uma linha.",
            "Type a message and click Translate to preview it. Press Enter to hear the translation or Shift + Enter for a new line.",
            "Введите сообщение и нажмите «Перевести». Нажмите Enter, чтобы услышать перевод, или Shift + Enter, чтобы начать новую строку.",
        ]),
    );
    section(
        ui,
        tr(["Falar pelo microfone", "Using the microphone", "Микрофон"]),
        tr([
            "Clique em Ditar, fale e clique em Concluir. Revise o texto antes de clicar em Falar. Em Conversa, o Aspa lê a tradução a cada pausa.",
            "Click Dictate, speak, then click Done. Check the text before you click Speak. In Auto mode, Aspa reads the translation each time you pause.",
            "Нажмите «Диктовка», произнесите фразу и нажмите «Готово». Проверьте текст перед озвучкой. В режиме «Разговор» Aspa читает перевод во время пауз.",
        ]),
    );
    section(
        ui,
        tr(["Em segundo plano", "In the background", "В фоновом режиме"]),
        #[cfg(target_os = "linux")]
        tr([
            "Minimize a janela para manter o microfone e as legendas em uso. Se houver um ícone na bandeja, use o menu para parar tudo ou sair.",
            "Minimize the window to keep the microphone and captions running. If you have a tray icon, use its menu to stop everything or quit.",
            "Сверните окно, чтобы микрофон и субтитры продолжали работать. Если есть значок в трее, через его меню можно всё остановить или выйти.",
        ]),
        #[cfg(windows)]
        tr([
            "Se o Aspa for para a bandeja, a gravação e as legendas continuam. Clique com o botão direito no ícone para parar tudo ou sair.",
            "If Aspa closes to the tray, recording and captions continue. Right-click the tray icon to stop everything or quit.",
            "При сворачивании в трей запись и субтитры продолжают работать. Щёлкните значок правой кнопкой мыши, чтобы всё остановить или выйти.",
        ]),
    );
    let settings = ui
        .button(tr([
            "Ajustar atalhos e segundo plano",
            "Shortcut and background settings",
            "Клавиши и фоновый режим",
        ]))
        .clicked();
    ui.separator();
    section(
        ui,
        tr(["Privacidade", "Privacy", "Конфиденциальность"]),
        tr([
            "O Aspa transcreve o áudio no seu PC. Para traduzir online ou usar a voz Google, envia o texto ao Google. Andrew e Brian usam a Microsoft. A opção Automática pode usar os dois serviços. A voz local funciona offline.",
            "Aspa transcribes audio on your computer. Google receives text for online translation and the Google voice. Microsoft receives text for Andrew and Brian. Automatic may use both services. The local voice works offline.",
            "Aspa распознаёт речь на компьютере. Для онлайн-перевода и голоса Google текст получает Google, для голосов Andrew и Brian — Microsoft. В режиме «Авто» возможны оба варианта. Местный голос работает без интернета.",
        ]),
    );
    settings
}
