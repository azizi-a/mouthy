//! The Kokoro v1.0 files Mouthy can download: onnx-community's ONNX export of
//! Kokoro-82M (Apache-2.0), pinned to one revision so the sizes and sha256
//! below (the repo's LFS metadata) always describe what the URL serves.
//!
//! A voice reads text in the language it was trained on; an unknown prefix
//! reads as American English.
//!
//! The Japanese dictionary is jpreprocess's own v0.15.0 release asset, with
//! our sha256 of it.

use super::{ja_dictionary, local};
use crate::settings::ModelVariant;
use serde::Serialize;
use specta::Type;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const REVISION_URL: &str = "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231";

/// Id, variant, path in the repo, size, sha256.
const MODELS: &[(&str, ModelVariant, &str, u64, &str)] = &[
    (
        "int8",
        ModelVariant::Int8,
        "onnx/model_quantized.onnx",
        92_361_116,
        "fbae9257e1e05ffc727e951ef9b9c98418e6d79f1c9b6b13bd59f5c9028a1478",
    ),
    (
        "fp32",
        ModelVariant::Fp32,
        "onnx/model.onnx",
        325_532_232,
        "8fbea51ea711f2af382e88c833d9e288c6dc82ce5e98421ea61c058ce21a34cb",
    ),
];

/// The Japanese dictionary's only source, a release asset GitHub lets its
/// owner replace or delete: the sha256 below catches a replacement.
const DICTIONARY_URL: &str =
    "https://github.com/jpreprocess/jpreprocess/releases/download/v0.15.0/naist-jdic-jpreprocess.tar.gz";

/// Id, size and sha256 of the Japanese dictionary's archive. Linux CI
/// downloads the same file for the tests that read with it.
const DICTIONARY: (&str, u64, &str) = (
    "naist-jdic",
    28_668_638,
    "8a930bbc57bf4adcf521d53544c7dc9ab8ab3aa997a591b1b1608dc5539017b8",
);

/// Every voice file is 510 style rows of 256 f32.
const VOICE_SIZE: u64 = 522_240;

/// Every v1.0 voice. The first letter of an id names the voice's language,
/// the second its gender.
#[rustfmt::skip]
const VOICES: &[(&str, &str)] = &[
    ("bf_alice", "08afa6ba24da61ea5e8efa139e5aadc938d83f0a6da5a900adaf763ac1da5573"),
    ("bf_emma", "669fe0647f9dd04fcab92f1439a40eeb4c8b4ab1f82e4996fe3d918ce4a63b73"),
    ("bf_isabella", "3754352c4aaa46d17f27654ab7518d65b62ad6163a0f55a5f4330c2da2c4e94f"),
    ("bf_lily", "5e0ee32ebe64a467124976b14e69590746f1c4ce41a12b587a50c862edfea335"),
    ("bm_daniel", "6b3194bbceffb746733cbc22c8f593dd44e401a71d53895a2dca891bc595a1e8"),
    ("bm_fable", "f889083196807b4adb15e9204252165f503b8d33d3982e681c52443c49d798f1"),
    ("bm_george", "c4b235a4c1f2cd3b939fed08b899ce9385638b763f7b73a59616c4fc9bd6c9bc"),
    ("bm_lewis", "b8f671cef828c30e66fdf0b0756a76bba58f6bb3398cbbf27058642acbcedb97"),
    ("af_alloy", "c4a6b876047fd7fb472edf4ebd63cfac7c3b958a7cae7c106e8f038ca6308c45"),
    ("af_aoede", "4a004c33430762e2461eedb2013fad808ef4ab3121f5300f554476caf58d8361"),
    ("af_bella", "f69d836209b78eb8c66e75e3cda491e26ea838a3674257e9d4e5703cbaf55c8b"),
    ("af_heart", "d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b"),
    ("af_jessica", "a240a5e3c15b43563d6e923bdca8ef5613a23471d9b77653694012435df23bd8"),
    ("af_kore", "9be5221b6a941c04b561959b8ff0b06e809444dcc4ab7e75a7b23606f691819e"),
    ("af_nicole", "cd2191ab31b914ed7b318416b0e4440fdf392ddad9106a060819aa600a64f59a"),
    ("af_nova", "18778272caa0d0eebaea251c35fd635f038434f9eee5e691d02a174bd328414f"),
    ("af_river", "00a2bcf82b1d86e8f19902ede58c65ccf6c0e43b44b7d74fad54e5d8933c9c30"),
    ("af_sarah", "4409fbc125afabacc615d94db5398d847006a737b0247d6892b7a9a0007a2f0a"),
    ("af_sky", "4435255c9744f3f31659e0d714ab7689bf65d9e77ec1cce060f083912614f0b9"),
    ("am_adam", "162b035ed91cfc48b6046982184c645f72edcdd1b82843347f605d7bf7b15716"),
    ("am_echo", "3968b92c3c4cd1c4416dbded36c13eaa388a90d5788d02a13e4d781f5f8cf3c3"),
    ("am_eric", "e8b5be17edd1e3636901ce7598baafe2dc8dd8ff707a0c23bf9e461add7e2832"),
    ("am_fenrir", "c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43"),
    ("am_liam", "52403be32fd047c6a44517cb0bcd6b134f2a18baa73e70ef41651e0eab921ade"),
    ("am_michael", "1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1"),
    ("am_onyx", "da5d135b424164916d75a68ffb4c2abce3d7d5ccc82dd1ee6cf447ce286145e6"),
    ("am_puck", "fcf73c989033e9233e0b98713eca600c8c74dcc1614b37009d5450ff4a2274a0"),
    ("am_santa", "61150cf726ab6c5ed7a99f90a304f91f5a72c00c592e89ec94e5df11c319227a"),
    ("jf_alpha", "56b479360aad9f367aeb8cef908f9201cf48b4555e488c5f4590c9dfcd978bb6"),
    ("jf_gongitsune", "0f1181f3772d27b7c12aaf4bcd71e31b186c4146e330d074a3dc64ee392af396"),
    ("jf_nezumi", "13cb71eebb0b48739d444558322aa35a8c9a489b80e1e631f14d2e6aea93026b"),
    ("jf_tebukuro", "29c6c0561b4288d59639677bebe7533c919743d5ea68d0d2ae992644beea6696"),
    ("jm_kumo", "09e959d239724c734d65661f06f14cdabcddfd476bfaaad905a937099ae9e64f"),
    ("zf_xiaobei", "5dde6e1c9c4f12c8b327bc29c0cee361a23b52b952c04636858ba637ec66e640"),
    ("zf_xiaoni", "08892b62a39af0a615cd0581238db7e19e44c578e8fa0bfd0e586e93327d9cba"),
    ("zf_xiaoxiao", "03adb5d5e3ddd88b047954e974e651cb0a4b524c985057e5d872e962c7be1169"),
    ("zf_xiaoyi", "bc1555c5c486099196ac254bae5e0bb543c121952a3092f50b7d8724f1bc36b3"),
    ("zm_yunjian", "de48a00bdbf3649f07162269a2b6e0513604389bfac8a2e6c75cb34b323ad6fa"),
    ("zm_yunxi", "7243892fb4e560d47014090ddf010f8b8b790f3c6b029ff82b2ac06aa4e27c8b"),
    ("zm_yunxia", "6b2b8fc15b3df19a368daebe5c581c7fabf433ee5b8a17ffd6b3d723cff8936d"),
    ("zm_yunyang", "261e2c89470534dbbcb8fd98b8fdc495ec94063d9bb6c8277f7be43cccba3f42"),
    ("ef_dora", "f66ec66bd295acb18372e37008533a9a3228483ccd294e7538d5d9294ac9a532"),
    ("em_alex", "27809e9eafdcbcfff90a3016c697568676531de2a2c39cee29c96c7bd6b83e95"),
    ("em_santa", "ad43b774e1ca24d05c6161297d8aeb770ac3d29bb95daf516727af5f7d543683"),
    ("ff_siwis", "a35f5675ad08948e326ae75fd0ea16ba5d0042e4f76b5f3d1df77d0a48c54861"),
    ("hf_alpha", "040be6a4425411cc01fda5fd06693c76bfa78572632852bc8cda9c99232ffb56"),
    ("hf_beta", "cd83ae0bb9b2e4e4fb92b4973bd8d1822ca0036d3c498bf4fc89aa8e33917cc7"),
    ("hm_omega", "b02d9222d9ed00ce26b302173a862c2c93f96cc40b5c422b8d14910b9ff34137"),
    ("hm_psi", "644daf88ba8aeb7bd08950bbdcd4453bb280864e49dc4df93fabc6be32e03f37"),
    ("if_sara", "409b69248798fcdc2542330c76953d230710f19b057e59cb82fdc3c4cf71265c"),
    ("im_nicola", "bc578e510d52a96d6940d46f12e96d7b3df00905dbea075113226d100e6e1ab0"),
    ("pf_dora", "3da7b5b2d91847ebf5646f57631af6ececae3c29a89cd300f06edf9aa6cfe9ee"),
    ("pm_alex", "0175c753f59c54e7fd5a995bedef0c5ff2fb67e0043dd3dcb2ae74ec2acbeb2a"),
    ("pm_santa", "8b012db3185778afe2e45a62cbad69db73021774fe68dda634bcc748a982eede"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum ModelFileKind {
    Model,
    Voice,
    Dictionary,
}

/// The language a voice was trained on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VoiceLanguage {
    AmericanEnglish,
    BritishEnglish,
    Japanese,
    Mandarin,
    Spanish,
    French,
    Hindi,
    Italian,
    BrazilianPortuguese,
}

impl VoiceLanguage {
    /// From the id's first letter in either case, as Kokoro names its voices.
    pub(crate) fn of(voice: &str) -> Option<Self> {
        Some(match voice.chars().next()?.to_ascii_lowercase() {
            'a' => Self::AmericanEnglish,
            'b' => Self::BritishEnglish,
            'j' => Self::Japanese,
            'z' => Self::Mandarin,
            'e' => Self::Spanish,
            'f' => Self::French,
            'h' => Self::Hindi,
            'i' => Self::Italian,
            'p' => Self::BrazilianPortuguese,
            _ => return None,
        })
    }
}

/// One downloadable file: where it comes from, how to check it, where it goes.
#[derive(Clone, Debug)]
pub struct CatalogFile {
    /// A model variant (`int8`) or a voice (`bm_lewis`).
    pub id: String,
    pub kind: ModelFileKind,
    pub url: String,
    pub size: u64,
    pub sha256: &'static str,
    /// Where the download goes.
    pub path: PathBuf,
    /// A voice's language; `None` for a model or the dictionary.
    pub language: Option<VoiceLanguage>,
}

impl CatalogFile {
    /// Whether the file is ready to use: the dictionary once unpacked.
    pub fn installed(&self) -> bool {
        match self.kind {
            ModelFileKind::Dictionary => self.path.parent().is_some_and(|models_dir| {
                ja_dictionary::installed(&ja_dictionary::dir(models_dir))
            }),
            ModelFileKind::Model | ModelFileKind::Voice => self.path.is_file(),
        }
    }
}

/// Every file: models, voices, then the dictionary.
pub fn all(models_dir: &Path) -> Vec<CatalogFile> {
    let models = MODELS
        .iter()
        .map(|&(id, variant, remote, size, sha256)| CatalogFile {
            id: id.to_string(),
            kind: ModelFileKind::Model,
            url: format!("{REVISION_URL}/{remote}"),
            size,
            sha256,
            path: local::model_path(models_dir, variant),
            language: None,
        });
    let voices = VOICES.iter().filter_map(|&(id, sha256)| {
        Some(CatalogFile {
            id: id.to_string(),
            kind: ModelFileKind::Voice,
            url: format!("{REVISION_URL}/voices/{id}.bin"),
            size: VOICE_SIZE,
            sha256,
            path: local::voice_path(models_dir, id)?,
            language: VoiceLanguage::of(id),
        })
    });
    let (id, size, sha256) = DICTIONARY;
    let dictionary = CatalogFile {
        id: id.to_string(),
        kind: ModelFileKind::Dictionary,
        url: DICTIONARY_URL.to_string(),
        size,
        sha256,
        path: ja_dictionary::archive(models_dir),
        language: None,
    };
    models.chain(voices).chain([dictionary]).collect()
}

pub fn find(models_dir: &Path, id: &str) -> Option<CatalogFile> {
    all(models_dir).into_iter().find(|file| file.id == id)
}

// How a voice is shown, as `src/lib/utils/voiceName.ts` shows it in Settings;
// both are tested against `fixtures/voice-names.tsv`. Display only: the id is
// what is stored, typed after `--voice` and logged.

/// What follows a Kokoro-style prefix (`bf_`): a language letter, then the
/// gender.
fn after_kokoro_prefix(id: &str) -> Option<&str> {
    let bytes = id.as_bytes();
    let prefixed = bytes.len() >= 3
        && bytes[0].is_ascii_lowercase()
        && matches!(bytes[1], b'f' | b'm')
        && bytes[2] == b'_';
    prefixed.then(|| &id[3..])
}

/// `bf_emma` → "Emma"; any other id is shown as it is. Names are not translated.
pub fn display_name(id: &str) -> String {
    match after_kokoro_prefix(id) {
        Some(name)
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) =>
        {
            name[..1].to_ascii_uppercase() + &name[1..]
        }
        _ => id.to_string(),
    }
}

/// The language a Kokoro-style id names, for showing it: stricter than
/// `VoiceLanguage::of`, which takes any id's first letter in either case.
pub fn display_language(id: &str) -> Option<VoiceLanguage> {
    after_kokoro_prefix(id).and_then(|_| VoiceLanguage::of(id))
}

/// Ids among `known` whose name another of them shares ("Dora": `ef_dora`,
/// `pf_dora`), which are shown with their language outside a heading.
pub fn shared_names<'a>(known: impl IntoIterator<Item = &'a str>) -> HashSet<String> {
    let mut by_name: HashMap<String, HashSet<&str>> = HashMap::new();
    for id in known {
        by_name.entry(display_name(id)).or_default().insert(id);
    }
    by_name
        .into_values()
        .filter(|ids| ids.len() > 1)
        .flatten()
        .map(str::to_string)
        .collect()
}

/// Where the catalog lists a voice, which orders languages as the picker does.
pub fn voice_position(id: &str) -> Option<usize> {
    VOICES.iter().position(|&(voice, _)| voice == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shared with `src/lib/utils/voiceName.test.ts`, so Settings and the tray
    /// cannot name a voice differently.
    const VOICE_NAMES: &str = include_str!("fixtures/voice-names.tsv");

    #[test]
    fn voices_are_named_as_settings_names_them() {
        let rows: Vec<Vec<&str>> = VOICE_NAMES
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| line.split('\t').collect())
            .collect();
        let catalog: Vec<&str> = rows
            .iter()
            .filter(|row| row[3].starts_with("catalog"))
            .map(|row| row[0])
            .collect();
        assert_eq!(
            catalog,
            VOICES.iter().map(|&(id, _)| id).collect::<Vec<_>>(),
            "the fixture lists every catalog voice, in order"
        );
        for row in &rows {
            let [id, name, language, _] = row[..] else {
                panic!("a row needs four columns: {row:?}");
            };
            assert_eq!(display_name(id), name, "{id}");
            let shown =
                display_language(id).map(|language| serde_json::to_value(language).unwrap());
            assert_eq!(
                shown
                    .as_ref()
                    .and_then(|value| value.as_str())
                    .unwrap_or("-"),
                language,
                "{id}"
            );
        }
        let shared: HashSet<String> = rows
            .iter()
            .filter(|row| row[3].contains("shared"))
            .map(|row| row[0].to_string())
            .collect();
        assert_eq!(shared_names(catalog.iter().copied()), shared);
    }

    #[test]
    fn every_voice_is_listed_and_ids_are_unique() {
        let files = all(Path::new("/models"));
        assert_eq!(VOICES.len(), 54);
        assert_eq!(files.len(), MODELS.len() + VOICES.len() + 1);
        let ids: HashSet<_> = files.iter().map(|file| file.id.as_str()).collect();
        assert_eq!(ids.len(), files.len());
        let hashes: HashSet<_> = files.iter().map(|file| file.sha256).collect();
        assert_eq!(hashes.len(), files.len());
        for id in [
            "bm_lewis",
            "bf_emma",
            "af_heart",
            "af_bella",
            "am_adam",
            "am_michael",
        ] {
            assert!(ids.contains(id), "{id}");
        }
    }

    #[test]
    fn files_land_where_the_local_backend_reads_them() {
        let models = Path::new("/models");
        for (variant, path) in [
            (ModelVariant::Int8, "/models/kokoro-v1.0/int8.onnx"),
            (ModelVariant::Fp32, "/models/kokoro-v1.0/fp32.onnx"),
        ] {
            let id = MODELS.iter().find(|m| m.1 == variant).unwrap().0;
            assert_eq!(find(models, id).unwrap().path, Path::new(path));
        }
        let voice = find(models, "bm_lewis").unwrap();
        assert_eq!(
            voice.path,
            Path::new("/models/kokoro-v1.0/voices/bm_lewis.bin")
        );
        assert_eq!(voice.kind, ModelFileKind::Voice);
        assert!(find(models, "../bm_lewis").is_none());
        let dictionary = find(models, "naist-jdic").unwrap();
        assert_eq!(dictionary.kind, ModelFileKind::Dictionary);
        assert_eq!(dictionary.path, ja_dictionary::archive(models));
        assert!(!dictionary.installed());
    }

    #[test]
    fn urls_are_pinned_and_checksums_are_sha256() {
        for file in all(Path::new("/models")) {
            let pinned = match file.kind {
                ModelFileKind::Dictionary => {
                    "https://github.com/jpreprocess/jpreprocess/releases/download/v0.15.0/"
                }
                ModelFileKind::Model | ModelFileKind::Voice => REVISION_URL,
            };
            assert!(file.url.starts_with(pinned), "{}", file.url);
            assert_eq!(file.sha256.len(), 64, "{}", file.id);
            assert!(file
                .sha256
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
        }
        assert!(find(Path::new("/m"), "int8")
            .unwrap()
            .url
            .ends_with("/onnx/model_quantized.onnx"));
        assert!(find(Path::new("/m"), "bm_lewis")
            .unwrap()
            .url
            .ends_with("/voices/bm_lewis.bin"));
    }

    #[test]
    fn linux_ci_tests_with_the_dictionary_the_app_downloads() {
        let workflow = include_str!("../../../.github/workflows/linux.yml");
        assert!(workflow.contains(&format!("URL: {DICTIONARY_URL}")));
        assert!(workflow.contains(&format!("SHA256: {}", DICTIONARY.2)));
        assert!(workflow.contains("MOUTHY_REQUIRE_JA_DICTIONARY: \"1\""));
    }

    #[test]
    fn every_voice_has_the_language_its_id_names() {
        for file in all(Path::new("/models")) {
            match file.kind {
                ModelFileKind::Model | ModelFileKind::Dictionary => {
                    assert_eq!(file.language, None, "{}", file.id)
                }
                ModelFileKind::Voice => assert!(file.language.is_some(), "{}", file.id),
            }
        }
        for (id, language) in [
            ("bm_lewis", VoiceLanguage::BritishEnglish),
            ("af_alloy", VoiceLanguage::AmericanEnglish),
            ("jf_alpha", VoiceLanguage::Japanese),
            ("zm_yunyang", VoiceLanguage::Mandarin),
            ("ef_dora", VoiceLanguage::Spanish),
            ("ff_siwis", VoiceLanguage::French),
            ("hm_psi", VoiceLanguage::Hindi),
            ("im_nicola", VoiceLanguage::Italian),
            ("pf_dora", VoiceLanguage::BrazilianPortuguese),
        ] {
            assert_eq!(find(Path::new("/m"), id).unwrap().language, Some(language));
        }
    }

    #[test]
    fn a_voice_name_in_capitals_has_its_language_and_an_unknown_prefix_none() {
        assert_eq!(
            VoiceLanguage::of("BM_Lewis"),
            Some(VoiceLanguage::BritishEnglish)
        );
        assert_eq!(VoiceLanguage::of("Ef_dora"), Some(VoiceLanguage::Spanish));
        for voice in ["xx_custom", "", "_af", "éf_x"] {
            assert_eq!(VoiceLanguage::of(voice), None, "{voice:?}");
        }
    }

    #[test]
    fn voice_size_is_whole_style_rows() {
        assert_eq!(VOICE_SIZE % (4 * 256), 0);
        assert_eq!(VOICE_SIZE / (4 * 256), 510);
    }
}
