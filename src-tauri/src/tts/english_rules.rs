//! English the local voice reads better by rule than by misaki-rs's lexicon:
//! "read" in the tense a word near it shows, since misaki-rs's tagger reads
//! most "read" after a plural as "red" ("voices read each sentence"); lowercase
//! "id" as letters; a few words said Mouthy's way, and those the supplement
//! reads only whole; and hyphens that are no minus sign.

use super::english_words;
use super::local::Dialect;
use super::supplement;
use misaki_rs::lexicon::{Lexicon, PhonemeEntry};
use misaki_rs::Language;

/// Words between "read" and the verb that decides its tense.
const SKIPPED: &[&str] = &[
    "not",
    "already",
    "also",
    "still",
    "just",
    "never",
    "ever",
    "only",
    "then",
    "once",
    "always",
    "usually",
    "often",
    "sometimes",
    "rarely",
    "seldom",
    "now",
];
/// Verbs that set a sentence in the present or the past.
const PRESENT_VERBS: &[&str] = &["is", "are", "am", "does", "has", "says"];
const PAST_VERBS: &[&str] = &[
    "was", "were", "did", "had", "said", "went", "came", "got", "took", "saw", "knew", "thought",
    "found", "gave", "told", "became", "felt", "began", "wrote", "left",
];
/// Subjects whose present would be "reads".
const SINGULAR: &[&str] = &[
    "he",
    "she",
    "it",
    "everyone",
    "everybody",
    "someone",
    "somebody",
    "anyone",
    "anybody",
    "nobody",
];
/// Words before a noun that make it one thing or person ("the king read").
const DETERMINERS: &[&str] = &[
    "the", "a", "an", "this", "that", "my", "your", "his", "her", "its", "our", "their", "each",
    "every", "another",
];
/// Words that are no noun of their own.
const NOT_NOUNS: &[&str] = &[
    "i", "you", "we", "they", "me", "him", "us", "them", "who", "whom", "whose", "which", "what",
    "where", "when", "how", "why", "there", "here", "and", "or", "but", "so", "if", "than", "as",
    "because", "while", "until", "unless", "though", "although", "whether", "of", "in", "on", "at",
    "for", "with", "by", "from", "about", "into", "onto", "over", "under", "through", "after",
    "before", "during", "without", "within", "these", "those", "no", "any", "some", "all", "both",
    "many", "most", "few", "several", "more", "less", "much", "please", "now", "first", "together",
    "again", "too", "even", "out", "up", "down",
];
/// Plurals that do not end in "s".
const PLURALS: &[&str] = &["people", "children", "men", "women", "police", "staff"];
/// Words that make a sentence about what is done again and again.
const HABITUAL: &[&str] = &[
    "always",
    "usually",
    "often",
    "sometimes",
    "regularly",
    "daily",
    "normally",
    "generally",
    "typically",
];
const TIMES: &[&str] = &[
    "day", "morning", "night", "evening", "week", "weekend", "month", "year", "time",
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

/// `text` with a hyphen joining a code to a number read as a space, and the
/// hyphens between the numbers after it: misaki-rs would say "minus" in
/// "GPT-4" and "UTF-8", and `expand_numbers` would read "Windows-1252" as one
/// word with a year in it. Not after one letter, which misaki-rs reads by
/// name ("F-16"), where "A 1" would be "a".
pub(super) fn code_hyphens(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    // Inside a code's dash-joined numbers ("ISO-8859-1").
    let mut chain = false;
    for (i, &c) in chars.iter().enumerate() {
        if c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
            let run: Vec<char> = chars[..i]
                .iter()
                .rev()
                .take_while(|c| c.is_ascii_alphanumeric())
                .copied()
                .collect();
            let code = run.len() > 1 && run.iter().any(char::is_ascii_alphabetic);
            let number = chain && !run.is_empty() && run.iter().all(char::is_ascii_digit);
            if code || number {
                out.push(' ');
                chain = true;
                continue;
            }
        }
        chain &= c.is_ascii_alphanumeric();
        out.push(c);
    }
    out
}

/// `text` with a hyphen between numbers `expand_numbers` left read as a
/// space: misaki-rs would run "2026-11-17" and "020-7946-0958" together.
pub(super) fn number_hyphens(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let numbers = i > 0
                && chars[i - 1].is_ascii_digit()
                && chars.get(i + 1).is_some_and(char::is_ascii_digit);
            if c == '-' && numbers {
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
    for (n, &(start, end, _)) in spans.iter().enumerate() {
        let said = match lower[n].as_str() {
            "read" => tense(text, &spans, &lower, n).and_then(|past| read(lexicon, past)),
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

/// `word` without "n't": "can't" is "can", "won't" is "will", "we'll" is "will".
fn base(word: &str) -> &str {
    if word.ends_with("'ll") {
        return "will";
    }
    match word.strip_suffix("n't") {
        Some("ca") => "can",
        Some("wo") => "will",
        Some("sha") => "shall",
        Some(verb) => verb,
        None if word == "cannot" => "can",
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

/// The tense of the `n`th word, "read" (past or not), where a word near it
/// tells; misaki-rs's tagger decides the rest.
fn tense(text: &str, spans: &[(usize, usize, usize)], lower: &[String], n: usize) -> Option<bool> {
    let (begin, end, sentence) = spans[n];
    // "read-only", "read-along"
    if text[end..].starts_with('-') {
        return Some(false);
    }
    let words: Vec<usize> = (0..spans.len())
        .filter(|&k| spans[k].2 == sentence)
        .collect();
    let mut earlier: Vec<usize> = words.iter().copied().filter(|&k| k < n).collect();
    // "re-read", "proof-read": the verb, whole.
    let prefix = earlier
        .last()
        .copied()
        .filter(|&k| &text[spans[k].1..begin] == "-");
    if let Some(k) = prefix {
        // "well-read", "half-read": what has been read.
        if matches!(
            lower[k].as_str(),
            "well" | "half" | "un" | "much" | "little"
        ) {
            return Some(true);
        }
        earlier.pop();
    }
    let first = prefix.map_or(begin, |k| spans[k].0);
    let before: Vec<&str> = earlier.iter().map(|&k| lower[k].as_str()).collect();
    let next = words.iter().copied().find(|&k| k > n);
    let by = next.is_some_and(|k| lower[k] == "by");
    // An order: "Read the notes.", "_Read more_", "first: read it", "\"read me\"".
    let order = !by
        && (before.is_empty()
            || text[first..].starts_with(char::is_uppercase)
            || text[..first]
                .trim_end()
                .ends_with([',', ':', ';', '(', '"', '“']));
    // The noun: "a failed read is logged", "a good read."
    let closes = text[end..].trim_start().is_empty()
        || text[end..].trim_start().starts_with(['.', '!', '?']);
    let noun = next.is_some_and(|k| {
        text[end..spans[k].0].trim().is_empty()
            && matches!(
                lower[k].as_str(),
                "is" | "was" | "will" | "can" | "should" | "must"
            )
    }) || (closes
        && earlier
            .iter()
            .rev()
            .take(2)
            .any(|&k| matches!(lower[k].as_str(), "a" | "an")));
    if order
        || noun
        || plain_form(&before)
        || causative(text, spans, lower, &earlier)
        || nearest(&before).0 == Some("please")
    {
        return Some(false);
    }
    // The words before "read", past the adverbs.
    let subject: Vec<usize> = earlier
        .iter()
        .copied()
        .filter(|&k| !SKIPPED.contains(&lower[k].as_str()) && !is_adverb(&lower[k]))
        .collect();
    if after_have_or_be(&before) || singular(text, spans, lower, &subject) {
        return Some(true);
    }
    let habitual = words.iter().any(|&k| {
        HABITUAL.contains(&lower[k].as_str())
            || (matches!(lower[k].as_str(), "every" | "each")
                && lower
                    .get(k + 1)
                    .is_some_and(|t| TIMES.contains(&t.as_str())))
    });
    if habitual {
        return Some(false);
    }
    if words.iter().any(|&k| says_past(text, spans, lower, k)) {
        return Some(true);
    }
    if bare_plural(lower, &subject) {
        return Some(false);
    }
    // The tense of the sentence's other verbs, when they agree.
    let others = || words.iter().copied().filter(|&k| k != n);
    let present = others().any(|k| PRESENT_VERBS.contains(&lower[k].as_str()));
    let past = others().any(|k| {
        PAST_VERBS.contains(&lower[k].as_str())
            || (lower[k].ends_with("ed")
                && k > 0
                && matches!(
                    lower[k - 1].as_str(),
                    "i" | "we" | "they" | "you" | "he" | "she" | "and"
                ))
    });
    (present != past).then_some(past)
}

/// "have Mouthy read", "let Tom read": a name or object after a verb that
/// takes the plain form.
fn causative(
    text: &str,
    spans: &[(usize, usize, usize)],
    lower: &[String],
    earlier: &[usize],
) -> bool {
    let [.., verb, object] = earlier else {
        return false;
    };
    let name = text[spans[*object].0..].starts_with(char::is_uppercase)
        && !matches!(lower[*object].as_str(), "i");
    let object_pronoun = matches!(
        lower[*object].as_str(),
        "him" | "her" | "them" | "me" | "us"
    );
    let first = earlier.len() == 2;
    let verb = lower[*verb].as_str();
    (name || object_pronoun)
        && (PLAIN_FORM.contains(&verb) || (!first && matches!(verb, "have" | "has" | "had")))
}

/// "quickly", "widely": a word ending in "ly" is taken for an adverb.
fn is_adverb(word: &str) -> bool {
    word.len() > 4 && word.ends_with("ly")
}

/// "he read", "the king read", "Tom read", "everyone read": a present would be "reads".
fn singular(
    text: &str,
    spans: &[(usize, usize, usize)],
    lower: &[String],
    subject: &[usize],
) -> bool {
    let Some((&w, rest)) = subject.split_last() else {
        return false;
    };
    let word = lower[w].as_str();
    if SINGULAR.contains(&word) {
        return true;
    }
    let plural = PLURALS.contains(&word) || (word.ends_with('s') && !word.ends_with("ss"));
    if plural
        || NOT_NOUNS.contains(&word)
        || DETERMINERS.contains(&word)
        || HAVE_OR_BE.contains(&base(word))
        || PLAIN_FORM.contains(&base(word))
    {
        return false;
    }
    let determined = rest
        .iter()
        .rev()
        .take(2)
        .any(|&k| DETERMINERS.contains(&lower[k].as_str()));
    determined || text[spans[w].0..].starts_with(|c: char| c.is_uppercase())
}

/// "Voices read", "most people read", "kids who read": a plural with no
/// determiner speaks of things in general.
fn bare_plural(lower: &[String], subject: &[usize]) -> bool {
    let mut words = subject.iter().rev().map(|&k| lower[k].as_str());
    let mut word = words.next();
    if matches!(word, Some("who" | "that")) {
        word = words.next();
    }
    let Some(word) = word else {
        return false;
    };
    let plural = PLURALS.contains(&word) || (word.ends_with('s') && !word.ends_with("ss"));
    plural && !NOT_NOUNS.contains(&word) && words.next().is_none_or(|w| !DETERMINERS.contains(&w))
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
        // No word near the second tells, so misaki-rs's tagger decides.
        assert_eq!(
            said("I read it yesterday. You read too fast."),
            "I [read](/ɹˈɛd/) it yesterday. You read too fast."
        );
        assert_eq!(
            said("She read it. Did she read it?"),
            "She [read](/ɹˈɛd/) it. Did she [read](/ɹˈiːd/) it?"
        );
        assert_eq!(said("The read-only file"), "The [read](/ɹˈiːd/)-only file");
        assert_eq!(said("[read](/x/) it"), "[read](/x/) it");
    }

    /// Whether the session reads the first "read" in `sentence` as past.
    fn reads_past(g2p: &misaki_rs::G2P, dialect: Dialect, sentence: &str) -> bool {
        let tokens = g2p
            .g2p(&prepared_english(g2p, dialect, &normalize(sentence)))
            .unwrap()
            .1;
        tokens
            .iter()
            .find(|t| t.text.to_ascii_lowercase().split('-').any(|p| p == "read"))
            .and_then(|t| t.phonemes.as_deref())
            .is_some_and(|p| p.replace(['ˈ', 'ˌ'], "").contains("ɹɛd"))
    }

    /// The fixture's sentences: a review's, narrative, news and email ones
    /// written for this, and unseen ones the rule was not tuned on, with how
    /// many of each the voice reads right (plain misaki-rs 0.12: 22, 25, 29).
    #[test]
    fn read_is_right_in_most_sentences() {
        const RIGHT: &[(&str, usize)] = &[("review", 29), ("written", 31), ("unseen", 35)];
        let table = include_str!("fixtures/read-tense.tsv");
        for dialect in [Dialect::British, Dialect::American] {
            let g2p = english_g2p(dialect);
            let mut wrong = Vec::new();
            for (set, floor) in RIGHT {
                let mut right = 0;
                for line in table.lines().filter(|l| l.starts_with(&format!("{set}\t"))) {
                    let [_, tense, sentence] = line.splitn(3, '\t').collect::<Vec<_>>()[..] else {
                        panic!("{line}");
                    };
                    if reads_past(&g2p, dialect, sentence) == (tense == "past") {
                        right += 1;
                    } else {
                        wrong.push(format!("{set}: {sentence}"));
                    }
                }
                assert!(
                    right >= *floor,
                    "{dialect:?} {set}: {right}, wrong: {wrong:#?}"
                );
            }
        }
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

    /// Through the whole reading: codes ("GPT-4", "Kokoro-82M") lose their
    /// hyphen before `expand_numbers` reads a number in them as a year; it
    /// makes ranges "to" and a lone minus "minus"; dates and phone numbers
    /// lose theirs after.
    #[test]
    fn hyphens_before_a_number_are_no_minus() {
        let g2p = english_g2p(Dialect::British);
        let reading = |text: &str| prepared_english(&g2p, Dialect::British, &normalize(text));
        let read = |text: &str| g2p.g2p(&reading(text)).unwrap().0;
        for code in ["GPT-4", "GPT-4o", "UTF-8", "SHA-256", "Kokoro-82M"] {
            assert!(!read(code).contains("mˈInəs"), "{code}: {}", read(code));
        }
        assert_eq!(reading("Windows-1252"), "Windows twelve fifty-two");
        assert_eq!(reading("ISO-8859-1"), "ISO eighty-eight fifty-nine 1");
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
