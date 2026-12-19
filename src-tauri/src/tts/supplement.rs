//! Word forms misaki-rs 0.6 read from its lexicons and 0.12's lack (names
//! such as Paul and Kevin, "copied", "struct"): 0.6's readings, rewritten in
//! 0.12's symbols, join the silver lexicon, so misaki's own stress, plural and
//! possessive rules apply to them. A word 0.12 has is never replaced.
//! `write_the_supplements` rebuilds the data files from misaki-rs 0.6.0.

use super::local::Dialect;
use flate2::read::GzDecoder;
use log::warn;
use misaki_rs::lexicon::{Lexicon, PhonemeEntry};
use std::io::Read;

/// `word<TAB>phonemes` lines, gzipped.
const BRITISH: &[u8] = include_bytes!("data/supplement-gb.tsv.gz");
const AMERICAN: &[u8] = include_bytes!("data/supplement-us.tsv.gz");

/// Adds the dialect's words to `lexicon`.
pub(super) fn add(lexicon: &mut Lexicon, dialect: Dialect) {
    let Some(text) = words(dialect) else {
        return;
    };
    lexicon.silvers.reserve(text.len() / 28);
    for line in text.lines() {
        let Some((word, phonemes)) = line.split_once('\t') else {
            continue;
        };
        if lexicon.golds.contains_key(word) {
            continue;
        }
        lexicon
            .silvers
            .entry(word.to_string())
            .or_insert_with(|| PhonemeEntry::Simple(phonemes.to_string()));
    }
}

fn words(dialect: Dialect) -> Option<String> {
    let data = match dialect {
        Dialect::British => BRITISH,
        Dialect::American => AMERICAN,
    };
    let mut text = String::new();
    match GzDecoder::new(data).read_to_string(&mut text) {
        Ok(_) => Some(text),
        Err(e) => {
            warn!("The supplementary English lexicon could not be read: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::local::in_vocab;
    use flate2::{Compression, GzBuilder};
    use misaki_rs::G2P;
    use sha2::{Digest, Sha256};
    use std::collections::HashMap;
    use std::io::Write;
    use std::path::PathBuf;

    #[test]
    fn every_supplement_symbol_is_in_the_vocab() {
        for dialect in [Dialect::British, Dialect::American] {
            let text = words(dialect).unwrap();
            for line in text.lines() {
                let (word, phonemes) = line.split_once('\t').unwrap();
                assert!(phonemes.chars().all(in_vocab), "{word}: {phonemes}");
            }
        }
    }

    #[test]
    fn supplement_words_take_misakis_endings() {
        let mut g2p = G2P::new(Dialect::British.language());
        add(&mut g2p.lexicon, Dialect::British);
        let (phonemes, _) = g2p.g2p("Paul's struct was copied.").unwrap();
        assert_eq!(phonemes, "pˈɔːlz stɹˈʌkt wɒz kˈɒpɪd.");
    }

    /// misaki-rs 0.6.0's lexicons, by sha256, as published on crates.io
    /// (`misaki-rs-0.6.0.crate`, sha256 e868d9d0…ff04, Mouthy's Cargo.lock up to 0.6.0).
    const SOURCES: &[(&str, &str)] = &[
        (
            "gb_gold.json",
            "b94f2eb6f5cbf2a742805f19048797b1ba39d0a6e36d223e393a7d4b4a0bc0ac",
        ),
        (
            "gb_silver.json",
            "3853ea39faedf4bc180d1cb43b61f6c90573f73eb91292fba41636267f8e4e89",
        ),
        (
            "us_gold.json",
            "bb83c899d8dbfa160fa05661bea052bacfeece9b639851662334e85002ee8ad9",
        ),
        (
            "us_silver.json",
            "57cae2a1a9d73ce219ad9142b0d904914a0228cb1babce20e5bfd4e1b1307ee4",
        ),
    ];

    /// 0.6 writes diphthongs and affricates as eSpeak does, tied with U+200D.
    const TIES: &[(&str, &str)] = &[
        ("e\u{200d}ɪ", "A"),
        ("a\u{200d}ɪ", "I"),
        ("a\u{200d}ʊ", "W"),
        ("ɔ\u{200d}ɪ", "Y"),
        ("d\u{200d}ʒ", "ʤ"),
        ("t\u{200d}ʃ", "ʧ"),
        ("ə\u{200d}l", "ᵊl"),
        ("ɬ", "l"),
    ];
    const BRITISH_TIES: &[(&str, &str)] = &[
        ("ə\u{200d}ʊ", "Q"),
        ("i\u{200d}ə", "ɪə"),
        ("e\u{200d}ə", "ɛː"),
    ];
    /// In order: a rhotic `ɜː` keeps its r, then every other length mark goes,
    /// and r-coloured vowels are written as misaki writes them.
    const AMERICAN_TIES: &[(&str, &str)] = &[
        ("o\u{200d}ʊ", "O"),
        ("ɜː\u{200d}ɹ", "ɜɹ"),
        ("ː\u{200d}ɹ", "ɹ"),
        ("ɜː", "ɜɹ"),
        ("ɚɹ", "əɹ"),
        ("ɚ", "əɹ"),
        ("ː", ""),
        ("n\u{329}", "ᵊn"),
    ];
    /// Symbols of other languages' words, as the nearest English ones.
    const FOREIGN: &[(&str, &str)] = &[
        ("r", "ɹ"),
        ("x", "k"),
        ("ʲ", ""),
        ("\u{303}", ""),
        ("\u{329}", ""),
        ("ç", "h"),
        ("ɐ", "ə"),
    ];
    const VOWELS: &str = "AIOQWYaeiouæɑɒɔəɛɜɪʊʌᵻᵊ";

    /// 0.6's `phonemes` in 0.12's symbols.
    fn normalise(phonemes: &str, dialect: Dialect) -> String {
        let rows = match dialect {
            Dialect::British => BRITISH_TIES,
            Dialect::American => AMERICAN_TIES,
        };
        let untied = TIES
            .iter()
            .chain(rows)
            .chain(FOREIGN)
            .fold(phonemes.to_string(), |p, (from, to)| p.replace(from, to))
            .replace('\u{200d}', "");
        match dialect {
            Dialect::British => non_rhotic(&untied.replace('ʔ', "t")),
            Dialect::American => untied.replace("ɹɹ", "ɹ"),
        }
    }

    /// British English says an r only before a vowel.
    fn non_rhotic(phonemes: &str) -> String {
        let chars: Vec<char> = phonemes.chars().collect();
        let before_vowel = |i: usize| {
            chars[i + 1..]
                .iter()
                .find(|c| !matches!(c, 'ˈ' | 'ˌ'))
                .is_some_and(|c| VOWELS.contains(*c))
        };
        chars
            .iter()
            .enumerate()
            .filter(|&(i, &c)| c != 'ɹ' || before_vowel(i))
            .map(|(_, &c)| c)
            .collect()
    }

    /// Rebuilds the data files from misaki-rs 0.6.0's `data` folder:
    /// `MOUTHY_MISAKI_06_DATA=<…/misaki-rs-0.6.0/data> cargo test -- --ignored write_the_supplements`.
    #[test]
    #[ignore = "rewrites the supplement data files"]
    fn write_the_supplements() {
        let source = PathBuf::from(std::env::var("MOUTHY_MISAKI_06_DATA").unwrap());
        for (file, sha256) in SOURCES {
            let digest = Sha256::digest(std::fs::read(source.join(file)).unwrap());
            assert_eq!(format!("{digest:x}"), *sha256, "{file}");
        }
        for (dialect, name) in [(Dialect::British, "gb"), (Dialect::American, "us")] {
            let read = |table: &str| -> HashMap<String, PhonemeEntry> {
                let path = source.join(format!("{name}_{table}.json"));
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
            };
            let (gold, silver) = (read("gold"), read("silver"));
            let mut candidates: Vec<&String> = gold
                .keys()
                .chain(silver.keys())
                .filter(|w| {
                    w.chars().all(|c| c.is_ascii_alphabetic() || c == '\'')
                        && w.chars().any(|c| c.is_ascii_alphabetic())
                })
                .collect();
            candidates.sort();
            candidates.dedup();
            let unread = unread_by_0_12(&candidates, dialect);
            let mut tsv = String::new();
            for word in unread {
                let entry = gold.get(word).or_else(|| silver.get(word)).unwrap();
                let PhonemeEntry::Simple(phonemes) = entry else {
                    panic!("{word} has readings by tag");
                };
                tsv.push_str(&format!("{word}\t{}\n", normalise(phonemes, dialect)));
            }
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tts/data/");
            let file = std::fs::File::create(format!("{path}supplement-{name}.tsv.gz")).unwrap();
            let mut gz = GzBuilder::new().mtime(0).write(file, Compression::best());
            gz.write_all(tsv.as_bytes()).unwrap();
            gz.finish().unwrap();
        }
    }

    /// The words 0.12, without a fallback, reads as `❓` on their own.
    fn unread_by_0_12<'a>(words: &[&'a String], dialect: Dialect) -> Vec<&'a String> {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        std::thread::scope(|scope| {
            words
                .chunks(words.len().div_ceil(threads))
                .map(|chunk| {
                    scope.spawn(move || {
                        let g2p = G2P::new(dialect.language());
                        chunk
                            .iter()
                            .copied()
                            .filter(|w| g2p.g2p(w).unwrap().0.contains('❓'))
                            .collect::<Vec<_>>()
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .collect()
        })
    }
}
