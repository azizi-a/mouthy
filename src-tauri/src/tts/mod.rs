//! Speech synthesis: text preparation and the two backends.

pub mod catalog;
pub mod download;
#[cfg(test)]
mod english_checks;
mod english_rules;
mod english_words;
pub mod espeak;
pub mod http;
#[cfg(test)]
mod hyphen_line_end_tests;
mod ja;
pub mod ja_dictionary;
pub mod local;
mod supplement;
pub mod text;
#[cfg(test)]
mod text_fuzz_tests;
pub mod voice;
mod zh;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Both backends produce mono audio at Kokoro's native rate.
pub const SAMPLE_RATE: u32 = 24_000;

/// Where a speech session's audio comes from, decided from the settings when
/// it starts.
pub enum Backend {
    Http { base_url: String, voice: String },
    Local(local::ModelFiles),
}

impl Backend {
    /// The longest sentence of `text` one request gets before it is cut.
    pub fn max_chunk_chars(&self, text: &str) -> usize {
        match self {
            Backend::Http { .. } => http::MAX_CHUNK_CHARS,
            Backend::Local(files) => files.max_chunk_chars(text),
        }
    }

    /// The notice to show instead of reading `text`, when this backend cannot.
    pub fn refuses(&self, text: &str) -> Option<String> {
        match self {
            Backend::Http { .. } => None,
            Backend::Local(files) => files.refuses(text),
        }
    }

    /// Readies the backend on the synth thread. `stop` cuts a local inference
    /// short.
    pub fn open(self, stop: &Arc<AtomicBool>) -> Result<Synth, String> {
        match self {
            Backend::Http { base_url, voice } => Ok(Synth::Http {
                client: http::client(),
                base_url,
                voice,
            }),
            Backend::Local(files) => local::open(&files, stop).map(Synth::Local),
        }
    }
}

/// A backend ready to synthesise, owned by the synth thread for one session.
pub enum Synth {
    Http {
        client: reqwest::Client,
        base_url: String,
        voice: String,
    },
    Local(local::Loaded),
}
