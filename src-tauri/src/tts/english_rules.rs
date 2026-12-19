//! English the local voice reads better by rule than by misaki-rs's lexicon:
//! "read" in the tense its neighbours show, since the lexicon reads a present
//! "read" after a plural as "red" ("voices read each sentence").

use super::english_words;
use misaki_rs::lexicon::{Lexicon, PhonemeEntry};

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

/// `text` with each "read" written as an override in its tense.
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
            _ => None,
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
    use crate::tts::local::Dialect;
    use misaki_rs::G2P;

    fn said(text: &str) -> String {
        words(text, &G2P::new(Dialect::British.language()).lexicon)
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
}
