fn main() {
    generate_tray_translations();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // CPAL (via rodio) links two CoreAudio functions that only exist on
        // macOS 14.2+. Weak-link the framework so Mouthy still launches on
        // older macOS (minimumSystemVersion is 13.4).
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
        // ONNX Runtime's CoreML code calls `__isPlatformVersionAtLeast`. Rust's
        // std defines it only weakly and LTO drops it, so clang's runtime must
        // be linked too; rustc passes `-nodefaultlibs`, which leaves it out.
        println!("cargo:rustc-link-arg=-fapple-link-rtlib");
    }

    tauri_build::build()
}

/// Strings from outside the `tray` section that the tray shows too, so they
/// read as Settings does: each path is an object whose every key becomes a
/// field (prefix + key) or a string that becomes one (prefix is its name).
const SHARED_TRAY_STRINGS: &[(&[&str], &str)] = &[
    (&["settings", "models", "voices", "language"], "language_"),
    (
        &["settings", "speech", "voice", "otherGroup"],
        "other_group",
    ),
    (
        &["settings", "speech", "voice", "blend", "summary"],
        "blend_summary",
    ),
    (
        &["settings", "speech", "voice", "blend", "title"],
        "blend_title",
    ),
];

/// Generate tray menu translations from frontend locale files.
///
/// Source of truth: src/i18n/locales/*/translation.json
/// The English "tray" section and `SHARED_TRAY_STRINGS` define the struct fields.
fn generate_tray_translations() {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    let out_dir = std::env::var("OUT_DIR").unwrap();
    let locales_dir = Path::new("../src/i18n/locales");

    println!("cargo:rerun-if-changed=../src/i18n/locales");

    // Each locale's strings by field name.
    let mut translations: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();

    for entry in fs::read_dir(locales_dir).unwrap().flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let lang = path.file_name().unwrap().to_str().unwrap().to_string();
        let json_path = path.join("translation.json");

        println!("cargo:rerun-if-changed={}", json_path.display());

        let content = fs::read_to_string(&json_path).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();

        let mut strings = BTreeMap::new();
        if let Some(tray) = parsed.get("tray").and_then(|tray| tray.as_object()) {
            for (key, value) in tray {
                strings.insert(
                    camel_to_snake(key),
                    value.as_str().unwrap_or("").to_string(),
                );
            }
        }
        for (json_path, prefix) in SHARED_TRAY_STRINGS {
            let value = json_path
                .iter()
                .try_fold(&parsed, |value, key| value.get(*key));
            match value {
                Some(serde_json::Value::Object(map)) => {
                    for (key, value) in map {
                        strings.insert(
                            format!("{prefix}{}", camel_to_snake(key)),
                            value.as_str().unwrap_or("").to_string(),
                        );
                    }
                }
                Some(serde_json::Value::String(text)) => {
                    strings.insert(prefix.to_string(), text.clone());
                }
                _ => {}
            }
        }
        translations.insert(lang, strings);
    }

    // English defines the schema
    let fields: Vec<String> = translations.get("en").unwrap().keys().cloned().collect();

    // Generate code
    let mut out = String::from(
        "// Auto-generated from src/i18n/locales/*/translation.json - do not edit\n\n",
    );

    // Struct
    out.push_str("#[derive(Debug, Clone)]\npub struct TrayStrings {\n");
    for field in &fields {
        out.push_str(&format!("    pub {field}: String,\n"));
    }
    out.push_str("}\n\n");

    // A locale's missing strings, from English, so no item is ever blank.
    out.push_str("impl TrayStrings {\n");
    out.push_str("    fn or(mut self, english: &TrayStrings) -> Self {\n");
    for field in &fields {
        out.push_str(&format!(
            "        if self.{field}.is_empty() {{ self.{field} = english.{field}.clone(); }}\n"
        ));
    }
    out.push_str("        self\n    }\n\n");
    out.push_str("    /// Every string by field name.\n");
    out.push_str("    #[cfg(test)]\n");
    out.push_str("    pub fn all(&self) -> Vec<(&'static str, &str)> {\n        vec![\n");
    for field in &fields {
        out.push_str(&format!(
            "            (\"{field}\", self.{field}.as_str()),\n"
        ));
    }
    out.push_str("        ]\n    }\n}\n\n");

    // Static map
    out.push_str(
        "pub static TRANSLATIONS: Lazy<HashMap<&'static str, TrayStrings>> = Lazy::new(|| {\n",
    );
    out.push_str("    let mut m = HashMap::new();\n");

    for (lang, strings) in &translations {
        out.push_str(&format!("    m.insert(\"{lang}\", TrayStrings {{\n"));
        for field in &fields {
            let val = strings.get(field).map(String::as_str).unwrap_or("");
            out.push_str(&format!(
                "        {field}: \"{}\".to_string(),\n",
                escape_string(val)
            ));
        }
        out.push_str("    });\n");
    }

    out.push_str("    m\n});\n");

    fs::write(Path::new(&out_dir).join("tray_translations.rs"), out).unwrap();

    println!(
        "cargo:warning=Generated tray translations: {} languages, {} fields",
        translations.len(),
        fields.len()
    );
}

fn camel_to_snake(s: &str) -> String {
    s.chars()
        .enumerate()
        .fold(String::new(), |mut acc, (i, c)| {
            if c.is_uppercase() && i > 0 {
                acc.push('_');
            }
            acc.push(c.to_lowercase().next().unwrap());
            acc
        })
}

fn escape_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}
