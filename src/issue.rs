use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    SelectMic,
    SelectOutput,
    CaptionOutput,
    #[cfg(target_os = "linux")]
    MonitorOutput,
    CaptionVoice,
    Mic,
    MicLost,
    Devices,
    Playback,
    Silence,
    Runtime,
    Decode,
    Timeout,
    AppClosed,
    MultipleApps,
    CaptureLost,
    DiscordClosed,
    DiscordLost,
    Backlog,
    CaptionBacklog,
    Translation,
    RateLimit,
    Speech,
    MicrosoftVoice,
    MicrosoftTimeout,
    LocalVoice,
    LocalSpeech,
    TooLong,
    Reset,
    Unknown,
}

impl Issue {
    pub fn from_error(error: &anyhow::Error) -> Self {
        error
            .downcast_ref::<Self>()
            .copied()
            .unwrap_or(Self::Unknown)
    }

    // Keep more specific causes such as a missing voice or a rate limit.
    pub fn wrap(self, error: anyhow::Error) -> anyhow::Error {
        if error.is::<Self>() {
            error
        } else {
            error.context(self)
        }
    }

    pub fn message(self, lang: usize) -> &'static str {
        (match self {
            Self::SelectMic => [
                "Escolha um microfone.",
                "Choose a microphone to speak into.",
                "Выберите микрофон для записи.",
            ],
            Self::CaptionVoice => [
                "A tradução ficou sem áudio. Escolha outra voz ou Só texto e clique em Iniciar.",
                "Aspa couldn’t read the translation aloud. Choose another voice or Text only, then click Start.",
                "Не удалось озвучить перевод. Выберите другой голос или «Только текст» и нажмите «Начать».",
            ],
            #[cfg(target_os = "linux")]
            Self::MonitorOutput => [
                "Para evitar eco, escolha Só texto ou use outra saída para ouvir a tradução.",
                "To avoid feedback, choose Text only or listen on another output.",
                "Чтобы избежать эха, выберите «Только текст» или другое устройство вывода.",
            ],
            Self::CaptionOutput => [
                "Confira a saída em Ouvir tradução. Escolha outro dispositivo ou Só texto.",
                "Check the caption audio output. Choose another device or Text only.",
                "Проверьте устройство озвучки. Выберите другое устройство или «Только текст».",
            ],
            Self::SelectOutput => [
                "Escolha uma saída de áudio para ouvir a tradução.",
                "Choose a device under Audio output.",
                "Выберите устройство в поле «Выход звука».",
            ],
            #[cfg(target_os = "linux")]
            Self::Mic => [
                "Confira o microfone e as permissões de áudio no Linux.",
                "Check your microphone and audio permissions on Linux.",
                "Проверьте микрофон и разрешения на доступ к звуку в Linux.",
            ],
            #[cfg(windows)]
            Self::Mic => [
                "O Aspa não conseguiu acessar o microfone. Confira as permissões do Windows ou escolha outro.",
                "Aspa can’t access this microphone. Check Windows permissions or choose another mic.",
                "Нет доступа к микрофону. Проверьте разрешения в Windows или выберите другой микрофон.",
            ],
            Self::MicLost => [
                "O microfone parou de responder. Reconecte-o e atualize a lista.",
                "The microphone stopped responding. Reconnect it and refresh the device list.",
                "Микрофон не отвечает. Подключите его заново и обновите список устройств.",
            ],
            #[cfg(target_os = "linux")]
            Self::Devices => [
                "Confira se o PulseAudio ou o pipewire-pulse está ativo e se o pactl está instalado.",
                "Check that PulseAudio or pipewire-pulse is running and pactl is installed.",
                "Проверьте, что запущен PulseAudio или pipewire-pulse и установлен pactl.",
            ],
            #[cfg(windows)]
            Self::Devices => [
                "Confira se os dispositivos de áudio estão conectados e atualize a lista.",
                "Can’t list audio devices. Check the connections and refresh the list.",
                "Не удалось получить список аудиоустройств. Проверьте подключение и обновите список.",
            ],
            Self::Playback => [
                "Não saiu som. Confira a saída de áudio ou escolha outra e clique em Repetir.",
                "Playback failed. Check your audio output or choose another one, then click Replay.",
                "Нет звука. Проверьте выход звука или выберите другой и нажмите «Повтор».",
            ],
            Self::Silence => [
                "O Aspa não detectou sua voz. Veja se o microfone está no mudo e tente de novo.",
                "No speech detected. Check your mic and try dictating again.",
                "Речь не слышна. Проверьте микрофон и повторите диктовку.",
            ],
            #[cfg(target_os = "linux")]
            Self::Runtime => [
                "O reconhecimento de voz não iniciou. Confira se a pasta recognition está ao lado do Aspa e se aspa-engine tem permissão de execução.",
                "Speech recognition couldn’t start. Check that the recognition folder is next to Aspa and that aspa-engine can run.",
                "Не удалось запустить распознавание речи. Проверьте, что папка recognition находится рядом с Aspa и у aspa-engine есть права на запуск.",
            ],
            #[cfg(windows)]
            Self::Runtime => [
                "O reconhecimento de voz não iniciou. Extraia o ZIP inteiro, inclusive a pasta recognition.",
                "Speech recognition won’t start. Extract the entire ZIP, including the recognition folder.",
                "Не удалось запустить распознавание речи. Распакуйте весь ZIP вместе с папкой recognition.",
            ],
            Self::Decode => [
                "A transcrição falhou. Tente de novo. Se o problema continuar, reinicie o Aspa.",
                "Couldn’t transcribe the audio. Try again. If it keeps happening, reopen Aspa.",
                "Не удалось распознать речь. Повторите попытку. Если ошибка повторится, перезапустите Aspa.",
            ],
            Self::Timeout => [
                "A transcrição demorou demais. Tente de novo com uma frase mais curta.",
                "Transcription took too long. Try a shorter phrase.",
                "Распознавание затянулось. Попробуйте фразу покороче.",
            ],
            #[cfg(target_os = "linux")]
            Self::AppClosed | Self::DiscordClosed => [
                "Reproduza o áudio no app ou navegador escolhido e clique em Iniciar.",
                "Start playing audio in the selected app or browser, then click Start.",
                "Включите звук в выбранном приложении или браузере и нажмите «Начать».",
            ],
            #[cfg(windows)]
            Self::AppClosed => [
                "Abra o aplicativo escolhido ou selecione o navegador em que o áudio está tocando.",
                "Open the selected app or choose the browser playing the audio.",
                "Откройте выбранное приложение или выберите браузер, в котором играет звук.",
            ],
            #[cfg(target_os = "linux")]
            Self::MultipleApps => [
                "O app tem mais de uma fonte de áudio. Deixe só uma tocando ou escolha Som do PC.",
                "This app has multiple audio streams. Keep one playing or choose PC audio.",
                "В приложении несколько аудиопотоков. Оставьте один или выберите «Звук ПК».",
            ],
            #[cfg(windows)]
            Self::MultipleApps => [
                "O mesmo app está aberto mais de uma vez. Feche as outras cópias ou escolha Som do PC.",
                "More than one copy of the app is running. Close the others or choose PC audio.",
                "Запущено несколько копий приложения. Закройте лишние или выберите «Звук ПК».",
            ],
            Self::CaptureLost => [
                "A captura de áudio parou. Confira a fonte e clique em Iniciar de novo.",
                "Audio capture stopped. Check the source and click Start again.",
                "Захват звука остановлен. Проверьте источник и нажмите «Начать».",
            ],
            #[cfg(windows)]
            Self::DiscordClosed => [
                "Abra o Discord no PC. Se usa a versão web, escolha o navegador como fonte.",
                "Open Discord on your PC. For Discord on the web, choose your browser as the source.",
                "Откройте Discord на ПК. Для веб-версии выберите браузер как источник.",
            ],
            Self::DiscordLost => [
                "O Aspa perdeu o áudio do Discord. Confira se a chamada continua aberta e clique em Iniciar.",
                "Aspa lost the Discord audio. Check that the call is still active and click Start.",
                "Пропал звук Discord. Убедитесь, что звонок продолжается, и нажмите «Начать».",
            ],
            Self::Backlog => [
                "A tradução não acompanhou a fala. Reinicie o modo Conversa e faça pausas entre as frases.",
                "Translation fell behind. Restart Auto mode and pause between phrases.",
                "Перевод не успевает за речью. Снова включите режим «Разговор» и делайте паузы между фразами.",
            ],
            Self::CaptionBacklog => [
                "As legendas ficaram atrasadas. Clique em Iniciar para continuar do ponto atual.",
                "Captions fell behind. Click Start to resume from the current position.",
                "Субтитры отстали и остановились. Нажмите «Начать», чтобы продолжить с текущего момента.",
            ],
            Self::Translation => [
                "A tradução falhou. Confira sua conexão com a internet e tente de novo.",
                "Couldn’t translate the message. Check your connection and try again.",
                "Не удалось перевести сообщение. Проверьте подключение к интернету и повторите попытку.",
            ],
            Self::RateLimit => [
                "O Google limitou as traduções por enquanto. Aguarde um pouco e tente de novo.",
                "Google received too many translation requests. Wait a moment and try again.",
                "Слишком много запросов к Google Переводчику. Подождите немного и повторите попытку.",
            ],
            Self::Speech => [
                "O Aspa não conseguiu gerar o áudio. Confira a conexão ou escolha outra voz e clique em Repetir.",
                "Aspa couldn’t generate audio. Check your connection or choose a different voice, then click Replay.",
                "Не удалось озвучить текст. Проверьте подключение или выберите другой голос и нажмите «Повтор».",
            ],
            Self::MicrosoftVoice => [
                "A Microsoft não enviou o áudio. Clique em Repetir ou escolha outra voz.",
                "Microsoft didn’t return audio. Click Replay or choose another voice.",
                "От Microsoft не пришёл звук. Нажмите «Повтор» или выберите другой голос.",
            ],
            Self::MicrosoftTimeout => [
                "A voz da Microsoft demorou para responder. Confira a conexão e clique em Repetir.",
                "Microsoft speech timed out. Check your connection and click Replay.",
                "Сервис речи Microsoft не ответил вовремя. Проверьте подключение и нажмите «Повтор».",
            ],
            #[cfg(target_os = "linux")]
            Self::LocalVoice | Self::LocalSpeech => [
                "Instale o eSpeak NG para usar a voz local nesse idioma ou escolha outra voz.",
                "Install eSpeak NG for local speech in this language or choose another voice.",
                "Для этого языка установите eSpeak NG или выберите другой голос.",
            ],
            #[cfg(windows)]
            Self::LocalVoice => [
                "Escolha outra voz ou instale uma voz para esse idioma no Windows.",
                "No Windows voice is installed for this language. Choose a different voice or install one in Windows.",
                "Для этого языка в Windows нет голоса. Выберите другой голос или установите нужный в Windows.",
            ],
            #[cfg(windows)]
            Self::LocalSpeech => [
                "O Windows não conseguiu ler o texto. Escolha outra voz e clique em Repetir.",
                "Windows couldn’t read the text aloud. Choose another voice and click Replay.",
                "Windows не удалось озвучить текст. Выберите другой голос и нажмите «Повтор».",
            ],
            Self::TooLong => [
                "A mensagem passou de 1.000 caracteres. Divida o texto em partes menores.",
                "The message is over 1,000 characters. Split it into shorter messages.",
                "В сообщении больше 1000 символов. Разделите текст на части.",
            ],
            Self::Reset => [
                "Não foi possível reiniciar os serviços de voz e tradução. Encerre o Aspa e abra de novo.",
                "Aspa couldn’t restart speech and translation. Quit Aspa and open it again.",
                "Не удалось перезапустить озвучку и перевод. Выйдите из Aspa и откройте приложение снова.",
            ],
            Self::Unknown => [
                "Tente de novo. Se o erro continuar, feche e reabra o Aspa.",
                "Try again. If the error persists, quit Aspa and reopen it.",
                "Попробуйте ещё раз. Если ошибка повторится, перезапустите Aspa.",
            ],
        })[lang]
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message(1))
    }
}
impl std::error::Error for Issue {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_details_never_become_user_messages() {
        let raw = anyhow::anyhow!("OS error 123 / internal details");
        assert_eq!(Issue::from_error(&raw), Issue::Unknown);
        let error = Issue::Speech.wrap(raw.context(Issue::LocalVoice));
        let issue = Issue::from_error(&error);
        assert_eq!(issue, Issue::LocalVoice);
        assert!(issue.message(0).contains("idioma"));
        assert!(issue.message(1).contains("language"));
        assert!(issue.message(2).contains("языка"));
        for lang in 0..3 {
            assert!(!issue.message(lang).contains("123"));
        }
    }
}
