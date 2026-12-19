//! English the local voice reads better by rule than by misaki-rs's lexicon:
//! "read" in the tense its neighbours show, since the lexicon reads a present
//! "read" after a plural as "red" ("voices read each sentence"); lowercase
//! "id" as letters; a few words said Mouthy's way, and those the supplement
//! reads only whole; and hyphens that are no minus sign.

use super::english_words;
use super::local::Dialect;
use super::supplement;
use misaki_rs::lexicon::{Lexicon, PhonemeEntry};
use misaki_rs::Language;

/// Words between "read" and the verb that decides its tense.
const SKIPPED: &[&str] = &["not", "already", "also", "still", "just", "never", "only"];
const HAVE_OR_BE: &[&str] = &[
    "have", "has", "had", "having", "be", "am", "is", "are", "was", "were", "been", "being",
];
/// Words that put a sentence in the past.
const PAST: &[&str] = &["yesterday", "ago", "last", "earlier", "previously"];
/// Verbs before "he/she/it" that take the plain form ("did she read").
const PLAIN_FORM: &[&str] = &[
    "do", "does", "did", "will", "would", "can", "could", "should", "shall", "may", "might",
    "must", "to", "let", "lets", "make", "makes", "made", "help", "helps",
];

/// Words said Mouthy's way: written form, British, American; an empty
/// reading leaves that dialect to misaki-rs. A capitalised entry is a name and
/// matches as written; the others match at the start of a sentence too.
const SAID: &[(&str, &str, &str)] = &[
    // misaki-rs has "mouthy" with the "th" of "this".
    ("Mouthy", "mˈWθi", "mˈWθi"),
    ("Kokoro", "kəkˈɔːɹQ", "kəkˈɔɹO"),
    // Bending, far commoner than a bowed string.
    ("bowed", "bˈWd", "bˈWd"),
    // misaki-rs's American entry has "hw".
    ("elsewhere", "", "ˈɛlswˌɛɹ"),
];

/// `text` with a hyphen between a letter or digit and a digit read as a
/// space, after `expand_numbers` has read ranges as "to": misaki-rs would say
/// "minus" in "GPT-4" and "UTF-8", and run "2026-11-17" together.
pub(super) fn hyphens(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let joins = i > 0
                && chars[i - 1].is_ascii_alphanumeric()
                && chars.get(i + 1).is_some_and(char::is_ascii_digit);
            if c == '-' && joins {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// `text` with each "read", lowercase "id" or "ids" and `SAID` word written
/// as an override.
pub(super) fn words(text: &str, lexicon: &Lexicon) -> String {
    let spans = word_spans(text);
    let lower: Vec<String> = spans
        .iter()
        .map(|&(a, b, _)| text[a..b].to_ascii_lowercase())
        .collect();
    let mut out = String::with_capacity(text.len() + 32);
    let mut copied = 0;
    for (n, &(start, end, sentence)) in spans.iter().enumerate() {
        let said = match lower[n].as_str() {
            // "read-only", "read-along"
            "read" if text[end..].starts_with('-') => read(lexicon, false),
            "read" => {
                let in_sentence = |k: &usize| spans[*k].2 == sentence;
                let before: Vec<&str> = (0..n)
                    .filter(in_sentence)
                    .map(|k| lower[k].as_str())
                    .collect();
                let past = (0..lower.len())
                    .filter(in_sentence)
                    .any(|k| PAST.contains(&lower[k].as_str()));
                read(
                    lexicon,
                    past || after_have_or_be(&before) || after_he_she_it(&before),
                )
            }
            "id" | "ids" if text[start..end].bytes().all(|b| b.is_ascii_lowercase()) => {
                let id = english_words::initialism("ID", lexicon);
                if lower[n] == "ids" {
                    id.map(|id| lexicon.append_s(&id))
                } else {
                    id
                }
            }
            _ => said(&text[start..end], lexicon),
        };
        if let Some(phonemes) = said {
            out.push_str(&text[copied..start]);
            out.push_str(&format!("[{}](/{phonemes}/)", &text[start..end]));
            copied = end;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// A `SAID` word or one the supplement reads only whole, or its possessive,
/// in the lexicon's dialect.
fn said(word: &str, lexicon: &Lexicon) -> Option<String> {
    let (bare, possessive) = match word.strip_suffix("'s") {
        Some(bare) => (bare, true),
        None => (word, false),
    };
    let dialect = match lexicon.lang {
        Language::EnglishGB => Dialect::British,
        _ => Dialect::American,
    };
    let phonemes = match SAID.iter().find(|(written, _, _)| matches(bare, written)) {
        Some((_, british, _)) if dialect == Dialect::British => british,
        Some((_, _, american)) => american,
        None => supplement::whole_word(bare, dialect).or_else(|| {
            let first = bare.chars().next().filter(char::is_ascii_uppercase)?;
            let lowered = format!("{}{}", first.to_ascii_lowercase(), &bare[1..]);
            supplement::whole_word(&lowered, dialect)
        })?,
    };
    if phonemes.is_empty() {
        None
    } else if possessive {
        Some(lexicon.append_s(phonemes))
    } else {
        Some(phonemes.to_string())
    }
}

/// `word` is `written`, or `written` is lowercase and `word` starts with a capital.
fn matches(word: &str, written: &str) -> bool {
    word == written
        || (written.starts_with(|c: char| c.is_ascii_lowercase())
            && word.len() == written.len()
            && word[1..] == written[1..]
            && word[..1].eq_ignore_ascii_case(&written[..1]))
}

/// "read" from the lexicon: its past form or its present one.
fn read(lexicon: &Lexicon, past: bool) -> Option<String> {
    let Some(PhonemeEntry::Tagged(forms)) = lexicon.golds.get("read") else {
        return None;
    };
    forms.get(if past { "VBD" } else { "DEFAULT" })?.clone()
}

/// The nearest word before "read" past the `SKIPPED` ones, and the one before it.
fn nearest<'a>(before: &[&'a str]) -> (Option<&'a str>, Option<&'a str>) {
    let mut words = before.iter().rev().filter(|w| !SKIPPED.contains(w));
    (words.next().copied(), words.next().copied())
}

/// "has read", "is read", "I've read", "isn't read".
fn after_have_or_be(before: &[&str]) -> bool {
    let (Some(word), _) = nearest(before) else {
        return false;
    };
    let word = word.strip_suffix("n't").unwrap_or(word);
    HAVE_OR_BE.contains(&word)
        || ["'ve", "'s", "'re", "'m"]
            .iter()
            .any(|ending| word.len() > ending.len() && word.ends_with(ending))
}

/// "he read", "she read", "it read": the present tense would be "reads".
fn after_he_she_it(before: &[&str]) -> bool {
    match nearest(before) {
        (Some("he" | "she" | "it"), Some(verb)) => {
            !PLAIN_FORM.contains(&verb.strip_suffix("n't").unwrap_or(verb))
        }
        (Some("he" | "she" | "it"), None) => true,
        _ => false,
    }
}

/// Where each word of `text` outside an override starts and ends (letters
/// with apostrophes between them, as misaki-rs cuts words), with the
/// sentence it is in.
fn word_spans(text: &str) -> Vec<(usize, usize, usize)> {
    let mut spans = Vec::new();
    let mut i = 0;
    let mut sentence = 0;
    while let Some(c) = text[i..].chars().next() {
        if matches!(c, '.' | '!' | '?') {
            sentence += 1;
        }
        if c == '[' {
            if let Some(len) = english_words::override_len(&text[i..]) {
                i += len;
                continue;
            }
        }
        if c.is_ascii_alphabetic() {
            let len = english_words::word_len(&text[i..]);
            spans.push((i, i + len, sentence));
            i += len;
        } else {
            i += c.len_utf8();
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::local::{english_g2p, Dialect};

    fn said(text: &str) -> String {
        words(text, &english_g2p(Dialect::British).lexicon)
    }

    #[test]
    fn read_is_present_unless_have_be_or_the_past_says_otherwise() {
        assert_eq!(said("Voices read it."), "Voices [read](/ɹˈiːd/) it.");
        assert_eq!(
            said("It has already been read."),
            "It has already been [read](/ɹˈɛd/)."
        );
        assert_eq!(
            said("They haven't read it. I've read it."),
            "They haven't [read](/ɹˈɛd/) it. I've [read](/ɹˈɛd/) it."
        );
        assert_eq!(
            said("I read it yesterday. You read too fast."),
            "I [read](/ɹˈɛd/) it yesterday. You [read](/ɹˈiːd/) too fast."
        );
        assert_eq!(
            said("She read it. Did she read it?"),
            "She [read](/ɹˈɛd/) it. Did she [read](/ɹˈiːd/) it?"
        );
        assert_eq!(said("The read-only file"), "The [read](/ɹˈiːd/)-only file");
        assert_eq!(said("[read](/x/) it"), "[read](/x/) it");
    }

    #[test]
    fn hyphens_before_a_number_are_no_minus() {
        assert_eq!(
            hyphens("2026-11-17, 020-7946-0958, GPT-4, utf-8, Kokoro-82M"),
            "2026 11 17, 020 7946 0958, GPT 4, utf 8, Kokoro 82M"
        );
        assert_eq!(
            hyphens("-40, x-ray, 3 - 4, re-run"),
            "-40, x-ray, 3 - 4, re-run"
        );
    }

    #[test]
    fn id_and_said_words_are_overrides() {
        assert_eq!(
            said("Voice ids, one id, an ID"),
            "Voice [ids](/ˌIdˈiːz/), one [id](/ˌIdˈiː/), an ID"
        );
        assert_eq!(
            said("Mouthy's voice, mouthy kids, Bowed heads"),
            "[Mouthy's](/mˈWθiz/) voice, mouthy kids, [Bowed](/bˈWd/) heads"
        );
        assert_eq!(said("Look elsewhere"), "Look elsewhere");
        assert_eq!(
            said("Marie, marie and Marie's book"),
            "[Marie](/məɹˈiː/), [marie](/məɹˈiː/) and [Marie's](/məɹˈiːz/) book"
        );
        // Never a stem or capitals: misaki-rs reads these as without the supplement.
        assert_eq!(said("Maries, MARIE, passed"), "Maries, MARIE, passed");
        let american = english_g2p(Dialect::American);
        assert_eq!(
            words("Look elsewhere", &american.lexicon),
            "Look [elsewhere](/ˈɛlswˌɛɹ/)"
        );
    }
}
