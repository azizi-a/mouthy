//! Word forms misaki-rs 0.6 read from its lexicons and 0.12's lack (names
//! such as Paul and Kevin, "copied", "struct"): 0.6's readings, rewritten in
//! 0.12's symbols, join the silver lexicon, so misaki's own stress, plural and
//! possessive rules apply to them. No entry changes how 0.12 reads any word in
//! the probe set `write_the_supplements` checks: misaki tries a word's shortest
//! stem first, so "passe" would read "passed" as pˈast. Such words are read only
//! whole, by Mouthy, before misaki.
//! `write_the_supplements` rebuilds the data files from misaki-rs 0.6.0.

use super::local::Dialect;
use flate2::read::GzDecoder;
use log::warn;
use misaki_rs::lexicon::{Lexicon, PhonemeEntry};
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

/// `word<TAB>phonemes` lines, gzipped.
const BRITISH: &[u8] = include_bytes!("data/supplement-gb.tsv.gz");
const AMERICAN: &[u8] = include_bytes!("data/supplement-us.tsv.gz");
/// `word<TAB>phonemes` lines of the words read only whole.
const BRITISH_WHOLE: &str = include_str!("data/whole-words-gb.tsv");
const AMERICAN_WHOLE: &str = include_str!("data/whole-words-us.tsv");

/// 0.6's reading of `word` as written, when it is one the silver lexicon
/// leaves out.
pub(super) fn whole_word(word: &str, dialect: Dialect) -> Option<&'static str> {
    static BRITISH_WORDS: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    static AMERICAN_WORDS: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let (table, text) = match dialect {
        Dialect::British => (&BRITISH_WORDS, BRITISH_WHOLE),
        Dialect::American => (&AMERICAN_WORDS, AMERICAN_WHOLE),
    };
    table
        .get_or_init(|| text.lines().filter_map(|l| l.split_once('\t')).collect())
        .get(word)
        .copied()
}

/// Adds the dialect's words to `lexicon`.
pub(super) fn add(lexicon: &mut Lexicon, dialect: Dialect) {
    if let Some(text) = words(dialect) {
        insert(lexicon, &text);
    }
}

fn insert(lexicon: &mut Lexicon, text: &str) {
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
    use crate::tts::english_checks::corpora;
    use crate::tts::local::in_vocab;
    use flate2::{Compression, GzBuilder};
    use misaki_rs::G2P;
    use sha2::{Digest, Sha256};
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    use std::io::Write;
    use std::path::PathBuf;
    use unicode_normalization::UnicodeNormalization;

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

    /// Words misaki-rs 0.12 reads through its stem rules, which a supplement
    /// entry would hijack as a shorter stem ("passe" for "passed").
    const STEMMED: &[&str] = &[
        "passed",
        "exited",
        "enrolled",
        "halted",
        "patented",
        "fantasies",
        "signifies",
        "academies",
        "subsidiaries",
        "underwriting",
        "carries",
        "finalising",
        "personalising",
        "arsing",
    ];

    #[test]
    fn the_supplement_changes_no_word_0_12_reads() {
        for dialect in [Dialect::British, Dialect::American] {
            let plain = G2P::new(dialect.language());
            let mut with = G2P::new(dialect.language());
            add(&mut with.lexicon, dialect);
            for word in STEMMED {
                let (expected, _) = plain.g2p(word).unwrap();
                let (read, _) = with.g2p(word).unwrap();
                assert_eq!(read, expected, "{dialect:?}: {word}");
            }
        }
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

    /// The system word list the generator probes with (macOS's `web2`).
    const WORD_LIST: (&str, &str) = (
        "/usr/share/dict/words",
        "be41ad97963bf8dabedd5871d5d691596175269d540956b0f9965a885c2bbab9",
    );
    /// The corpora's words, sorted, one per line.
    const CORPORA_WORDS: &str = "4af6579226c696378f5a30b66d06331af173424507a6a6da8b1e43efb226ed93";
    /// What the generator writes, before gzip, whose bytes vary with flate2.
    const DATA: &[(&str, &str)] = &[
        (
            "supplement-gb",
            "afbc1df59d01f83d796fad09ece826b93a1885b29ebd9cc393330142c9b9c658",
        ),
        (
            "supplement-us",
            "adca55a7a60cc142fda96e734e255030dde26631739a51e9693a5104f8ff9cf5",
        ),
        (
            "whole-words-gb",
            "0b6834206a3a9fb72620cf898328c4e5a5d1ef3856dd4395771b9251d021b544",
        ),
        (
            "whole-words-us",
            "0beefd60f061d140db603d770eabdf41791b49dafa869e5674f2a2ff4b08d22a",
        ),
    ];

    fn pinned(file: &str) -> &'static str {
        DATA.iter().find(|(f, _)| *f == file).unwrap().1
    }

    #[test]
    fn the_data_is_what_the_generator_wrote() {
        for (dialect, name) in [(Dialect::British, "gb"), (Dialect::American, "us")] {
            let digest = Sha256::digest(words(dialect).unwrap());
            assert_eq!(format!("{digest:x}"), pinned(&format!("supplement-{name}")));
            let whole = match dialect {
                Dialect::British => BRITISH_WHOLE,
                Dialect::American => AMERICAN_WHOLE,
            };
            let digest = Sha256::digest(whole);
            assert_eq!(
                format!("{digest:x}"),
                pinned(&format!("whole-words-{name}"))
            );
        }
    }

    /// The forms of a whole word Mouthy reads: as written, and capitalised
    /// when written in lowercase.
    fn whole_forms(word: &str) -> Vec<String> {
        let mut forms = vec![word.to_string()];
        if word.starts_with(char::is_lowercase) {
            forms.push(capitalised(word));
        }
        forms
    }

    #[test]
    fn whole_words_are_none_0_12_reads() {
        for (dialect, text) in [
            (Dialect::British, BRITISH_WHOLE),
            (Dialect::American, AMERICAN_WHOLE),
        ] {
            let plain = Lexicon::new(dialect.language());
            for line in text.lines() {
                let (word, phonemes) = line.split_once('\t').unwrap();
                assert!(phonemes.chars().all(in_vocab), "{word}: {phonemes}");
                for form in whole_forms(word) {
                    for tag in TAGS {
                        let read = reading(&plain, &form, tag);
                        assert_eq!(read, None, "{dialect:?}: {form} as {tag}");
                    }
                }
            }
        }
    }

    /// Rebuilds the data files from misaki-rs 0.6.0's `data` folder, probing
    /// with the word list and the English corpora (see `english_checks`):
    /// `MOUTHY_MISAKI_06_DATA=<…/misaki-rs-0.6.0/data> MOUTHY_ENGLISH_CORPORA=<…>
    /// cargo test -- --ignored write_the_supplements --nocapture`.
    #[test]
    #[ignore = "rewrites the supplement data files"]
    fn write_the_supplements() {
        let source = PathBuf::from(std::env::var("MOUTHY_MISAKI_06_DATA").unwrap());
        for (file, sha256) in SOURCES {
            let digest = Sha256::digest(std::fs::read(source.join(file)).unwrap());
            assert_eq!(format!("{digest:x}"), *sha256, "{file}");
        }
        let read = |name: &str, table: &str| -> HashMap<String, PhonemeEntry> {
            let path = source.join(format!("{name}_{table}.json"));
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
        };
        let tables: Vec<_> = ["gb", "us"]
            .iter()
            .map(|name| (read(name, "gold"), read(name, "silver")))
            .collect();
        let probes = probes(tables.iter().flat_map(|(g, s)| g.keys().chain(s.keys())));
        println!("{} probe words", probes.len());
        let mut digests = Vec::new();
        for ((dialect, name), (gold, silver)) in
            [(Dialect::British, "gb"), (Dialect::American, "us")]
                .into_iter()
                .zip(&tables)
        {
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
            let mut entries: BTreeMap<String, String> = unread_by_0_12(&candidates, dialect)
                .into_iter()
                .map(|word| {
                    let entry = gold.get(word).or_else(|| silver.get(word)).unwrap();
                    let PhonemeEntry::Simple(phonemes) = entry else {
                        panic!("{word} has readings by tag");
                    };
                    (word.clone(), normalise(phonemes, dialect))
                })
                .collect();
            let unread = entries.clone();
            let dropped = keep_0_12s_readings(&mut entries, dialect, &probes);
            println!(
                "{name}: {} words 0.12 cannot read; {} dropped",
                unread.len(),
                dropped.len()
            );
            let plain = Lexicon::new(dialect.language());
            let mut whole = String::new();
            for (key, forms) in &dropped {
                println!("{name} dropped\t{key}\t{}", forms.join(" "));
                // 0.12 reads these capitals as letters, and so should Mouthy.
                let letters = forms
                    .iter()
                    .all(|f| f.chars().take(2).all(char::is_uppercase));
                let read_by_0_12 = whole_forms(key)
                    .iter()
                    .any(|form| TAGS.iter().any(|tag| reading(&plain, form, tag).is_some()));
                if !letters && !read_by_0_12 {
                    whole.push_str(&format!("{key}\t{}\n", unread[key]));
                }
            }
            let tsv: String = entries.iter().map(|(w, p)| format!("{w}\t{p}\n")).collect();
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tts/data/");
            let file = std::fs::File::create(format!("{path}supplement-{name}.tsv.gz")).unwrap();
            let mut gz = GzBuilder::new().mtime(0).write(file, Compression::best());
            gz.write_all(tsv.as_bytes()).unwrap();
            gz.finish().unwrap();
            std::fs::write(format!("{path}whole-words-{name}.tsv"), &whole).unwrap();
            for (file, text) in [("supplement", &tsv), ("whole-words", &whole)] {
                let digest = format!("{:x}", Sha256::digest(text));
                println!("{file}-{name}: {digest}");
                digests.push((format!("{file}-{name}"), digest));
            }
        }
        for (file, digest) in digests {
            assert_eq!(digest, pinned(&file), "{file}");
        }
    }

    /// The words 0.12, without a fallback, reads as `❓` on their own.
    fn unread_by_0_12<'a>(words: &[&'a String], dialect: Dialect) -> Vec<&'a String> {
        in_parallel(words, |chunk| {
            let g2p = G2P::new(dialect.language());
            chunk
                .iter()
                .copied()
                .filter(|w| g2p.g2p(w).unwrap().0.contains('❓'))
                .collect()
        })
    }

    fn in_parallel<'a, T: Sync, U: Send>(
        items: &'a [T],
        f: impl Fn(&'a [T]) -> Vec<U> + Sync,
    ) -> Vec<U> {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let f = &f;
        std::thread::scope(|scope| {
            items
                .chunks(items.len().div_ceil(threads).max(1))
                .map(|chunk| scope.spawn(move || f(chunk)))
                .collect::<Vec<_>>()
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .collect()
        })
    }

    /// Word forms to check the supplement against, each as written, in
    /// lowercase and capitalised: 0.6's and 0.12's lexicon words with their
    /// British "-ise" spellings, the word list and the corpora's words. No endings added to lexicon words: that makes
    /// non-words such as "Maried", which would drop Marie. Not in capitals,
    /// which 0.12 spells as letters when it lacks the word and the supplement
    /// is meant to read.
    fn probes<'a>(words_0_6: impl Iterator<Item = &'a String>) -> Vec<String> {
        let mut words: BTreeSet<String> = words_0_6.cloned().collect();
        for language in [Dialect::British.language(), Dialect::American.language()] {
            let lexicon = Lexicon::new(language);
            words.extend(lexicon.golds.into_keys().chain(lexicon.silvers.into_keys()));
        }
        words.extend(british_forms(&words));
        words.extend(FOUND.iter().map(|w| w.to_string()));
        let (path, sha256) = WORD_LIST;
        let list = std::fs::read_to_string(path).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&list)), sha256, "{path}");
        words.extend(list.lines().map(str::to_string));
        let corpora = corpus_words();
        let listed: String = corpora.iter().map(|w| format!("{w}\n")).collect();
        assert_eq!(
            format!("{:x}", Sha256::digest(listed)),
            CORPORA_WORDS,
            "the corpora's words"
        );
        words.extend(corpora);

        let mut forms = BTreeSet::new();
        for word in words
            .into_iter()
            .filter(|w| w.chars().all(|c| c.is_alphabetic() || c == '\''))
        {
            let lower = word.to_lowercase();
            forms.insert(capitalised(&lower));
            if !in_capitals(&word) {
                forms.insert(word);
            }
            forms.insert(lower);
        }
        forms
            .into_iter()
            .filter(|w| w.chars().count() > 1)
            .collect()
    }

    /// Forms found by hand that no source holds ("arse" is in both dialects).
    const FOUND: &[&str] = &["arsing"];

    /// The British "-ise" spellings of every "-ize" word ("finalising"), which
    /// the American word list lacks.
    fn british_forms(words: &BTreeSet<String>) -> BTreeSet<String> {
        const IZE: [&str; 8] = [
            "izations", "ization", "izers", "izer", "izing", "izes", "ized", "ize",
        ];
        const ISE: [&str; 8] = [
            "ise", "ised", "ises", "ising", "iser", "isers", "isation", "isations",
        ];
        words
            .iter()
            .filter_map(|word| IZE.iter().find_map(|ending| word.strip_suffix(ending)))
            .filter(|stem| stem.len() > 1 && stem.bytes().all(|b| b.is_ascii_lowercase()))
            .flat_map(|stem| ISE.iter().map(move |ending| format!("{stem}{ending}")))
            .collect()
    }

    /// What misaki-rs's `is_known` takes for capitals ("PDF", "iOS").
    fn in_capitals(word: &str) -> bool {
        let rest: String = word.chars().skip(1).collect();
        rest == rest.to_uppercase()
    }

    fn capitalised(lower: &str) -> String {
        let mut chars = lower.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    }

    /// The corpora's words as Mouthy hands them to misaki-rs, accents folded.
    fn corpus_words() -> BTreeSet<String> {
        let (_, sentences) = corpora();
        let mut words = BTreeSet::new();
        for (_, sentence) in sentences {
            let folded: String = sentence.nfd().filter(|c| c.is_ascii()).collect();
            for word in folded.split(|c: char| !(c.is_ascii_alphabetic() || c == '\'')) {
                let word = word.trim_matches('\'');
                if word.chars().any(|c| c.is_ascii_alphabetic()) {
                    words.insert(word.to_string());
                }
            }
        }
        words
    }

    /// misaki-rs resolves an entry by tag, by parent tag (NOUN, VERB, ADJ,
    /// ADV) or by DEFAULT, and treats proper nouns apart.
    const TAGS: &[&str] = &[
        "NN", "NNS", "NNP", "VB", "VBD", "VBG", "VBN", "VBP", "VBZ", "JJ", "RB",
    ];

    /// How misaki-rs's G2P reads `word` from `lexicon`, before stress.
    fn reading(lexicon: &Lexicon, word: &str, tag: &str) -> Option<String> {
        lexicon
            .get_word(word, tag, None, None)
            .or_else(|| lexicon.stem_s(word, tag, None, None))
            .or_else(|| lexicon.stem_ed(word, tag, None, None))
            .or_else(|| lexicon.stem_ing(word, tag, None, None))
            .map(|(phonemes, _)| phonemes)
    }

    /// The tags under which `with` reads `word` other than plain 0.12 does,
    /// where 0.12 reads it at all.
    fn changed_tags(plain: &Lexicon, with: &Lexicon, word: &str) -> Vec<&'static str> {
        TAGS.iter()
            .copied()
            .filter(|tag| {
                let before = reading(plain, word, tag);
                before.is_some() && reading(with, word, tag) != before
            })
            .collect()
    }

    /// Every table key misaki-rs may look up for `word`: the word, the stems
    /// its plural, past and -ing rules cut, and each one's other casings.
    fn lookups(word: &str) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for form in [word.to_string(), word.to_lowercase()] {
            let chars: Vec<char> = form.chars().collect();
            let cut =
                |n: usize| -> String { chars[..chars.len().saturating_sub(n)].iter().collect() };
            for key in [
                form.clone(),
                cut(1),
                cut(2),
                cut(3) + "y",
                cut(3),
                cut(3) + "e",
                cut(4),
                cut(2) + "'s",
            ] {
                let lower = key.to_lowercase();
                keys.insert(capitalised(&lower));
                keys.insert(lower);
                keys.insert(key);
            }
        }
        keys
    }

    /// Drops every entry that changes how 0.12 reads a probe word, until none
    /// does, and returns them with the words each changed. Dropping one can
    /// let a later stem through, so it repeats to a fixed point.
    fn keep_0_12s_readings(
        entries: &mut BTreeMap<String, String>,
        dialect: Dialect,
        probes: &[String],
    ) -> BTreeMap<String, Vec<String>> {
        let plain = Lexicon::new(dialect.language());
        let mut dropped: BTreeMap<String, Vec<String>> = BTreeMap::new();
        loop {
            let mut with = Lexicon::new(dialect.language());
            let tsv: String = entries.iter().map(|(w, p)| format!("{w}\t{p}\n")).collect();
            insert(&mut with, &tsv);
            let changed: Vec<(&String, Vec<&str>)> = in_parallel(probes, |chunk| {
                chunk
                    .iter()
                    .map(|word| (word, changed_tags(&plain, &with, word)))
                    .filter(|(_, tags)| !tags.is_empty())
                    .collect()
            });
            println!(
                "{dialect:?}: {} probe words read differently",
                changed.len()
            );
            if changed.is_empty() {
                break;
            }
            let mut culprits: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (word, tags) in changed {
                // The entries this run added, which the word may have used.
                let suspects: Vec<String> = lookups(word)
                    .into_iter()
                    .filter(|key| entries.contains_key(key))
                    .filter(|key| {
                        with.silvers.contains_key(key) && !plain.silvers.contains_key(key)
                    })
                    .collect();
                assert!(
                    !suspects.is_empty(),
                    "{word} changed with no entry to blame"
                );
                // The one entry without which the word reads as before.
                let single = suspects.iter().find(|key| {
                    let entry = with.silvers.remove(*key).unwrap();
                    let restored = tags
                        .iter()
                        .all(|tag| reading(&with, word, tag) == reading(&plain, word, tag));
                    with.silvers.insert(key.to_string(), entry);
                    restored
                });
                let blamed = match single {
                    Some(key) => vec![key.clone()],
                    None => {
                        println!("{word}: no one entry to blame; dropping {suspects:?}");
                        suspects
                    }
                };
                for key in blamed {
                    culprits.entry(key).or_default().push(word.clone());
                }
            }
            for (key, words) in culprits {
                entries.remove(&key);
                dropped.entry(key).or_default().extend(words);
            }
        }
        dropped
    }
}
