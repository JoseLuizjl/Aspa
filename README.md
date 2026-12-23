# Aspa

Aspa translates speech and text between Portuguese, English and Russian. Use it to speak in a call, follow a conversation with captions or listen to a translated video. Other people in the call can use their usual app.

## Download

Choose a package for your computer. All three include the speech recognition model. You need an internet connection to translate new phrases and use online voices.

| System | Download |
| --- | --- |
| Windows 11 x64 | [Aspa-Windows-x64.zip](https://github.com/JoseLuizjl/Aspa/releases/latest/download/Aspa-Windows-x64.zip) |
| Debian 12 or Ubuntu 24.04, x86-64 | [aspa_0.2.0_amd64.deb](https://github.com/JoseLuizjl/Aspa/releases/download/v0.2.0/aspa_0.2.0_amd64.deb) |
| Linux x86-64, portable | [Aspa-Linux-x86_64.tar.gz](https://github.com/JoseLuizjl/Aspa/releases/latest/download/Aspa-Linux-x86_64.tar.gz) |

[Release notes and SHA-256 checksums](https://github.com/JoseLuizjl/Aspa/releases/latest). The **Source code** archives are for developers.

### Windows

Right-click the ZIP, choose **Extract All** and open **Aspa.exe** in the extracted folder. Keep the **recognition** folder next to it. Allow microphone access if you want to dictate or speak.

If Windows reports a missing MSVCP140, VCRUNTIME140 or VCOMP140 DLL, install the [Microsoft Visual C++ Redistributable for x64](https://aka.ms/vc14/vc_redist.x64.exe) and reopen Aspa.

You can try a translation or [caption a video](#caption-a-call-or-video) right away. To send your voice to a call, [set up the virtual microphone](#speak-in-a-call).

### Linux

On Debian 12 or Ubuntu 24.04, run this command from the download folder.

```sh
sudo apt install ./aspa_0.2.0_amd64.deb
```

Open Aspa from the applications menu or run `aspa` as your regular user.

For the **portable build**, extract `Aspa-Linux-x86_64.tar.gz` and run `./aspa` inside the `Aspa` folder. Keep `recognition` alongside it. You need glibc 2.36 or later, OpenGL, X11 or Wayland, DejaVu fonts, eSpeak NG and PulseAudio utilities 16 or later. Both Linux builds use PulseAudio or PipeWire with `pipewire-pulse`.

## Try a translation

Set **From** to **Português** and **To** to **English**. Type “Você me ouve?” and click **Translate**. The translation should read “Can you hear me?” Select your headphones as the audio output and press **Enter** to hear it.

- **F8** records up to 25 seconds of dictation. Press it again to finish, then edit the text before speaking.
- **F9** starts **Auto** mode. Speak into your microphone and pause between phrases. Aspa reads each translation aloud. Press **F9** again to stop.
- **Replay** repeats the translation without translating it again.
- **Shift + Enter** adds a line. **Esc** closes the open panel or cancels the current action.

Use the moon or sun next to the logo to switch themes. Aspa starts in light mode and remembers your choice.

Aspa follows your system language and defaults to English for other languages. **PT / EN / RU** changes the interface for this session. You choose speech and caption languages separately.

## Speak in a call

Use headphones so the microphone picks up only your voice. Set up the virtual audio device before opening Aspa.

- On **Windows**, download [VB-CABLE](https://vb-audio.com/Cable/), extract it and run VBCABLE_Setup_x64.exe as administrator. Click **Install Driver**, then restart Windows.
- On **Linux**, run `aspa-mic start`. For the portable build, run `./aspa-mic start` in the Aspa folder.

| Audio setting | Windows | Linux |
| --- | --- | --- |
| Microphone in Aspa | Your microphone | Your microphone |
| Audio output in Aspa | CABLE Input | Aspa_Output |
| Microphone in the call | CABLE Output | Aspa_Mic |
| Speakers in the call | Headphones | Headphones |

Press **F9** to talk, or type a message and click **Speak**. If people hear your original voice, check the microphone in the calling app.

On Linux, run `aspa-mic stop` or `./aspa-mic stop` after the call to remove the temporary devices. If you have no physical microphone, PulseAudio may pick **Aspa_Mic** as the default input while it exists.

## Caption a call or video

Tell everyone in the call before you start. Play the audio, open **Captions** and choose an **Audio source**.

| What you’re listening to | Source |
| --- | --- |
| Desktop call | Discord, Microsoft Teams or Slack |
| Google Meet, a web call or a video in a browser | Google Chrome, Microsoft Edge, Firefox, Brave or Opera |
| Another app or a local video player | PC audio |

For YouTube, select the browser playing the video. If you use Brave, choose **Brave** even if Chrome is also open.

Choose the spoken language and the language you want to read. Leave **Text only** selected or choose headphones under **Hear translation**. Click **Start**. The original audio keeps playing. Spoken captions use the voice settings from the main window.

Use **Collapse** to hide the audio and language controls. **Settings** brings them back. Scroll up to read earlier lines, then choose **Jump to latest** to follow new captions. With **Show original** on, longer phrases can appear as a local preview while the speaker is still talking. Aspa translates the completed phrase. A preview may change and stays out of history. If translation fails, the original appears with **Translation unavailable**.

Changing the source or output stops capture. Click **Start** again to resume. If the app closes, Aspa stops capture. It never switches to PC audio on its own. Closing the captions panel stops capture and clears the live view.

On **Windows**, browser capture includes all tabs and windows. Mute unrelated tabs. **PC audio** includes notifications and other apps but excludes Aspa.

On **Linux**, Aspa needs a single playback stream from the selected app and an audio server that supports stream monitoring. If several tabs have sound, leave just one playing. Restart captions if the app opens a new stream. **PC audio** includes everything on the default output, including Aspa. Use a separate output for spoken captions to avoid feedback. Some protected content blocks capture.

## History

Open **History** beside the info button in the main window. Search the original or translated text, filter by language and source, or switch between newest and oldest first. Conversation entries appear under both STT and TTS. Live captions have their own filter.

Click a phrase to select or deselect it. **Delete selected** removes the marked phrases, including selections hidden by a filter. **Delete all** asks for confirmation and clears all sources. Aspa keeps the last 80 entries in RAM until you quit. Deleting history leaves the translation and voice cache unchanged.

## Voices and privacy

Whisper transcribes audio on your computer. For translation between languages, Aspa first checks its dictionary and cache. It sends any remaining text to Google, including captions.

| Voice | How it works |
| --- | --- |
| Windows or eSpeak NG | Uses an installed voice on your computer. |
| Andrew or Brian | Sends text to Microsoft and keeps the selected voice for the whole message. |
| Google | Sends text to Google for speech. |
| Automatic | Tries Andrew for up to 1.2 seconds, then Google, then the local voice. After a failure, it skips Andrew for one minute. |

For offline use, select the local voice. You can read text in its original language or speak a translation already in the dictionary or cache. Online services use unofficial endpoints and may change or limit requests.

If you select Andrew or Brian directly, Aspa retries temporary connection failures up to three times within 12 seconds per segment. Playback starts when the first segment is ready. Aspa prepares the next one while you listen.

## Local memory

Click **i** in the bottom-right corner and expand **Local memory**. By default, Aspa keeps recent translations and generated speech in RAM until you quit.

- **Remember after closing Aspa** saves outgoing phrases, translations and generated speech on this computer. Microphone recordings and incoming captions stay out of this memory.
- **Pause until next launch** lets you work without reading or updating saved entries. Uncheck it to resume sooner.
- **Clear memory** deletes saved entries after confirmation. Turning off saving leaves existing files in place. Clearing the editor resets the message and session cache only.

The files are **unencrypted**. Leave saving off for sensitive conversations.

| System | Storage folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Aspa\memory` |
| Linux | `$XDG_DATA_HOME/aspa/memory` or `~/.local/share/aspa/memory` |

Each reused translation or voice segment counts as one hit. Translations require an exact match after text normalization, including both languages. Voice clips must match the text, language and voice. Aspa applies your speed, pitch and volume settings when it plays a clip.

The cache favors phrases you repeat or use together. It holds up to 512 items and 16 MiB of text and audio in RAM. SQLite uses up to 20 MiB for translations and 50 MiB for speech, including indexes. Temporary journals may use extra space. Aspa writes in the background and waits up to 25 ms for a lookup.

## Shortcuts and background use

Open **Shortcuts**, click an action, press the new combination and click **Save**. Use F1–F11 or combine Ctrl or Alt with a letter, number or Space. You can add Shift. Click **×** to remove a shortcut.

| Action | Windows | Linux |
| --- | --- | --- |
| Dictate | F8 | F8 |
| Start or stop Auto mode | F9 | F9 |
| Stop speech and captions | Ctrl + Alt + F10 | Ctrl + Shift + F10 |
| Show or hide Aspa | Ctrl + Alt + F9 | Ctrl + Shift + F9 |

On Windows and X11, shortcuts work in other apps by default. If another app already uses a combination, choose a different one. On Wayland, bring Aspa to the foreground first.

On **Windows**, closing the window sends Aspa to the tray by default. Active microphone capture and captions continue. Right-click the tray icon to stop everything or quit. Settings are in `%APPDATA%\Aspa\shortcuts.json`.

On **Linux**, minimize Aspa to keep it running. Desktops with a StatusNotifier tray also offer **Minimize on close**. Settings are in `$XDG_CONFIG_HOME/aspa/shortcuts.json` or `~/.config/aspa/shortcuts.json`.

## Troubleshooting

- **Aspa cannot hear you.** Check the selected microphone and system permissions. On Windows, extract the whole ZIP, including the recognition folder.
- **You see a translation but hear nothing.** Select your headphones as the output and try the local voice. When you select a virtual cable, sound goes to the call instead.
- **Captions stay blank.** Play the video or call first, select the app that plays the sound and click **Start** again. For Meet, select the browser.

## What the timers measure

**STT** shows how long it took to transcribe your speech. **Translation** times the text translation. **TTS** stops when the first audio segment is ready. These times exclude pauses, queueing, playback adjustments, buffering and delays in the call itself.

Aspa waits 180–260 ms for a pause in captions or 200–400 ms in conversation mode and splits continuous speech about every six seconds. It releases the microphone when you stop recording but keeps Whisper ready for up to 30 seconds. Captions use a separate process.

## Development

See [Build and test Aspa](BUILD.md) for source builds and [LICENSE](LICENSE) for the MIT license.
