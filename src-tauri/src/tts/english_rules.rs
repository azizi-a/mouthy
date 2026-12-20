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
const SKIPPED: &[&str] = &[
    "not", "already", "also", "still", "just", "never", "ever", "only", "then",
];
const HAVE_OR_BE: &[&str] = &[
    "have", "has", "had", "having", "be", "am", "is", "are", "was", "were", "been", "being",
];
/// "is" or "has" run into the word before; "let's" is "let us".
const IS_OR_HAS: &[&str] = &[
    "he's", "she's", "it's", "that's", "there's", "here's", "what's", "who's", "where's",
];
const SUBJECTS: &[&str] = &["i", "you", "he", "she", "it", "we", "they"];
const PRONOUNS: &[&str] = &[
    "i", "you", "he", "she", "it", "we", "they", "me", "him", "her", "us", "them",
];
/// Words that put a sentence in the past wherever they stand.
const PAST: &[&str] = &["yesterday", "ago", "previously"];
/// Times after "last" that put a sentence in the past ("last week", not "the last line").
const LAST: &[&str] = &[
    "night",
    "week",
    "weekend",
    "month",
    "year",
    "time",
    "morning",
    "evening",
    "summer",
    "winter",
    "spring",
    "autumn",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
/// Words after which "read" is the plain form, straight after them or after
/// a pronoun ("to read", "did she read", "let them read"), whatever the time.
const PLAIN_FORM: &[&str] = &[
    "do", "does", "did", "will", "would", "can", "could", "should", "shall", "may", "might",
    "must", "to", "let", "let's", "lets", "make", "makes", "made", "help", "helps",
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
/// "minus" in "GPT-4" and "UTF-8", and run "2026-11-17" together. Not after
/// one letter, which it reads by name ("F-16"), where "A 1" would be "a".
pub(super) fn hyphens(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            if c != '-' || !chars.get(i + 1).is_some_and(char::is_ascii_digit) {
                return c;
            }
            let before = chars[..i]
                .iter()
                .rev()
                .take_while(|c| c.is_ascii_alphanumeric());
            match before.count() {
                0 => c,
                1 if chars[i - 1].is_ascii_alphabetic() => c,
                _ => ' ',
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
                let past_time = (0..lower.len())
                    .filter(in_sentence)
                    .any(|k| says_past(text, &spans, &lower, k));
                let past = !plain_form(&before)
                    && (past_time || after_have_or_be(&before) || after_he_she_it(&before));
                read(lexicon, past)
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

/// `word` without "n't": "can't" is "can", "won't" is "will".
fn base(word: &str) -> &str {
    match word.strip_suffix("n't") {
        Some("ca") => "can",
        Some("wo") => "will",
        Some("sha") => "shall",
        Some(verb) => verb,
        None => word,
    }
}

/// "to read", "can't read", "did she read", "let's read", "let them read".
fn plain_form(before: &[&str]) -> bool {
    match nearest(before) {
        (Some(word), _) if PLAIN_FORM.contains(&base(word)) => true,
        (Some(pronoun), Some(verb)) => {
            PRONOUNS.contains(&pronoun) && PLAIN_FORM.contains(&base(verb))
        }
        _ => false,
    }
}

/// "has read", "is read", "I've read", "isn't read", "have you read".
fn after_have_or_be(before: &[&str]) -> bool {
    let (Some(word), verb) = nearest(before) else {
        return false;
    };
    let have_subject = verb.is_some_and(|verb| {
        SUBJECTS.contains(&word) && ["have", "has", "had"].contains(&base(verb))
    });
    HAVE_OR_BE.contains(&base(word))
        || IS_OR_HAS.contains(&word)
        || ["'ve", "'re", "'m"]
            .iter()
            .any(|ending| word.len() > ending.len() && word.ends_with(ending))
        || have_subject
}

/// "he read", "she read", "it read": the present tense would be "reads".
fn after_he_she_it(before: &[&str]) -> bool {
    matches!(nearest(before), (Some("he" | "she" | "it"), _))
}

/// Whether the `k`th word is a time in the past: "yesterday", "last week",
/// "earlier" closing a clause or before "today".
fn says_past(text: &str, spans: &[(usize, usize, usize)], lower: &[String], k: usize) -> bool {
    let next = lower
        .get(k + 1)
        .filter(|_| spans[k + 1].2 == spans[k].2)
        .map(String::as_str);
    match lower[k].as_str() {
        "last" => next.is_some_and(|next| LAST.contains(&next)),
        "earlier" => {
            let closes = !text[spans[k].1..]
                .trim_start_matches(' ')
                .starts_with(|c: char| c.is_alphabetic());
            closes || matches!(next, Some("today" | "tonight" | "this" | "that"))
        }
        word => PAST.contains(&word),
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
    use crate::tts::local::{english_g2p, prepared_english, Dialect};
    use crate::tts::text::normalize;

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
    fn read_is_plain_after_a_modal_and_past_only_after_a_time() {
        let reed = |text: &str| said(text).contains("](/ɹˈiːd/)");
        let red = |text: &str| said(text).contains("](/ɹˈɛd/)");
        for text in [
            "Let's read the docs.",
            "Did you read it yesterday?",
            "Didn't he read it last week?",
            "I wanted to read it yesterday.",
            "Read the last line.",
            "Read the earlier chapters.",
            "If you are upgrading from an earlier release, first read the notes.",
            "Press it to read the text you last copied.",
            "It's a good read.",
        ] {
            assert!(reed(text), "{text}: {}", said(text));
        }
        for text in [
            "Have you read it?",
            "Hadn't they read it?",
            "the best book I've ever read",
            "We read it last week.",
            "I read it earlier.",
            "Earlier, I read it.",
            "I read it earlier today.",
            "It's read every day.",
            "Commands are then read from the file.",
        ] {
            assert!(red(text), "{text}: {}", said(text));
        }
    }

    /// Through the whole reading: `expand_numbers` has made ranges "to" and
    /// a lone minus "minus", so the rule meets codes ("GPT-4", "UTF-8",
    /// "Kokoro-82M"), dates and phone numbers.
    #[test]
    fn hyphens_before_a_number_are_no_minus() {
        let g2p = english_g2p(Dialect::British);
        let reading = |text: &str| prepared_english(&g2p, Dialect::British, &normalize(text));
        let read = |text: &str| g2p.g2p(&reading(text)).unwrap().0;
        for code in ["GPT-4", "GPT-4o", "UTF-8", "SHA-256", "Kokoro-82M"] {
            assert!(!read(code).contains("mˈInəs"), "{code}: {}", read(code));
        }
        assert_eq!(reading("2026-11-17"), "2026 11 17");
        assert_eq!(reading("020-7946-0958"), "020 7946 0958");
        assert_eq!(reading("pages 10-12"), "pages 10 to 12");
        assert_eq!(reading("-40 x-ray, re-run"), "minus 40 x-ray, re-run");
        assert_eq!(read("A-1"), "ˈA wˈʌn");
        assert_eq!(read("F-16"), "ˈɛf sˌɪkstˈiːn");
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
