# AGENTS.md

This file provides guidance to AI coding assistants working with code in this repository.

## Development Commands

**Prerequisites:**

- An Apple Silicon Mac on macOS 13.4 or later: ONNX Runtime's prebuilt macOS archive is arm64 only, so Intel and universal builds fail to link. Or x86_64 Linux with glibc 2.39 or newer (the packages are built on Ubuntu 24.04; pyke's prebuilt ONNX Runtime does not link on older systems) and the packages listed in [BUILD.md](BUILD.md#linux)
- [Rust](https://rustup.rs/) 1.92 or newer (`ort` rc.14's `rust-version`)
- [Bun](https://bun.sh/) package manager
- Network for the first `cargo build`: `ort-sys` downloads ONNX Runtime (~10 MB) from `cdn.pyke.io` into `~/Library/Caches/ort.pyke.io` (`~/.cache/ort.pyke.io` on Linux). Tests that read Japanese with the dictionary need its download (~29 MB) at `MOUTHY_JA_ARCHIVE` (`curl -fsSLo <file>` the catalog's `DICTIONARY_URL`); without it they pass having checked nothing, and `MOUTHY_REQUIRE_JA_DICTIONARY` (Linux CI) makes them fail
- Kokoro model files come from Settings → Models at run time and are never committed; an OpenAI-compatible TTS server (e.g. Kokoro-FastAPI on `http://127.0.0.1:8880`) is only needed to test the HTTP backend

**Core Development:**

```bash
# Install dependencies
bun install

# Run in development mode
bun run tauri dev

# Build Mouthy.app (skips the DMG, which needs Finder automation)
bun run tauri build --bundles app

# Build frontend only (TypeScript + Vite)
bun run build

# Rust tests
cd src-tauri && cargo test

# Frontend tests
bun run test:keyboard       # shortcut and keycap helpers
bun run test:voices         # voice names, from the fixtures the Rust tests share
```

Worktrees that share one `CARGO_TARGET_DIR` share `build.rs`'s output, which cargo judges by file times: after building another checkout, `touch src-tauri/build.rs`, or the tray strings generated from the other checkout's locales are kept.

**Linting and Formatting (run before committing):**

```bash
bun run lint                # ESLint for frontend
bun run lint:fix            # ESLint with auto-fix
bun run format              # Prettier + cargo fmt
bun run format:check        # Check formatting without changes
bun run check:translations  # Every locale must match en's keys
```

For platform-specific build setup, see [BUILD.md](BUILD.md).

## Architecture Overview

Mouthy is an offline-first desktop text-to-speech app built with Tauri 2.x (Rust backend + React/TypeScript frontend). It is a fork of Handy with the I/O path inverted: highlight text in any app, press a global hotkey, hear it read aloud; press again to stop.

Speech comes from Kokoro-82M running in-process (`tts_backend = local`, the default: ONNX Runtime via `ort`, phonemes via `misaki-rs`) from model files downloaded into the app-data `models/` folder, or from an external OpenAI-compatible HTTP server (default `http://127.0.0.1:8880`, `POST /v1/audio/speech`, voice `af_alloy`); default hotkeys ⌥⎋ (selection) and ⌥⇧⎋ (clipboard). Bundle identifier: `com.azizi.mouthy`.

### Backend Structure (src-tauri/src/)

- `lib.rs` - Entry point, Tauri setup, plugin and command registration
- `actions.rs` - `ShortcutAction` trait + `ACTION_MAP` (`SpeakAction`, `SpeakClipboardAction` are thin wrappers); `speak_selection`/`speak_clipboard`/`speak_file`/`preview_voice`/`stop_speaking`, the app-managed `TtsState`, the synth thread and the playback thread
- `tts/mod.rs` - `Backend` (chosen per request from settings) and `Synth` (opened on the synth thread)
- `tts/text.rs` - `normalize` (`reflow` of hard-wrapped lines, then URLs, markdown, whitespace) and `split_sentences` (cuts a sentence longer than `Backend::max_chunk_chars`: 300 for HTTP, 450 for Local, 150 for Japanese, 100 for Mandarin); for the local backend only, `split_sentences_with` and `split_first_clause` at the reading language's `Marks` (Chinese and Japanese fullwidth marks need no space after them and keep a closing `」』）】` with their sentence; Hindi adds the danda), `expand_abbreviations` (titles and abbreviations such as "Dr." and "etc." in full, sharing `ABBREVIATIONS` with `split_sentences`), `expand_numbers` and `spell_out` (initialisms, camel case, a full stop inside a name; queries misaki's gold lexicon through the `text::Lexicon` trait) (the HTTP path speaks `normalize` + `split_sentences` output)
- `tts/http.rs` - `synthesize` (PCM s16le mono 24 kHz) and `list_voices` against the HTTP backend
- `tts/local.rs` - in-process Kokoro: model files, the loaded model (`LOADED`), the last preload error (`PRELOAD_ERROR`), the reading language (`ModelFiles::language`: the first voice's, by `catalog::VoiceLanguage::of`; American English for an unknown prefix; `ModelFiles::reading_as` overrides it, through `actions::read_in` for the `tts_language` setting and `--lang`), text clean-up (`plain_text`, which folds accents for English only and composes the espeak-ng languages' text to NFC; never applied to phonemes), `reading` (`plain_text`, then for English only `expand_abbreviations` → `english_rules::code_hyphens` → `expand_numbers` → `english_rules::number_hyphens` → `spell_out` → `english_rules::words` → `english_words::read_unknown_words`, whose letter names and readings reach misaki as `[word](/phonemes/)` overrides), the `Phonemizer` (`Misaki`: misaki-rs 0.12 for English, with `supplement` added to its lexicon and the `Spell` fallback, which spells one plain word it cannot read and declines anything else, since misaki keeps the parts of a joined word it read unless the fallback answers, and `ja` and `zh` for Japanese and Mandarin with the English in them through misaki-rs; `Espeak`: `espeak::Sentences` for the languages `espeak::voice` names; `unmet_requirement` is the notice when espeak-ng is missing), phoneme mapping, one inference per chunk of up to `PIECE_TOKENS` (510, Kokoro's limit) ids; `ModelFiles::refuses` gives the notice for text it will not read (Japanese mostly in kanji when the Japanese dictionary is not installed), checked after capture. `LocalSynth` loads the dictionary's tagger at the first Japanese text and drops it when the dictionary's file stamp changes, without rebuilding the misaki G2P
- `tts/english_words.rs` - English words misaki's lexicons lack, which it would spell, read from words it has (a respelling, a prefix or suffix, a two-word compound stressed on the first, an "-ied" or doubled-consonant ending, letters before a word, an identifier's parts); letters it cannot read inside a word joined to digits or symbols ("sha256") are spelled; a word misaki reads is never rewritten, and with the espeak-ng setting on, capitalised unknown words are left to espeak-ng
- `tts/english_rules.rs` - English read by rule over misaki's lexicon: "read" in the tense a word next to it makes certain, and otherwise present, as misaki-rs 0.6 read it, since 0.12's tagger says "red" for most presents (present: an order, "please", "read-only", to, let's, do or a modal before it, its pronoun or a determiner and noun ("does the app read"), the noun after a determiner; past: have or be, "he" or "she" before it, "well-read", a past time such as "yesterday"; `tts/fixtures/read-tense.tsv` holds the sentences it is measured on, and its test fails wherever a present is read as past without a past cue), "lead", "tear", "minute", "bow" and "used" in their other sense where a word next to them shows it ("made of lead", "a tear in", "minute details", "the ship's bow", "am used to it"; `tts/fixtures/heteronym-cues.tsv`, with controls that must read as misaki does), lowercase "id"/"ids" as letters, `SAID` words such as Mouthy (`mˈWθi`) and the supplement's whole words (with their possessive), and a hyphen joining a code or a number to a number read as a space
- `tts/supplement.rs` - the word forms misaki-rs 0.6's lexicons read and 0.12's lack (names, "copied", "struct"), in 0.12's symbols, added to the silver lexicon; an entry that would change how 0.12 reads another word (its stem rules try the shortest stem first, so "passe" would read "passed") is read only as a whole word, from `tts/data/whole-words-{gb,us}.tsv`, through `english_rules`. `write_the_supplements` rebuilds the data from misaki-rs 0.6.0's checksummed lexicons, dropping entries until no word in its probe set (the lexicons' words with their British "-ise" spellings, the system word list, the corpora's words) reads differently; the decompressed data is pinned by sha256
- `tts/ja.rs` - Japanese: a port of misaki's cutlet kana table (`っ` as `ʔ`, `ー` as `ː`, `ん` by the next sound) read after cutlet's NFKC, misaki's `num2kana` for numbers; each run of non-Japanese text with a letter or currency sign in it is read whole by the English path, and a chunk with no Japanese at all is cut and read as American English (`local::language_for`). With the dictionary, `tagged_words` reads each word from its pronunciation, as cutlet reads `pron` (particles は/へ/を as said, long vowels long), while numbers keep `num2kana` and the tagger still sees the digits, so a counter after them reads as one; before 月, 日, 人 and つ a table reads number and counter together (`counted`: しがつ, ついたち after a month, ふたり, みっつ); a split-off う lengthens the word before (ましょう); a word in kanji the dictionary lacks is skipped and counted. Without it, `words` makes runs of one script, kanji are skipped, and `refusal` refuses text more than 20% kanji
- `tts/ja_dictionary.rs` - the Japanese dictionary (NAIST-jdic in jpreprocess's format) in `models/naist-jdic/`: installed means its 8 files at their sizes (the archive was hashed before unpacking), loaded memory-mapped (~35 MB), and `unpack` reads the downloaded `.tar.gz` with a restricted tar reader (only the 8 known names at their sizes, a byte ceiling, a temporary folder renamed into place)
- `tts/zh.rs` - Mandarin: a port of misaki's v1.0 `ZHG2P` (full-width letters, digits and space folded first, never NFKC, which would strip the full-width marks' spacing; cn2an's numbers, its punctuation map, jieba-rs words, pypinyin's phrase matching against `tts/data/phrase-pinyin.txt` (phrase-pinyin-data 0.19.0, vendored as published) then the `pinyin` crate's first reading, misaki's modified pinyin-to-IPA tables and `retone`). Pinned by `tts/fixtures/mandarin-*.txt`, generated once from misaki 0.9.4, pypinyin 0.55 and cn2an 0.5.24 (Stage L4's notes say how). Runs of other scripts go to the English path, spaced from the Chinese; a chunk with no Chinese is read as American English (`local::language_for`). The dictionaries (~42 MB, ~150 ms) load once, when a Mandarin reading's `Phonemizer` is built, and stay loaded
- `tts/espeak.rs` - a user-installed `espeak-ng` (GPL-3), run as a subprocess through `program` and never linked or bundled; looked for in Homebrew's, Linuxbrew's and the system's `bin` before `PATH`. It reads the English words the lexicon lacks when that setting is on (one process per word), and every sentence of a Spanish, French, Italian, Brazilian Portuguese or Hindi voice (`Sentences`: one process per sentence, misaki's `EspeakG2P` symbols, clause marks put back by order)
- `tts/catalog.rs` / `tts/download.rs` - the downloadable Kokoro files (URL pinned to one Hugging Face revision, size, sha256) and the Japanese dictionary (jpreprocess's v0.15.0 release asset, our sha256), and the resumable, checksum-verified downloader
- `clipboard.rs` - `capture_selection`: snapshot pasteboard, send ⌘C, poll, read, restore; `read_text`: the clipboard as it is, refusing text marked `org.nspasteboard.ConcealedType`/`TransientType`. On Linux (`wayland` module) both run wl-clipboard's `wl-paste` (PRIMARY for the selection), found in `/usr/bin`, Linuxbrew, then `PATH`, and never on the main thread: `--list-types` first, then the best plain-text type offered (never `text/html`); a clipboard whose types name `x-kde-passwordManagerHint` is a secret
- `program.rs` - finds a separately installed program and runs it with a deadline, reading its output as it comes (a full 64 KiB pipe would stall it) up to a byte cap; only the program itself is killed at the deadline. From an AppImage (`APPIMAGE` and `APPDIR` set, Linux only) it runs with the host's environment (`host_environment`: the image's entries dropped from `PATH`, `LD_LIBRARY_PATH` and the other paths the AppImage launcher sets, its GTK and Python settings removed). Runs espeak-ng and `wl-paste`
- `input.rs` - Enigo state and layout-aware copy keystroke (main thread only on macOS)
- `audio_out.rs` - Opens the selected output device for rodio playback
- `audio_toolkit/` - Output device listing and the cpal host
- `shortcut/` - Global hotkeys. Two backends: `handy_keys.rs` (default on macOS and Windows; supports fn and modifier-only keys) and `tauri_impl.rs` (fallback, default on Linux; its `global-hotkey` is X11-only, so on Wayland it registers nothing and Settings shows the `mouthy` commands to bind in the desktop instead, `commands::shortcut_help`); `handler.rs` routes events to `ACTION_MAP`. On Linux handy-keys reads evdev, which needs the user in the `input` group
- `secure_input.rs` - Detects macOS Secure Input, which blocks the handy-keys event tap
- `overlay.rs` - Overlay window (label `overlay`) and the failure notice (`Notice`). Views (`OverlayView`): `speaking`, the quick notices `nothing-selected`, `nothing-to-speak`, `clipboard-empty` and `clipboard-secret` (gone after 2 s), and the failures `error` and `model-missing` (6 s). The style (`OverlayStyle`: `None`, `Minimal`, `ReadAlong`, stored `readalong`) sizes the window at each show (`uses_panel`): the 400×120 Read-along panel for speech and failures, else the 360×60 pill; a window changing size is hidden first, and `restyle` follows a style change at once, mid-read included. The `show-overlay` payload is `ShownOverlay { view, panel }`
- `tray.rs` / `tray_i18n.rs` - Tray menu: the version; the warning lines, Secure Input then "⚠ Mouthy can't read right now", each opening Settings; Speak Selection, Stop; on the local engine Voice (installed voices by name under greyed language headings, a submenu per language from three headings, the one in use ticked, a blend as one ticked, greyed line) and Read as English (a tick for `tts_language`, greyed for an English voice); Settings, Quit. `MenuInputs` is the menu's diff key; the installed voices are listed off the main thread (`refresh_voice_menu`, from `commands::models::files_changed`) and cached in `TrayState`. A click goes through `change_tts_voice_setting` or `change_tts_language_setting`, emits `settings-changed` and rebuilds the menu, since a check item ticks itself. The badge shows for Secure Input or a notice; the speaking icon wins. Strings are generated by `build.rs` from each locale's `tray` section and Settings' language names, "Other" and blend line; one a locale lacks is English (`get_tray_translations`). Voice names and blend lines match Settings' through `tts/fixtures/voice-names.tsv` and `blend-labels.tsv`, read by both the Rust tests and `voiceName.test.ts`. On Linux without an appindicator library the tray is not built (its build panics, which `lib.rs` catches), so tray code checks for the `TrayIcon` state. Off macOS, closing the main window quits whenever no tray shows (`lib.rs` `tray_available`: built, turned on, no `--no-tray`)
- `settings.rs` - Settings struct, defaults, persistence
- `cli.rs` / `signal_handle.rs` - CLI flags and Unix signals
- `autostart.rs` - Launch at login
- `commands/` - Tauri command handlers; `commands/models.rs` lists, downloads, cancels and deletes model files for the Models page

### Frontend Structure (src/)

- `App.tsx` - Main component with onboarding (Accessibility permission); above every page, `SecureInputWarning` then `NoticeLine` (the failure notice)
- `components/settings/` - Settings UI: `general/`, `models/`, `advanced/`, `debug/`, `about/`; `VoicePicker` (Speech group) and the Models page share `VoiceGroups` (a heading per language and gender) and `VoiceRow` (on `FileRow`), whose Preview/Stop state comes from `hooks/useVoicePreview.ts` (`speech-state`)
- `components/onboarding/`, `ui/` (`Dropdown`, with an optional filter box; `Tooltip` and `InfoTooltip`), `shared/Keycaps.tsx` (shortcuts drawn as keys), `icons/`, `footer/`
- `hooks/useEscapeLayer.ts` - Escape closes the newest open menu or tooltip only; it listens on the document, as WebKit does not focus a clicked button, and skips keys an input method is composing; a shortcut recorder registers a layer with no close, so Escape is recorded
- `lib/utils/voiceName.ts` - voice names (`bf_emma` → Emma), languages, grouping and blend lines; display only, ids stay the stored form
- `styles/theme.css` - every colour, as light/dark pairs named by role (`text`, `ink-2`, `ink-3`, `line`, `line-strong`, `wash`, `background-ui` for the brand, `success`, `warning`, `error` and their `-wash`), registered for Tailwind in `App.css`; no colour lives outside it but white on brand fills and the toggle knob
- `overlay/` - Overlay window entry point and `SpeakingOverlay` UI: the pill, or the Read-along panel with the piece being spoken
- `hooks/useSettings.ts`, `stores/settingsStore.ts` - Settings state (Zustand)
- `bindings.ts` - Generated Tauri type bindings (tauri-specta)

### Key Architecture Patterns

**Speak loop:** hotkey, tray, CLI or signal → `actions::speak_selection` (or `speak_clipboard`) → main thread: if speaking, stop (a hotkey press only once the hotkey was released since the speech started, so a held key's repeats never stop it); else capture the selection (or read the clipboard, capped at 20,000 characters) → normalise → split → synth thread (`block_on` per sentence, bounded channel) → playback thread (sole owner of the rodio `Player`). Every session change runs on the main thread, the only thread that locks `TtsState`, so a press during the capture queues behind it and then stops. A session's stop flag is its identity: a finished playback thread ends only its own session.

**Linux requests:** `wl-paste` waits for the app that owns the text, which can be Mouthy's own main thread, so it never runs there. Speak requests, hotkey releases and handed-over files go to one request thread (`actions::send_in_order`), which reads the selection or clipboard and then posts to the main thread, so a release or file never overtakes the press before it; there the main thread stops the speech and drops the text, or speaks it. `stop_speaking` counts itself (`count_stop`) and then posts at once; a request or file takes its `Arrival` before any read, and is dropped on the main thread if a stop has been counted since. `preview_voice` and the file Mouthy is launched with (`speak_launch_file`) post at once too. A request that is not a hotkey press (CLI, tray, signal) goes ahead only 700 ms after the last that did and after 100 ms with none (`RepeatGuard`), so a desktop repeating a held shortcut cannot stop what its first press started; a stop resets the guard.

**Voice preview:** the `preview_voice` command checks the voice and its files before posting, so the UI gets the error; then the main thread stops any session and starts one reading `preview_text` in the language that voice reads (English for the HTTP server). The first hotkey press stops a preview, and when one ends the settings voice is preloaded again. The main thread sends `speech-state` (`{ state: "started" | "speaking" | "ended", preview, error? }`) as each session starts, plays its first audio and ends (`error` only when it failed), so a replaced session's end always arrives first and a replaced session never reports `speaking`.

**Speak file:** `--speak-file` replaces rather than toggles. `actions::speak_file` reads the file before posting (regular files only: opening a pipe would stall every later CLI request); the main thread then stops any session, normalises and splits as for the clipboard, and starts a session the first hotkey press stops. A file that cannot be spoken still stops the speech. The single-instance callback takes handoffs one at a time, so files are spoken in the order sent. `--voice` picks the file's voice (`actions::usable_voice`); one that does not parse, is not downloaded, or would read a language needing espeak-ng that is not installed (judged in the file's reading language) falls back to the settings voice with a log warning. `--lang` picks the file's reading language over the `tts_language` setting (`actions::read_in`: `en` keeps a British voice British and reads any other as American English). A session in another voice or language than the settings give (`Session::other_reading`: every preview, and a file in another voice or language) preloads the settings voice when it ends or is stopped, but not when a new session replaces it.

**Command-Event Architecture:** Frontend → Backend via Tauri commands; Backend → Frontend via events. A plugin's commands work only where `src-tauri/capabilities/default.json` grants them (now `core`, `opener` and `macos-permissions`): plugin-os `locale()` is refused at run time, while its `platform()` reads a value set at start and works.

**Failure notices:** a read's failure (`OverlayView::Error` or `ModelMissing`) is kept as one notice in `overlay::Notice` by `overlay::show_overlay`, before its return for Overlay None, so Settings and the tray show it with the overlay off. Reads are the selection, the clipboard and `--speak-file`; a voice preview's failure shows under its row instead (`show_passing`), and quick notices are never kept. The notice goes on a read's first audio (`actions::first_audio`; not a preview's), on Dismiss or the overlay's × (`dismiss_notice`, only if it is still the notice shown), or, when it says the settings voice cannot read (its files or espeak-ng missing), once `actions::recheck_settings_voice` finds it can, at every `files_changed`. Its lock is held only inside `Notice`'s methods; `notice_changed` then emits `notice-changed` and refreshes the tray. Commands `get_notice`, `dismiss_notice`.

**Read-along:** the synth thread sends `(index, samples)`; `play_chunks` reports the piece the player has reached, and the main thread (`playing_on_main`) emits `speech-progress { index, total, text }` to the overlay window only, for the current session only, and only while the panel shows speech. A session keeps its pieces' text only when Read-along is on at its start (`Session::texts`); the text is never logged.

**Settings pattern:** add the field with a serde default to `AppSettings` and `get_default_settings` in `settings.rs`, add a `change_*_setting` command, register it in `lib.rs`, regenerate bindings, and add a `settingUpdaters` entry in `settingsStore.ts`. Unknown stored keys are ignored and a missing or unreadable field takes its serde default, so there are no migrations.

**Bindings:** `src/bindings.ts` is written by tauri-specta when the debug binary starts, not at `cargo build`. Run the debug binary from `src-tauri` (the output path is relative to the working directory) and commit the regenerated file with the change.

**`block_on`:** only on the synth thread. It panics on a Tauri runtime worker, where commands and the single-instance callback run.

**Local backend:**

- One ONNX Runtime `Environment` per process (`tts::local::ENVIRONMENT`, a `OnceLock`, never dropped); a second `ort::init().build()` errors.
- `tts::local::LOADED` is locked only by the synth and preload threads, never the main thread; a session holds it until its synth thread ends, and a stop interrupts the running inference.
- `tts_voice` may be a blend such as `bm_lewis(70)+bm_george(30)` (`tts::voice::VoiceSpec`: `+` only, at most 4 voices): Local averages the voices' style tables by weight, reads in the first voice's language and reloads on any file or weight change; HTTP passes the string through, and only Local validates it on save.
- A preload records its outcome in `tts::local::PRELOAD_ERROR`, a separate lock, so the async `list_model_files` can read it while a session holds `LOADED`; then it sends `model-files-changed`. Missing files unload the model.
- A chunk is one inference of up to `PIECE_TOKENS` (510) ids, so its intonation spans the sentence; splitting it gives each piece sentence-final intonation. ONNX Runtime keeps the memory of its longest run (~1 GB at 510 ids), and sessions turn its memory pattern off, without which the arena grows ~40% past that. `tts::local::MAX_CHUNK_CHARS` (450) keeps a chunk of prose within 510 ids, `tts::ja::MAX_CHUNK_CHARS` (150) a chunk of Japanese (about 3 ids a character for prose mostly in kanji, 1.8 to 2.1 for kana), `tts::zh::MAX_CHUNK_CHARS` (100) a chunk of Mandarin (about 3.9); `split_tokens` cuts the rare longer one.
- Spanish, French, Italian, Brazilian Portuguese and Hindi need espeak-ng whatever `tts_espeak_fallback` says (`ModelFiles::needs_espeak`), which governs English alone. Without it `speech_backend` shows the `unmet_requirement` notice (hotkey and preview), `usable_voice` falls back to the Settings voice, the preload loads nothing and the Models page shows the notice. Their text skips the English preparation (no number, abbreviation or spelling rewrites, no accent folding) and reaches espeak-ng whole, as one argument after `--`, so it reads numbers and times itself. Tests that run espeak-ng pass without it; Linux CI installs it.
- English phonemes are pinned by `actions::tests::english_reads_as_the_fixture_says` against `tts/fixtures/english-phonemes.txt` (espeak-ng off, so every machine agrees); rewrite the fixture only for a deliberate change, with `cargo test -- --ignored write_the_english_phonemes`, and review its diff. `tts/english_checks.rs` holds the slower checks run by hand: the 30-sentence heteronym table, and over saved corpora (`MOUTHY_ENGLISH_CORPORA`) that no word misaki-rs 0.6 read is lost, the fallback answers only plain words, and every reading plain misaki-rs 0.12 gives is kept.
- Sessions use `AutoDevicePolicy::PreferCPU`; rc.14's default routes to CoreML, which is slower here.
- Release builds link ONNX Runtime only because `build.rs` passes `-fapple-link-rtlib` (LTO drops std's weak `___isPlatformVersionAtLeast`).

**Model downloads:** each is a task on the async runtime wrapped in a `futures_util` `Abortable`, writing `<file>.part` until size and sha256 match, then renaming into place. The dictionary's archive is then unpacked on a blocking thread, outside the `Abortable`, while its task still holds its entry (the row shows "Unpacking…" without Cancel), so no second download unpacks beside it; its archive and temporary folder are removed after every attempt and by the Models list when no download of it is in flight; Delete removes the folder too (a session in flight keeps its mapped copy). A checksum mismatch logs both sha256s. `commands::models::ModelDownloads` is locked briefly, never across an `await`. Catalog URLs are pinned (one Hugging Face revision; one jpreprocess release) so the hard-coded hashes stay true.

### Single Instance Architecture

Launching when already running brings the settings window to front. Remote-control flags launch a second instance that forwards its args via `tauri_plugin_single_instance`, then exits. `CliArgs::parse` runs first, so every forwarded flag must be declared in `cli.rs`.

On Linux the hand-off is D-Bus, not the macOS socket: the name `com.azizi.mouthy.SingleInstance` needs a session bus, is shared by AppImage, rpm and dev builds, and the second process returns only after the running app's callback has taken the request. The callback reads nothing but a `--speak-file` file before handing the request on, so a desktop shortcut's process exits at once.

The plugin is registered before the log plugin, so a second process exits before it opens, or rotates away, the running app's log file.

Inside an AppImage the launcher makes the working directory the image's `usr` folder, and WebKit finds its helper programs from it (Tauri's gtk plugin rewrites `/usr` to `././` in `libwebkit*`). `run` sets the caller's directory (`OWD`) only while `build()` starts the plugins, before any window opens, so the single-instance hand-off carries it; a first-launch `--speak-file` path is taken from it too (`utils::launch_dir`).

## Internationalization (i18n)

All user-facing strings must use i18next translations. ESLint enforces this (no hardcoded strings in JSX).

**Adding new text:**

1. Add key to `src/i18n/locales/en/translation.json`
2. Add the same key (English value is fine) to every other locale, or `check:translations` fails
3. Use in component: `const { t } = useTranslation(); t('key.path')`

A `tray` string a locale lacks is shown in English (`get_tray_translations`); `check:translations` keeps every key in every locale, and a Rust test checks only that each has the cannot-read line.

Locales live in `src/i18n/locales/<lang>/translation.json`; `en` is the source.

## Code Style

**Rust:**

- Run `cargo fmt` and `cargo clippy` before committing
- Handle errors explicitly (avoid unwrap in production)
- Use descriptive names, add doc comments for public APIs

**TypeScript/React:**

- Strict TypeScript, avoid `any` types
- macOS and Linux render with WebKit: check UI state in Playwright's WebKit, not only Chromium. WebKit does not focus a clicked button and skips buttons on Tab, so focusable triggers need `tabIndex={0}`
- Colours come from the tokens in `styles/theme.css`; check that every class of a new component exists in the built CSS, as Tailwind drops unknown ones silently
- Functional components with hooks
- Tailwind CSS for styling
- Path aliases: `@/` → `./src/`

**Project rules:**

- Ask before adding any dependency not already in the repo.
- Delete, don't disable: remove dead code paths and their dependencies outright.
- Match the existing style; no new frameworks.

## CLI Parameters

**Implementation:** `cli.rs` (definitions), `main.rs` (parsing), `lib.rs` (applying), `signal_handle.rs` (signals); they call `actions::speak_selection` / `speak_clipboard` / `speak_file` / `stop_speaking`

| Flag                  | Description                                                                                              |
| --------------------- | -------------------------------------------------------------------------------------------------------- |
| `--speak-selection`   | Speak the selection on a running instance, or stop speech                                                |
| `--speak-clipboard`   | Speak the clipboard on a running instance, or stop speech                                                |
| `--speak-file <PATH>` | Speak a UTF-8 text file, cutting off any speech; a first launch speaks it too                            |
| `--voice <SPEC>`      | With `--speak-file`: its voice or blend; one not downloaded falls back to the Settings voice             |
| `--lang <LANG>`       | With `--speak-file`: `en` reads it as English, `voice` in the voice's language; overrides `tts_language` |
| `--stop`              | Stop playback on a running instance                                                                      |
| `--start-hidden`      | Launch without showing the main window (tray icon visible)                                               |
| `--no-tray`           | Launch without system tray (closing window quits the app)                                                |
| `--debug`             | Enable debug mode with verbose (Trace) logging                                                           |

On macOS, `SIGUSR2` speaks the selection and `SIGUSR1` stops. Linux handles only `SIGUSR2` (WebKitGTK uses `SIGUSR1`).

CLI flags are runtime-only overrides — they do NOT modify persisted settings.

## Debug Mode

Access debug features: `Cmd+Shift+D` (macOS) or `Ctrl+Shift+D` (Windows/Linux)

## Platform Notes

- **macOS** (primary target): Accessibility permission is required to send ⌘C. Under `tauri dev` it is charged to the terminal, not Mouthy. After rebuilding a bundled app, re-grant with `tccutil reset Accessibility com.azizi.mouthy`. The default hotkey ⌥⎋ is also macOS "Speak selection" (Accessibility → Spoken Content).
- **Linux** (Wayland only): `.github/workflows/linux.yml` runs `cargo test`, `cargo clippy --all-targets -- -D warnings`, `test:keyboard` and `test:voices` on ubuntu-24.04 x86_64 for every pull request, and builds the deb, rpm and AppImage on a `v*` tag or by hand; it is the only Linux compiler agents have, so Linux-only code is proven there. The user runs the AppImage on one Bazzite laptop (KDE Plasma, Wayland); no agent has run Linux, and nobody has tried GNOME, another desktop, or the rpm or deb on a desktop. The overlay uses GTK layer shell (disable with `MOUTHY_NO_GTK_LAYER_SHELL=1`); a new settings store starts it as `Minimal` when the layer shell is active, else `None` (`overlay::choose_first_overlay_style`). Without the layer shell the overlay maps as a notification window with focus-on-map off, so X11 window managers do not focus it (`overlay::refuse_focus_on_map`); a Wayland compositor without the layer shell (GNOME) may. The AppImage's launch hook forces `GDK_BACKEND=x11`; inside the AppImage only, `main.rs` sets `wayland,x11` in a Wayland session unless `XDG_CURRENT_DESKTOP` names GNOME, and `MOUTHY_GDK_BACKEND` overrides both (`utils::gdk_backend`). The start-up log names the backend GTK opened (`Display backend: GdkWaylandDisplay`).
- **Windows**: kept compiling where cheap, not tested.

## Commits

Use conventional commit prefixes (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`). Focus the message on _why_, not _what_. Add a line to `CHANGELOG.md` under the top, unreleased version for user-visible changes.
