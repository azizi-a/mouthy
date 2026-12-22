//! English the local voice reads better by rule than by misaki-rs's lexicon:
//! "read" in the tense a word next to it makes certain ("to read", "has
//! read", "she read"), and otherwise present, as misaki-rs 0.6 read it, since
//! 0.12's tagger reads most present "read" as "red"; lowercase
//! "id" as letters; a few words said Mouthy's way, and those the supplement
//! reads only whole; and hyphens that are no minus sign.

use super::english_words;
use super::local::Dialect;
use super::supplement;
use misaki_rs::lexicon::{Lexicon, PhonemeEntry};
use misaki_rs::Language;

/// Adverbs between a word and the one before that decides its form: "has
/// already read", "were never used to".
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
/// Words that open a noun phrase: "the read prompt", "does the app read".
const DETERMINERS: &[&str] = &[
    "the", "a", "an", "this", "that", "my", "your", "his", "her", "its", "our", "their", "each",
    "every", "another",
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

/// Verbs before "used to" that make it "accustomed": "get used to it".
const GET: &[&str] = &[
    "get", "gets", "got", "gotten", "getting", "become", "becomes", "became", "becoming", "grow",
    "grows", "grew", "grown", "growing",
];
const BE: &[&str] = &["am", "is", "are", "was", "were", "be", "been", "being"];
/// Subjects before a form of be that make "used to" "accustomed": "we were
/// used to it", but not "it is used to this day".
const PERSONS: &[&str] = &["i", "you", "we", "they", "he", "she"];
const PERSONS_BE: &[&str] = &["i'm", "you're", "we're", "they're", "he's", "she's"];
/// After "used to the", words that make it a measure of use, not what one is
/// used to: "used to the fullest", "used to the point of".
const DEGREES: &[&str] = &[
    "fullest", "full", "max", "maximum", "limit", "point", "last", "benefit",
];
/// After "used to a", "an", "some" or "its", adjectives of the same: "used to
/// a large extent".
const DEGREE_ADJECTIVES: &[&str] = &[
    "large", "great", "certain", "lesser", "greater", "full", "fullest", "maximum",
];
/// Words that open a noun phrase after "used to": "used to the noise", "used to it".
const NOUN_STARTS: &[&str] = &[
    "the",
    "a",
    "an",
    "this",
    "that",
    "these",
    "those",
    "my",
    "your",
    "his",
    "her",
    "its",
    "our",
    "their",
    "it",
    "them",
    "him",
    "me",
    "us",
    "you",
    "everything",
];
/// Words ending in "ing" that are no "-ing" form of a verb: "used to bring".
const NOT_GERUNDS: &[&str] = &[
    "bring",
    "string",
    "ring",
    "sing",
    "king",
    "thing",
    "spring",
    "swing",
    "sting",
    "cling",
    "wing",
    "ping",
    "nothing",
    "something",
    "anything",
    "everything",
];
/// Words straight before "minute" that, with a noun after it, make it "tiny":
/// "her minute details", "in minute detail"; not "five minute", "last-minute".
const TINY_OPENERS: &[&str] = &[
    "the", "her", "his", "its", "their", "my", "your", "our", "in", "such", "these", "those",
];
/// Things that rip: "a tear in the sleeve".
const RIPS: &[&str] = &[
    "dress",
    "shirt",
    "sleeve",
    "jeans",
    "trousers",
    "fabric",
    "cloth",
    "seam",
    "paper",
    "page",
    "sail",
    "tent",
    "net",
    "curtain",
    "canvas",
    "bag",
    "upholstery",
    "muscle",
    "ligament",
    "tendon",
    "cartilage",
    "meniscus",
    "retina",
    "skin",
];
/// Nouns after which "minute" is "tiny": "minute details".
const TINY: &[&str] = &[
    "detail",
    "details",
    "amount",
    "amounts",
    "particle",
    "particles",
    "difference",
    "differences",
    "quantity",
    "quantities",
];
/// Words after which "lead" is the metal: "lead pipes".
const METAL: &[&str] = &["pipe", "pipes", "paint", "poisoning", "acetate"];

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
    // Names misaki-rs lacks, which "-ise" would read as "-ize".
    ("Denise", "dənˈiːz", "dənˈiz"),
    ("Elise", "ɪlˈiːz", "əlˈiz"),
    ("Elouise", "ˌɛluːˈiːz", "ˌɛluˈiz"),
    ("Annelise", "ˈanəlˌiːs", "ˈænəlˌis"),
    ("Lise", "lˈiːz", "lˈiz"),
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
            "read" => read(lexicon, past(text, &spans, &lower, n)),
            "used" | "tear" | "minute" | "bow" | "lead" => sense(text, &spans, &lower, n, lexicon),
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

/// "used", "tear", "minute", "bow" or "lead" where a word next to it makes
/// the sense certain and misaki-rs's tagger takes the other one: "am used to
/// the noise", "a tear in the sleeve", "minute details", "the ship's bow",
/// "made of lead".
fn sense(
    text: &str,
    spans: &[(usize, usize, usize)],
    lower: &[String],
    n: usize,
    lexicon: &Lexicon,
) -> Option<String> {
    let sentence = spans[n].2;
    let word = |k: usize| {
        lower
            .get(k)
            .filter(|_| spans[k].2 == sentence)
            .map(String::as_str)
    };
    let (next, after) = (word(n + 1), word(n + 2));
    let before = |back: usize| n.checked_sub(back).and_then(word);
    match lower[n].as_str() {
        "used" => {
            let earlier: Vec<&str> = (0..n).filter_map(word).collect();
            let accustomed = match nearest(&earlier) {
                (Some(verb), _) if GET.contains(&verb) || PERSONS_BE.contains(&verb) => true,
                (Some(verb), Some(subject)) => {
                    BE.contains(&base(verb)) && PERSONS.contains(&subject)
                }
                _ => false,
            };
            let gerund = |w: &str| w.len() > 4 && w.ends_with("ing") && !NOT_GERUNDS.contains(&w);
            let object = after.is_some_and(|w| NOUN_STARTS.contains(&w) || gerund(w));
            let then = word(n + 3);
            let degree = matches!((after, then), (Some("this"), Some("day")))
                || (after == Some("the") && then.is_some_and(|w| DEGREES.contains(&w)))
                || (matches!(after, Some("a" | "an" | "some" | "the" | "its" | "their"))
                    && then.is_some_and(|w| DEGREE_ADJECTIVES.contains(&w)));
            (accustomed && next == Some("to") && object && !degree)
                .then(|| tagged(lexicon, "used", "VBD"))?
        }
        "tear" => {
            let ripped = |k: usize| word(k).is_some_and(|w| RIPS.contains(&w));
            let rip_in = next == Some("in")
                && (matches!(after, Some("it" | "them"))
                    || (after.is_some_and(|w| DETERMINERS.contains(&w))
                        && (ripped(n + 3) || ripped(n + 4))));
            let wear = before(2) == Some("wear") && before(1) == Some("and");
            // "shed a tear in the tent": the teardrop.
            let shed =
                (1..=3).any(|back| matches!(before(back), Some("shed" | "sheds" | "shedding")));
            ((rip_in && !shed) || wear).then(|| tagged(lexicon, "tear", "VERB"))?
        }
        "minute" => {
            let opened = before(1).is_some_and(|w| TINY_OPENERS.contains(&w))
                && text[spans[n - 1].1..spans[n].0].trim().is_empty();
            (opened && next.is_some_and(|w| TINY.contains(&w)))
                .then(|| tagged(lexicon, "minute", "ADJ"))?
        }
        "bow" => {
            let port = before(1) == Some("port")
                && matches!(before(2), Some("the" | "her" | "his" | "its"));
            let ship =
                port || matches!(
                    before(1),
                    Some("ship's" | "boat's" | "vessel's" | "starboard")
                ) || (next == Some("of")
                    && after == Some("the")
                    && matches!(word(n + 3), Some("ship" | "boat" | "vessel")))
                    || (next == Some("and") && after == Some("stern"));
            ship.then(|| tagged(lexicon, "bow", "VERB"))?
        }
        "lead" => {
            let rest = text[spans[n].1..].trim_start();
            let closes = rest.is_empty() || rest.starts_with(['.', ',', ';', ':', '!', '?', ')']);
            let made_of = before(2) == Some("made")
                && before(1) == Some("of")
                && (closes || matches!(next, Some("and" | "or")));
            let metal = made_of || next.is_some_and(|w| METAL.contains(&w));
            metal.then(|| "lˈɛd".to_string())
        }
        _ => None,
    }
}

/// The reading `lexicon`'s gold entry for `word` gives under `tag`.
fn tagged(lexicon: &Lexicon, word: &str, tag: &str) -> Option<String> {
    match lexicon.golds.get(word)? {
        PhonemeEntry::Tagged(forms) => forms.get(tag)?.clone(),
        PhonemeEntry::Simple(_) => None,
    }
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

/// "to read", "can't read", "did she read", "let's read", "let them read",
/// "does the app read", "does he or she read".
fn plain_form(before: &[&str]) -> bool {
    let subject = match before {
        [.., verb, determiner, noun] if DETERMINERS.contains(determiner) => {
            *verb != "to" && PLAIN_FORM.contains(&base(verb)) && !PRONOUNS.contains(noun)
        }
        [.., verb, "he" | "she", "or", "he" | "she"] | [.., verb, "he" | "she", "he" | "she"] => {
            PLAIN_FORM.contains(&base(verb))
        }
        _ => false,
    };
    subject
        || match nearest(before) {
            (Some(word), _) if PLAIN_FORM.contains(&base(word)) => true,
            (Some(pronoun), Some(verb)) => {
                PRONOUNS.contains(&pronoun) && PLAIN_FORM.contains(&base(verb))
            }
            _ => false,
        }
}

/// "has read", "is read", "I've read", "isn't read", "have you read"; not
/// "all you have to do is read".
fn after_have_or_be(before: &[&str]) -> bool {
    let (Some(word), verb) = nearest(before) else {
        return false;
    };
    if matches!(word, "is" | "was") && matches!(verb, Some("do" | "does" | "did")) {
        return false;
    }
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

/// Whether the `n`th word, "read", is past: only where a word near it leaves
/// no doubt; otherwise the present, as misaki-rs 0.6 read it.
fn past(text: &str, spans: &[(usize, usize, usize)], lower: &[String], n: usize) -> bool {
    let (begin, end, sentence) = spans[n];
    // "read-only", "read-along"
    if text[end..].starts_with('-') {
        return false;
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
            return true;
        }
        earlier.pop();
    }
    let first = prefix.map_or(begin, |k| spans[k].0);
    let before: Vec<&str> = earlier.iter().map(|&k| lower[k].as_str()).collect();
    let next = words.iter().copied().find(|&k| k > n);
    // An order: "Read the notes.", "_Read more_"; "Read by millions" is not one.
    let order = next.is_none_or(|k| lower[k] != "by")
        && (before.is_empty() || text[first..].starts_with(char::is_uppercase));
    if order
        || noun(text, spans, lower, &before, n)
        || plain_form(&before)
        || nearest(&before).0 == Some("please")
    {
        return false;
    }
    // "she read": the present would be "reads".
    let he_or_she = matches!(nearest(&before).0, Some("he" | "she"));
    // "have read access", "is read/write": the kind of access, no participle.
    let after = next.map(|k| lower[k].as_str());
    let then = next
        .and_then(|k| words.iter().copied().find(|&j| j > k))
        .map(|j| lower[j].as_str());
    let comma = text[end..].trim_start().starts_with(',');
    // "is read only.", not "are read only where".
    let read_only = next.is_some_and(|k| {
        lower[k] == "only" && {
            let rest = text[spans[k].1..].trim_start();
            rest.is_empty() || rest.starts_with(['.', ',', ';', ':', '!', '?', ')'])
        }
    });
    let modifier = text[end..].starts_with('/')
        || read_only
        || matches!(after, Some("access" | "permission" | "permissions"))
        || (comma && after == Some("write"))
        || (matches!(after, Some("and" | "or")) && then == Some("write"));
    he_or_she
        || (!modifier && after_have_or_be(&before))
        || words.iter().any(|&k| says_past(text, spans, lower, k))
}

/// The noun: "the read prompt", and "a good read." or "a failed read is
/// logged" (a verb would have an object).
fn noun(
    text: &str,
    spans: &[(usize, usize, usize)],
    lower: &[String],
    before: &[&str],
    n: usize,
) -> bool {
    let end = spans[n].1;
    let rest = text[end..].trim_start();
    let closes = rest.is_empty() || rest.starts_with(['.', '!', '?']);
    let copula = lower.get(n + 1).is_some_and(|w| {
        matches!(w.as_str(), "is" | "was") && text[end..spans[n + 1].0].trim().is_empty()
    });
    match before {
        [.., word] if DETERMINERS.contains(word) && !matches!(*word, "that" | "her") => true,
        [.., "a" | "an", word] => (closes || copula) && !PRONOUNS.contains(word),
        _ => false,
    }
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
    use crate::tts::local::{english_g2p, in_vocab, prepared_english, Dialect};
    use crate::tts::text::normalize;

    fn said(text: &str) -> String {
        words(text, &english_g2p(Dialect::British).lexicon)
    }

    #[test]
    fn read_is_present_unless_a_word_next_to_it_says_past() {
        assert_eq!(
            said("It has already been read."),
            "It has already been [read](/ɹˈɛd/)."
        );
        assert_eq!(
            said("They haven't read it. I've read it."),
            "They haven't [read](/ɹˈɛd/) it. I've [read](/ɹˈɛd/) it."
        );
        // The present after "she" would be "reads".
        assert_eq!(
            said("She read it. Did she read it?"),
            "She [read](/ɹˈɛd/) it. Did she [read](/ɹˈiːd/) it?"
        );
        assert_eq!(
            said("The book she read was long."),
            "The book she [read](/ɹˈɛd/) was long."
        );
        assert_eq!(said("The read-only file"), "The [read](/ɹˈiːd/)-only file");
        assert_eq!(said("[read](/x/) it"), "[read](/x/) it");
        // No cue: the present, as misaki-rs 0.6 read it, even for a past.
        for text in ["Voices read each sentence.", "The detective read the note."] {
            assert!(said(text).contains("[read](/ɹˈiːd/)"), "{text}");
        }
    }

    /// Whether `g2p` reads the first "read" in `text` as past.
    fn reads_past(g2p: &misaki_rs::G2P, text: &str) -> bool {
        let tokens = g2p.g2p(text).unwrap().1;
        tokens
            .iter()
            .find(|t| t.text.to_ascii_lowercase().split('-').any(|p| p == "read"))
            .and_then(|t| t.phonemes.as_deref())
            .is_some_and(|p| p.replace(['ˈ', 'ˌ'], "").contains("ɹɛd"))
    }

    /// Whether the rule makes the first "read" in `text` past.
    fn ruled_past(text: &str) -> bool {
        let spans = word_spans(text);
        let lower: Vec<String> = spans
            .iter()
            .map(|&(a, b, _)| text[a..b].to_ascii_lowercase())
            .collect();
        lower
            .iter()
            .position(|w| w == "read")
            .is_some_and(|n| past(text, &spans, &lower, n))
    }

    /// The fixture's sentences: three reviews', narrative, news and email ones
    /// written for this, and unseen ones, with how many of each the voice
    /// reads right; a present is read as past only where a word says so.
    #[test]
    fn read_is_right_in_most_sentences() {
        const RIGHT: &[(&str, usize)] = &[
            ("review", 12),
            ("written", 21),
            ("unseen", 22),
            ("review2", 30),
            ("review3", 13),
        ];
        let table = include_str!("fixtures/read-tense.tsv");
        for dialect in [Dialect::British, Dialect::American] {
            let g2p = english_g2p(dialect);
            for (set, floor) in RIGHT {
                let (mut right, mut uncued) = (0, Vec::new());
                for line in table.lines().filter(|l| l.starts_with(&format!("{set}\t"))) {
                    let [_, tense, sentence] = line.splitn(3, '\t').collect::<Vec<_>>()[..] else {
                        panic!("{line}");
                    };
                    let text = normalize(sentence);
                    let past = reads_past(&g2p, &prepared_english(&g2p, dialect, &text));
                    right += usize::from(past == (tense == "past"));
                    if past && tense != "past" && !ruled_past(&text) {
                        uncued.push(sentence);
                    }
                }
                assert!(uncued.is_empty(), "{dialect:?} {set}: {uncued:#?}");
                assert!(right >= *floor, "{dialect:?} {set}: {right}");
            }
        }
    }

    /// The phonemes `g2p` gives the first `word` in `text`.
    fn reading_of(g2p: &misaki_rs::G2P, text: &str, word: &str) -> String {
        g2p.g2p(text)
            .unwrap()
            .1
            .into_iter()
            .find(|t| t.text.to_lowercase().split('-').next() == Some(word))
            .and_then(|t| t.phonemes)
            .unwrap_or_default()
    }

    /// Each fixture sentence's word in the sense a word next to it settles
    /// ("cue"), or as plain misaki-rs reads it ("control").
    #[test]
    fn a_word_next_to_it_settles_used_tear_minute_bow_and_lead() {
        let table = include_str!("fixtures/heteronym-cues.tsv");
        for dialect in [Dialect::British, Dialect::American] {
            let g2p = english_g2p(dialect);
            let plain = misaki_rs::G2P::new(dialect.language());
            for line in table.lines() {
                let [kind, word, sentence] = line.splitn(3, '\t').collect::<Vec<_>>()[..] else {
                    panic!("{line}");
                };
                let text = normalize(sentence);
                let ours = reading_of(&g2p, &prepared_english(&g2p, dialect, &text), word);
                if kind == "cue" {
                    let sense = match word {
                        "used" => ours.contains("st"),
                        "tear" | "lead" => ours.contains('ɛ'),
                        "minute" => ours.contains("mI"),
                        "bow" => ours.contains('W'),
                        _ => panic!("{word}"),
                    };
                    assert!(sense, "{dialect:?}: {sentence}: {ours}");
                } else {
                    let before = reading_of(&plain, &text, word);
                    assert_eq!(ours, before, "{dialect:?}: {sentence}");
                }
            }
        }
    }

    #[test]
    fn read_is_plain_after_a_modal_and_past_after_have_be_or_a_time() {
        let reed = |text: &str| said(text).contains("](/ɹˈiːd/)");
        let red = |text: &str| said(text).contains("](/ɹˈɛd/)");
        for text in [
            "Let's read the docs.",
            "Did you read it yesterday?",
            "Didn't he read it last week?",
            "I wanted to read it yesterday.",
            "Does the app read PDF files?",
            "Read the last line.",
            "Please read the notes from last year.",
            "Press it to read the text you last copied.",
            "It's a good read.",
            "Disable the read prompt.",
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
            "She is a well-read woman.",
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
    fn said_words_are_in_kokoros_symbols() {
        for (word, british, american) in SAID {
            let symbols = format!("{british}{american}");
            assert!(symbols.chars().all(in_vocab), "{word}");
        }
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
