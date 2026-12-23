use crate::memory::Memory;
use anyhow::{Context, Result, ensure};
use std::{
    io::Read,
    sync::Arc,
    time::{Duration, Instant},
};

pub const LANG: [&str; 3] = ["pt", "en", "ru"];
pub fn client() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(5))
        .build()
}
fn normalize(text: &str, lang: usize) -> String {
    let mut out = String::new();
    let mut start = None;
    for (i, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if c.is_alphabetic() {
            start.get_or_insert(i);
            continue;
        }
        if let Some(s) = start.take() {
            let w = &text[s..i];
            let blocked = |x: char| x.is_alphanumeric() || "@/_-".contains(x);
            let skip = text[..s]
                .chars()
                .next_back()
                .is_some_and(|x| blocked(x) || x == '.')
                || blocked(c);
            out.push_str(if skip {
                w
            } else {
                match (lang, w.to_lowercase().as_str()) {
                    (0, "vc") => "você",
                    (0, "vcs") => "vocês",
                    (0, "tbm") => "também",
                    (0, "nao") => "não",
                    (0, "agr") => "agora",
                    (0, "msg") => "mensagem",
                    (1, "brb") => "I'll be right back",
                    (1, "idk") => "I don't know",
                    (2, "спс") => "спасибо",
                    (2, "щас") => "сейчас",
                    (2, "пж") => "пожалуйста",
                    _ => w,
                }
            });
        }
        if i < text.len() {
            out.push(c);
        }
    }
    if out.encode_utf16().count() > 1000 {
        text.to_owned()
    } else {
        out
    }
}
fn key(s: &str) -> String {
    s.trim_end_matches(['?', '!', '.', '…'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn local(s: &str, from: usize, to: usize) -> Option<String> {
    let k = key(s);
    let alias = match (from, k.as_str()) {
        (
            0,
            "você consegue me ouvir"
            | "você tá me ouvindo"
            | "tá me ouvindo"
            | "você está me ouvindo"
            | "você me escuta"
            | "você consegue me escutar",
        )
        | (2, "ты слышишь меня") => Some(0),
        (1, "you're on mute") | (0, "você está no mudo") => Some(3),
        (0, "não te ouço") => Some(1),
        _ => None,
    };
    for (i, line) in include_str!("phrases.tsv").lines().enumerate() {
        let row: Vec<_> = line.split('\t').collect();
        if (alias == Some(i) || key(row[from]) == k) && (!s.ends_with('?') || row[0].ends_with('?'))
        {
            return Some(row[to].into());
        }
    }
    None
}
pub struct Translator {
    http: ureq::Agent,
    memory: Arc<Memory>,
}
impl Default for Translator {
    fn default() -> Self {
        Self::with_memory(Arc::default())
    }
}
impl Translator {
    pub(crate) fn with_memory(memory: Arc<Memory>) -> Self {
        Self {
            http: client(),
            memory,
        }
    }
    pub fn translate(&self, text: &str, from: usize, to: usize) -> Result<String> {
        let text = text.trim();
        ensure!(
            !text.is_empty() && text.encode_utf16().count() <= 1000 && from < 3 && to < 3,
            "Invalid message"
        );
        if from == to {
            return Ok(text.into());
        }
        let text = normalize(text, from);
        if let Some(t) = local(&text, from, to) {
            return Ok(t);
        }
        let k = format!("tr:{from}:{to}:{text}");
        if let Some(t) = self.memory.translation(&k) {
            return Ok(t);
        }
        let start = Instant::now();
        let response = self
            .http
            .get("https://translate.googleapis.com/translate_a/single")
            .query("client", "gtx")
            .query("dt", "t")
            .query("sl", LANG[from])
            .query("tl", LANG[to])
            .query("q", &text)
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(429, _) => crate::issue::Issue::RateLimit,
                _ => crate::issue::Issue::Translation,
            })?;
        let data: serde_json::Value =
            serde_json::from_reader(response.into_reader().take(512 * 1024))?;
        let mut result = String::new();
        for row in data[0].as_array().context("Missing translation")? {
            result.push_str(row[0].as_str().context("Invalid translation")?);
        }
        ensure!(
            !result.trim().is_empty() && result.encode_utf16().count() <= 5000,
            "Invalid translation length"
        );
        self.memory
            .remember_translation(k, result.clone(), start.elapsed().as_millis() as u64);
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions() {
        let t = Translator::default();
        for line in include_str!("phrases.tsv").lines() {
            let r: Vec<_> = line.split('\t').collect();
            assert_eq!(r.len(), 3);
            for i in 0..3 {
                for j in 0..3 {
                    assert_eq!(local(r[i], i, j).unwrap(), r[j]);
                }
            }
        }
        assert_eq!(
            t.translate("vc me ouve?", 0, 1).unwrap(),
            "Can you hear me?"
        );
        assert!(local("Não vc me ouve?", 0, 1).is_none());
        assert_eq!(normalize("@vc /vc vc", 0), "@vc /vc você");
        assert!(t.translate(&"😀".repeat(501), 1, 1).is_err());
    }
}
