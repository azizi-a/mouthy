//! Slow checks of how the local voice reads English, run by hand: the
//! heteronym table, and two over saved corpora (`MOUTHY_ENGLISH_CORPORA`, a
//! folder of `id<TAB>sentence` `.tsv` files with `known-to-0.6-{gb,us}.txt`,
//! the word forms misaki-rs 0.6's lexicons hold; kept outside the repository).

use super::espeak::{is_plain_word, Spellings};
use super::local::{english_g2p, prepared_english, Dialect, Spell};
use super::supplement;
use super::text::normalize;
use misaki_rs::fallback::FallbackError;
use misaki_rs::{Fallback, MToken, G2P};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

const DIALECTS: [(Dialect, &str); 2] = [(Dialect::British, "gb"), (Dialect::American, "us")];

/// What misaki-rs makes of `text` after Mouthy's English preparation.
fn tokens(g2p: &G2P, dialect: Dialect, text: &str) -> Vec<MToken> {
    g2p.g2p(&prepared_english(g2p, dialect, text)).unwrap().1
}

fn silent(token: &MToken) -> bool {
    token
        .phonemes
        .as_deref()
        .is_none_or(|p| p.is_empty() || p.contains('❓'))
}

/// A word, as misaki-rs cuts them: letters with apostrophes between.
fn is_word(text: &str) -> bool {
    is_plain_word(text) && text.chars().any(|c| c.is_ascii_alphabetic())
}

/// Said as letters on purpose: "id" as misaki-rs 0.6 said it, and the words
/// whose 0.6 reading would read their capitals as a word ("URIs", "IDEs").
const READ_AS_LETTERS: &[&str] = &["id", "ids", "uri", "ide", "av", "crl", "mib"];

/// Each sentence's heteronym, and what its symbols must hold in British and
/// American English.
const HETERONYMS: [(&str, &str, &str, &str); 30] = [
    ("I read the report yesterday.", "read", "ɹˈɛd", "ɹˈɛd"),
    ("She has already read it.", "read", "ɹˈɛd", "ɹˈɛd"),
    ("The pipe was made of lead.", "lead", "lˈɛd", "lˈɛd"),
    ("Lead the team to victory.", "lead", "lˈiːd", "lˈid"),
    ("I live in Leeds.", "live", "lˈɪv", "lˈɪv"),
    ("The live stream starts at nine.", "live", "lˈIv", "lˈIv"),
    ("Wind the clock every morning.", "wind", "wˈInd", "wˈInd"),
    ("The wind is strong today.", "wind", "wˈɪnd", "wˈɪnd"),
    ("Tear the paper carefully.", "tear", "tˈɛː", "tˈɛɹ"),
    ("A tear ran down her cheek.", "tear", "tˈɪə", "tˈɪɹ"),
    ("The dress had a tear in it.", "tear", "tˈɛː", "tˈɛɹ"),
    ("Please close the door.", "close", "klˈQz", "klˈOz"),
    (
        "The shop is close to the station.",
        "close",
        "klˈQs",
        "klˈOs",
    ),
    ("I use this tool every day.", "use", "jˈuːz", "jˈuz"),
    ("What is the use of this?", "use", "jˈuːs", "jˈus"),
    (
        "They present the results on Monday.",
        "present",
        "zˈɛnt",
        "zˈɛnt",
    ),
    ("Please record your voice message.", "record", "kˈɔ", "kˈɔ"),
    ("I object to that plan.", "object", "ʤˈɛkt", "ʤˈɛkt"),
    (
        "The object on the table is a vase.",
        "object",
        "ˈɒbʤ",
        "ˈɑbʤ",
    ),
    ("It took one minute to finish.", "minute", "mˈɪn", "mˈɪn"),
    ("Her minute details matter.", "minute", "mI", "mI"),
    ("The wound was deep.", "wound", "wˈuːnd", "wˈund"),
    ("The wind wound the rope tight.", "wound", "wˈWnd", "wˈWnd"),
    ("He tied a bow on the gift.", "bow", "bˈQ", "bˈO"),
    ("The ship's bow hit the wave.", "bow", "bˈW", "bˈW"),
    ("She bowed to the crowd.", "bowed", "bˈWd", "bˈWd"),
    ("She dove into the pool.", "dove", "dˈQv", "dˈOv"),
    ("Does he know?", "does", "dˈʌz", "dˈʌz"),
    ("I used to live here.", "used", "jˈuːst", "jˈust"),
    ("I am used to the noise.", "used", "jˈuːzd", "jˈuzd"),
];

/// `cargo test -- --ignored heteronyms --nocapture`: 26 of 30 in both dialects
/// (lead the metal, a tear in a dress, a minute detail and a ship's bow are not).
#[test]
#[ignore = "prints the heteronym table"]
fn heteronyms_read_by_their_sense() {
    for (dialect, name) in DIALECTS {
        let g2p = english_g2p(dialect);
        let mut right = 0;
        for (sentence, word, british, american) in HETERONYMS {
            let want = if name == "gb" { british } else { american };
            let read = tokens(&g2p, dialect, sentence)
                .into_iter()
                .find(|t| t.text.eq_ignore_ascii_case(word))
                .and_then(|t| t.phonemes)
                .unwrap_or_default();
            let ok = read.contains(want);
            right += usize::from(ok);
            println!(
                "{name}\t{}\t{sentence}\t{read}",
                if ok { "ok" } else { "WRONG" }
            );
        }
        println!("{name}: {right}/30");
        assert!(right >= 26, "{name}: {right}/30");
    }
}

/// Each corpus sentence, as `normalize` leaves it.
pub(super) fn corpora() -> (PathBuf, Vec<(String, String)>) {
    let dir = PathBuf::from(std::env::var("MOUTHY_ENGLISH_CORPORA").unwrap());
    let mut sentences = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "tsv") {
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines() {
                if let Some((id, sentence)) = line.split_once('\t') {
                    sentences.push((id.to_string(), normalize(sentence)));
                }
            }
        }
    }
    (dir, sentences)
}

/// Each word misaki-rs asked the fallback about, and whether it answered.
type Asked = Arc<Mutex<Vec<(String, bool)>>>;

struct Recording {
    inner: Spell,
    asked: Asked,
}

impl Fallback for Recording {
    fn phonemize(&self, word: &str) -> Result<String, FallbackError> {
        let said = self.inner.phonemize(word);
        let answered = said.is_ok();
        self.asked
            .lock()
            .unwrap()
            .push((word.to_string(), answered));
        said
    }
}

/// The session's G2P, recording what it asks its fallback.
fn recorded(dialect: Dialect) -> (G2P, Asked) {
    let spellings = Arc::new(OnceLock::new());
    let asked = Asked::default();
    let fallback = Recording {
        inner: Spell(spellings.clone()),
        asked: Arc::clone(&asked),
    };
    let mut g2p = G2P::with_fallback(dialect.language(), Some(Box::new(fallback)));
    let _ = spellings.set(Spellings::of(&g2p));
    supplement::add(&mut g2p.lexicon, dialect);
    (g2p, asked)
}

fn texts(tokens: &[MToken]) -> Vec<&str> {
    tokens.iter().map(|t| t.text.as_str()).collect()
}

/// The tokens `after` reads otherwise than `before`, where `before` read
/// them; a word up to two tokens from a silence `after` changed may change
/// with it ("the" before a vowel, a stress).
fn changed(after: &[MToken], before: &[MToken]) -> Vec<(usize, String)> {
    let touched = |k: usize| {
        before
            .get(k)
            .is_some_and(|b| silent(b) && after[k].phonemes != b.phonemes)
    };
    (0..before.len())
        .filter(|&i| !silent(&before[i]) && after[i].phonemes != before[i].phonemes)
        .filter(|&i| !(i.saturating_sub(2)..=i + 2).any(touched))
        .map(|i| {
            let (a, b) = (&after[i], &before[i]);
            (
                i,
                format!("{} {:?} became {:?}", b.text, b.phonemes, a.phonemes),
            )
        })
        .collect()
}

/// Overrides Mouthy spelled letter by letter inside a joined word.
fn spelled_overrides(prepared: &str, g2p: &G2P) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = prepared;
    while let Some(at) = rest.find('[') {
        rest = &rest[at + 1..];
        let Some((word, after)) = rest.split_once("](/") else {
            break;
        };
        let Some((phonemes, _)) = after.split_once("/)") else {
            break;
        };
        let letters = word.to_ascii_uppercase();
        let spelled = super::english_words::initialism(&letters, &g2p.lexicon);
        if word != letters && spelled.as_deref() == Some(phonemes) {
            words.push(word.to_string());
        }
    }
    words
}

/// No word is silent, none misaki-rs 0.6's lexicons held is spelled, and
/// every name in the names corpus but Uri is read:
/// `MOUTHY_ENGLISH_CORPORA=<dir> cargo test -- --ignored no_word_0_6_read_is_lost`.
#[test]
#[ignore = "needs MOUTHY_ENGLISH_CORPORA"]
fn no_word_0_6_read_is_lost() {
    let (dir, sentences) = corpora();
    for (dialect, name) in DIALECTS {
        let list = std::fs::read_to_string(dir.join(format!("known-to-0.6-{name}.txt"))).unwrap();
        let known_to_0_6: BTreeSet<&str> = list.lines().collect();
        let (g2p, asked) = recorded(dialect);
        let mut lost = BTreeSet::new();
        let mut names_read = 0;
        for (id, sentence) in &sentences {
            asked.lock().unwrap().clear();
            let prepared = prepared_english(&g2p, dialect, sentence);
            let read = g2p.g2p(&prepared).unwrap().1;
            let mut spelled: Vec<String> = std::mem::take(&mut *asked.lock().unwrap())
                .into_iter()
                .filter_map(|(word, answered)| answered.then_some(word))
                .collect();
            spelled.extend(spelled_overrides(&prepared, &g2p));
            for token in read.iter().filter(|t| is_word(&t.text) && silent(t)) {
                lost.insert(format!("{id} silent: {}", token.text));
            }
            for word in &spelled {
                // misaki-rs finds a lowercase or capitalised word under one entry.
                let lower = word.to_lowercase();
                let as_0_6_finds = word[1..] == lower[1..];
                if as_0_6_finds
                    && known_to_0_6.contains(lower.as_str())
                    && !READ_AS_LETTERS.contains(&lower.as_str())
                {
                    lost.insert(format!("{id} spelled: {word}"));
                }
            }
            if id.starts_with('n') {
                names_read += read
                    .iter()
                    .filter(|t| t.text.starts_with(char::is_uppercase) && !silent(t))
                    .filter(|t| !spelled.contains(&t.text))
                    .count();
            }
        }
        assert!(lost.is_empty(), "{name}: {lost:#?}");
        assert_eq!(names_read, 1_307, "{name}: names read");
    }
}

/// misaki-rs also asks the fallback about words joined to digits or symbols:
/// it answers every plain word and no other, and changes no reading the run
/// without it gave:
/// `MOUTHY_ENGLISH_CORPORA=<dir> cargo test -- --ignored the_fallback_answers`.
#[test]
#[ignore = "needs MOUTHY_ENGLISH_CORPORA"]
fn the_fallback_answers_only_plain_words_and_loses_nothing() {
    let (_, sentences) = corpora();
    for (dialect, name) in DIALECTS {
        let (with, asked) = recorded(dialect);
        let mut without = G2P::new(dialect.language());
        supplement::add(&mut without.lexicon, dialect);
        let mut problems = Vec::new();
        let mut joined = 0;
        for (id, sentence) in &sentences {
            asked.lock().unwrap().clear();
            let prepared = prepared_english(&with, dialect, sentence);
            let read = with.g2p(&prepared).unwrap().1;
            let plain = without.g2p(&prepared).unwrap().1;
            if texts(&read) != texts(&plain) {
                problems.push(format!("{id}: words differ"));
                continue;
            }
            problems.extend(
                changed(&read, &plain)
                    .into_iter()
                    .map(|(_, c)| format!("{id}: {c}")),
            );
            for (word, answered) in asked.lock().unwrap().iter() {
                let plain_word = is_plain_word(word);
                joined += usize::from(!plain_word);
                if *answered != plain_word {
                    problems.push(format!("{id}: {word} answered {answered}"));
                }
            }
        }
        assert!(joined > 0, "{name}: no joined word was asked about");
        assert!(problems.is_empty(), "{name}: {problems:#?}");
    }
}

/// The session reads every word plain misaki-rs 0.12 reads as it does: the
/// supplement and the fallback only fill its silences, and read the capitals
/// it spells as letters:
/// `MOUTHY_ENGLISH_CORPORA=<dir> cargo test -- --ignored no_reading_0_12_gives`.
#[test]
#[ignore = "needs MOUTHY_ENGLISH_CORPORA"]
fn no_reading_0_12_gives_is_changed() {
    let (_, sentences) = corpora();
    let capitals = |t: &MToken| {
        t.text
            .as_bytes()
            .windows(2)
            .any(|pair| pair.iter().all(u8::is_ascii_uppercase))
    };
    for (dialect, name) in DIALECTS {
        let (session, _) = recorded(dialect);
        let plain = G2P::new(dialect.language());
        let mut changes = Vec::new();
        for (id, sentence) in &sentences {
            let prepared = prepared_english(&session, dialect, sentence);
            let read = session.g2p(&prepared).unwrap().1;
            let before = plain.g2p(&prepared).unwrap().1;
            if texts(&read) != texts(&before) {
                changes.push(format!("{id}: words differ"));
                continue;
            }
            let found = changed(&read, &before).into_iter();
            changes.extend(
                found
                    .filter(|&(i, _)| !capitals(&before[i]))
                    .map(|(_, c)| format!("{id}: {c}")),
            );
        }
        assert!(changes.is_empty(), "{name}: {changes:#?}");
    }
}

/// "read" in its tense in 112 of the corpora's 145 (plain misaki-rs 0.12: 108
/// British, 110 American), judged by hand in `read-tense.txt` beside them,
/// and right wherever plain 0.12 is:
/// `MOUTHY_ENGLISH_CORPORA=<dir> cargo test -- --ignored read_in_its_tense`.
#[test]
#[ignore = "needs MOUTHY_ENGLISH_CORPORA"]
fn read_in_its_tense_on_the_corpora() {
    let (dir, sentences) = corpora();
    let judged = std::fs::read_to_string(dir.join("read-tense.txt")).unwrap();
    let judged: std::collections::HashMap<&str, Vec<bool>> = judged
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(id, tenses)| (id, tenses.split(' ').map(|t| t == "D").collect()))
        .collect();
    let pasts = |tokens: &[MToken]| -> Vec<bool> {
        tokens
            .iter()
            .filter(|t| t.text.to_ascii_lowercase().split('-').any(|p| p == "read"))
            .map(|t| {
                let p = t.phonemes.as_deref().unwrap_or_default();
                p.replace(['ˈ', 'ˌ'], "").contains("ɹɛd")
            })
            .collect()
    };
    for (dialect, name) in DIALECTS {
        let g2p = english_g2p(dialect);
        let plain = G2P::new(dialect.language());
        let (mut right, mut wrong, mut harmed) = (0, Vec::new(), Vec::new());
        for (id, sentence) in &sentences {
            let Some(want) = judged.get(id.as_str()) else {
                continue;
            };
            let read = pasts(&tokens(&g2p, dialect, sentence));
            let before = pasts(&plain.g2p(sentence).unwrap().1);
            for (k, past) in want.iter().enumerate() {
                if read.get(k) == Some(past) {
                    right += 1;
                } else {
                    wrong.push(format!("{id}#{k}"));
                    if before.get(k) == Some(past) {
                        harmed.push(format!("{id}#{k}"));
                    }
                }
            }
        }
        println!("{name}: {right}/145 {wrong:?}");
        assert!(harmed.is_empty(), "{name}: right in plain 0.12: {harmed:?}");
        assert!(right >= 112, "{name}: {right}/145, wrong: {wrong:?}");
    }
}
