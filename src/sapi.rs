use crate::audio::Clip;
use anyhow::{Context, Result, ensure};
use windows::{
    Win32::{
        Media::{
            Audio::WAVEFORMATEX,
            Speech::{
                ISpObjectTokenCategory, ISpStream, ISpVoice, SPCAT_VOICES, SPF_IS_NOT_XML,
                SpObjectTokenCategory, SpStream, SpVoice,
            },
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, STREAM_SEEK_SET,
        },
        UI::Shell::SHCreateMemStream,
    },
    core::{HSTRING, PCWSTR, w},
};
const WAVE_FORMAT: windows::core::GUID =
    windows::core::GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        // Each synthesis thread balances its own successful CoInitializeEx.
        unsafe {
            CoUninitialize();
        }
    }
}
pub fn speak(text: &str, lang: usize) -> Result<Clip> {
    ensure!(!text.contains('\0'), "Invalid speech text");
    let langs: &[PCWSTR] = match lang {
        0 => &[w!("Language=416"), w!("Language=816")],
        1 => &[
            w!("Language=409"),
            w!("Language=809"),
            w!("Language=C09"),
            w!("Language=1009"),
        ],
        2 => &[w!("Language=419")],
        _ => anyhow::bail!("Invalid speech language"),
    };
    let format = WAVEFORMATEX {
        wFormatTag: 1,
        nChannels: 1,
        nSamplesPerSec: 16000,
        nAvgBytesPerSec: 32000,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // All interfaces remain on this worker. Synchronous Speak finishes before
    // the buffer is rewound and read, and no system audio endpoint is opened.
    let buf = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _com = Com;
        let cat: ISpObjectTokenCategory =
            CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_INPROC_SERVER)?;
        cat.SetId(SPCAT_VOICES, false)?;
        let mut found = None;
        for &language in langs {
            let tokens = cat.EnumTokens(language, PCWSTR::null())?;
            let mut count = 0;
            tokens.GetCount(&mut count)?;
            if count > 0 {
                found = Some(tokens.Item(0)?);
                break;
            }
        }
        let token = found.context(crate::issue::Issue::LocalVoice)?;
        let synth: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_INPROC_SERVER)?;
        synth.SetVoice(&token)?;
        let audio: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_INPROC_SERVER)?;
        let mem = SHCreateMemStream(None).context("Cannot create audio buffer")?;
        audio.SetBaseStream(&mem, &WAVE_FORMAT, &format)?;
        synth.SetOutput(&audio, false)?;
        synth.Speak(&HSTRING::from(text), SPF_IS_NOT_XML.0 as u32, None)?;
        let mut end = 0;
        mem.Seek(
            0,
            windows::Win32::System::Com::STREAM_SEEK_END,
            Some(&mut end),
        )?;
        ensure!(end > 0 && end <= 32000 * 90, "Invalid Windows speech size");
        mem.Seek(0, STREAM_SEEK_SET, None)?;
        let mut buf = vec![0u8; end as usize];
        let mut read = 0;
        mem.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read))
            .ok()?;
        ensure!(read as usize == buf.len(), "Truncated Windows speech");
        buf
    };
    let samples = buf
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
        .collect::<Vec<_>>()
        .into();
    Ok(Clip {
        samples,
        rate: 16000,
    })
}
