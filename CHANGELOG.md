# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## 0.7.0 — 2026-12-23

A new look: violet colours, shortcuts drawn as keys, voices listed by name, a voice menu in the tray, failed reads that stay in sight, and a Read-along overlay. English voices say words such as "read", "live" and "close" by what they mean in the sentence. Mouthy is still not signed or notarised and does not update itself.

### Added

- Read-along, a third Overlay choice: a panel shows the piece of text being spoken, a sentence or part of a long one, with "3 / 12" for where it is, and "Speaking…" until the first piece plays. It does not follow word by word. Failures show in the panel too; notices such as "Nothing selected" keep the small pill. Overlay stays Minimal (or None) unless you choose it.
- The tray menu changes voice: "Voice: Emma" lists your installed voices by name under their languages (a submenu per language once there are three), with the one in use ticked and a blend shown as one line worded as in Settings, and Read as English switches a voice of another language to English ("Voice: Dora, as English"). If the chosen voice cannot read, for want of espeak-ng or its files, the tray says "Mouthy can't read right now" and Settings says why, until a change fixes it. Neither item appears with the HTTP server.
- A read that fails stays in sight, even with the overlay off, until you dismiss it in Settings or on the overlay, or the next read plays (a voice preview does not count): Settings shows it in full at the top of every page, and the tray icon shows its warning badge and a line that opens Settings. When voice files are missing it offers Open Models, and goes by itself once they are downloaded. A failed preview shows under its voice instead, and a file with nothing to speak says "Nothing to speak" like an empty selection.

### Changed

- English voices say a word by what it means in the sentence: "read" as "red" in "she read it" and "I read it yesterday" and as "reed" where nothing says past, "the live stream" and "where I live", "close the door" and "close by", and likewise use, present, record, object, wind, tear, wound and dove.
- English sounds closer to the readings Kokoro was trained on: American voices say the r in words such as first, word and server, and British voices drop it at the end of words such as after and error and say path, last and one as British speakers do.
- A year in a date is read as a year ("twenty twenty-six").
- The English voice preview says "Hi. This is how I sound reading your text aloud."
- "Made of lead", "a tear in the sleeve", "minute details", "the ship's bow" and "used to the noise" are said in that sense.
- Mouthy is about 12 MB smaller once installed.
- A violet accent replaces indigo, and secondary text, light-theme errors and warnings are darker so they read clearly; the sidebar marks the open page with a light tint instead of a solid fill.
- Shortcuts are drawn as keys, such as ⌥ Esc, at rest and while you record one; a key recorded on one side, such as the right ⌥, says so. Menus tick the chosen option and open upward, or shorten, near the bottom of the window. A setting's explanation also shows when its info icon gets keyboard focus.
- Voices are listed by name, such as Emma for bf_emma, with the id in small text; on the General and Models pages alike they sit one to a line, indented under headings such as British English Female. On General, with Show uninstalled voices on, the ones you have say Installed; a search box finds voices by name, language or gender, languages you have a voice in come first, and a blend reads "Blend: Lewis 70% + George 30%", with the same shares as the voices above it. Application Language has a search box too and lists your system's language first. Menus can be worked with the arrow keys and Return.

### Fixed

- Kokoro is said as a word instead of spelled out.
- A word typed with an acute accent for its apostrophe, such as doesn´t, is read as one word.
- KDE Plasma remembers the tray icon's settings, such as keeping it hidden, between launches.
- `--debug` no longer hangs at start-up.
- Screen readers name each switch and slider in Settings.
- Error boxes and the debug log follow the theme chosen in Settings, not only the system's.
- Escape closes an open menu or explanation without closing anything behind it.

### Notes

- "Read" is said "red" only where a word next to it says past ("has read", "she read", "read it yesterday"); elsewhere it is "reed", so a past in a story ("the detective read the note") sounds like the present. A time word or "is" elsewhere in the sentence can still make a present "read" sound like "red" ("The next step is: read the file").
- In text all in capitals some words are spelled letter by letter, such as "IS" and, with British voices, "ERRORS"; Uri, ide, av, crl and mib are read as letters; the 2 in "T2b" or "G2P" is read as "to".
- Lead, tear, minute, bow and used take their less common sense only where a word next to them shows it: "full of lead", "a tear in the hem", "only minute amounts", "the bow of a canoe" and "the dog is used to the noise" take the usual one.
- British voices say "batteries" like the ballet term "batterie", stressed at the end.
- Read-along shows the piece being spoken, a sentence or part of a long one; it does not follow word by word. The last piece stays on screen while the panel fades out, about a third of a second.
- On Linux, on one laptop, the Read-along panel was seen keeping the previous piece's text while the counter moved on, for every read of one long session. It did not happen again after the laptop was restarted. 0.7.0 draws each piece afresh to guard against it, but nobody has seen that cure it. If you see it, quit Mouthy, open it again and read once more, and please open an issue saying whether that helped.
- On Linux without the layer shell (GNOME, or `MOUTHY_NO_GTK_LAYER_SHELL=1`), the overlay does not work on KDE Plasma with window tiling on: both the Read-along panel and the small pill appear to show as a black box that cannot be brought into view. It has not been tried with tiling off or on GNOME. With the layer shell, the default on KDE, the overlay works.
- The new words in the tray, the failure notices, the voice search and Read-along are in English in every language; only "Now add a key" and the language search box have translations, taken from Handy.

## 0.6.0 — 2026-12-19

Linux on Wayland, and voices that read their own language: Spanish, French, Italian, Brazilian Portuguese, Hindi, Japanese and Mandarin. Mouthy is still not signed or notarised and does not update itself.

### Linux

- Linux builds: a deb, an rpm and an AppImage for x86_64, built by GitHub Actions and attached to each release. They need glibc 2.39 or newer (Ubuntu 24.04, Fedora 40, Debian 13).
- The deb and rpm ask for OpenSSL 3, so they start on Ubuntu 26.10 and Fedora 45, which ship OpenSSL 4.
- espeak-ng is found where Linuxbrew and the system package manager put it, and the AppImage starts it with the system's own libraries; Settings says how to install it on Linux.
- On Wayland, bind `mouthy --speak-selection`, `--speak-clipboard` and `--stop` to keys in the desktop's settings; Settings → General lists them with the right path. The highlighted text and the clipboard are read as plain text with wl-clipboard's `wl-paste`, and Settings says whether it is installed. A held shortcut cannot stop what its first press started, and presses less than 0.7 s apart count as one.
- On Linux a copied password is refused only when it carries KDE's password hint. Most password managers add none there, so Speak Clipboard may read a copied password aloud.
- The overlay starts on under native Wayland with the GTK layer shell (KDE Plasma), and off elsewhere. It does not take the keyboard from the app you are typing in, except perhaps when Mouthy runs natively on a desktop without the layer shell, such as the rpm or deb on GNOME.
- In a Wayland session the AppImage runs as a native Wayland app, except on GNOME, where it stays under XWayland for the overlay's sake; `MOUTHY_GDK_BACKEND=x11` or `=wayland` chooses.
- From the AppImage, `--speak-file` takes a relative path from the folder it was run in.
- The tray icon is the plain mouth glyph, as on the Mac: white by default, and on KDE Plasma chosen to suit the panel theme.
- Mouthy runs without a tray icon when no appindicator library is installed; launching it again opens Settings. Whenever no tray icon shows (none installed, Show Tray Icon off, or `--no-tray`), closing Settings quits Mouthy.

### Languages

- Spanish, French, Italian, Brazilian Portuguese and Hindi voices read text in their own language, with numbers, times and English words read as a speaker of that language would. They need espeak-ng, which you install yourself (the README's Languages and Linux sections say how); without it they show a notice instead of speaking, and `--voice` with one of them uses the Settings voice unless the file is read as English.
- Japanese voices (`jf_*`, `jm_*`) read Japanese, with its numbers in Japanese and any English in it as English. Kanji need the Japanese dictionary, a 29 MB download on Settings → Models; with it particles and long vowels are said as spoken, and dates, counts and approximate counts such as 二、三日 read as they are said. Without it Japanese voices read kana only, and text that is mostly kanji shows a notice pointing at the download.
- Chinese voices (`zf_*`, `zm_*`) read Mandarin, with each word's tones and numbers read in Chinese, and any English in it as English.
- Japanese and Chinese voices read each sentence on its own, so every full stop gets its pause; a sentence under six characters, its full stop counted, is read together with a neighbour, and a Chinese one under ten is read with a neighbouring Chinese sentence when both end in a full stop or similar mark, so the pause between them is shorter.
- A 儿 that ends a Chinese word the dictionary lacks, as in 画画儿, joins that word as its "r" sound instead of being said as a syllable of its own.
- Settings → General → Reading Language, and `--lang en` with `--speak-file`, let a voice of another language read English text with its own accent; by default a voice reads its own language.
- A voice's Preview reads a sentence in its own language, and the voice picker no longer marks any voice as reading English only.
- Accented letters typed or copied as a letter plus a separate accent, as macOS file names often are, read like ordinary accented letters in Spanish, French, Italian, Portuguese and Hindi; Japanese voices also read half-width katakana, pausing at its half-width full stops and commas.
- **Changed:** Spanish, French, Italian, Portuguese and Hindi voices no longer read text as English: English text in one of them is read with its language's rules unless Reading Language is English or `--lang en` is passed. Japanese voices read kana as Japanese rather than dropping it, and Chinese voices read Chinese as Mandarin rather than skipping it; text with no Japanese or Chinese in it reads exactly as before.

### Added

- Settings → General → Overlay Position can be Centre, which shows the overlay in the middle of the screen, on macOS and Linux.

### Fixed

- The offline English voices read words their dictionary lacks, such as changelog, filesystem, getUserName, tsconfig or CHANGELOG, from the words they are made of instead of spelling them letter by letter; a few developer words (sudo, nginx, kubectl, Kubernetes) are read as developers say them. With **Pronounce unknown words with espeak-ng** on, unfamiliar names are left to espeak-ng.
- A word broken across two lines at a hyphen is read as one word, with no pause at the line break and no half spelled letter by letter.
- A command such as `mouthy --stop` no longer opens, or rotates away, the running app's log file.
- When the Settings window fails to start, it shows the error instead of staying empty.
- A web address in Chinese or Japanese text is read as "link" and the text after it is read too; it used to swallow everything up to the next space.

## 0.5.0 — 2026-11-02

For scripts: a tool such as a Claude Code skill can have Mouthy read each of its replies aloud, each new one cutting off the last. Mouthy is still not signed or notarised and does not update itself.

- `--speak-file <path>` reads a text file aloud and cuts off whatever Mouthy was saying, so a script can have each new message replace the last; it also speaks when it launches Mouthy.
- `--voice <voice>` with `--speak-file` reads that file in another voice or blend, such as `bm_lewis(70)+bm_george(30)`, so each script or session can sound different; a voice that is not downloaded falls back to the Settings voice.
- Lock-file updates for rustls, rustls-webpki, serde_with and openssl that close the advisories Dependabot opened (#8–#11).

## 0.4.1 — 2026-10-25

- The Settings voice picker lists only installed voices by default; a 'Show uninstalled voices' switch reveals the rest.

### Notes

- 0.4.0 was tagged but never published; this is the first release with the Phase 3 features below.

## 0.4.0 — 2026-10-25

Choosing a voice by ear: Settings lists all 54 Kokoro voices with Preview, and blends the voice in use with a second one. Also new: ⌥⇧⎋ reads the clipboard, skipping text a password manager marked secret; Settings refuses a shortcut another one already uses; a new icon; and the licences of the software Mouthy includes. Mouthy is still not signed or notarised and does not update itself.

### Added

- Voice picker in Settings → General → Speech: the voice in use at the top, then every voice by language, each with Download, Preview and Use, and an Installed only filter. With the HTTP server it lists the server's voices and says when the server has not answered a preview in 10 seconds. The Models page previews voices too, and a hotkey press stops a preview.
- Voice blends: the picker's Blend row mixes the voice in use with a second one on a slider, and Other… takes any blend of up to four voices written as Kokoro-FastAPI writes it, `bm_lewis(70)+bm_george(30)`, where each weight is a share of their sum and a voice without one counts as 1. Both engines speak blends; the offline voice reads with the first voice's pronunciation, refuses a name or blend it cannot read with a message, and the Models page shows each voice's share and downloads any that are missing.
- All 54 Kokoro v1.0 voices, labelled by language: Japanese, Mandarin, Spanish, French, Hindi, Italian and Brazilian Portuguese join British and American English.
- Speak clipboard: press ⌥⇧⎋ (Alt+Shift+Esc on Windows/Linux) to read the clipboard text aloud without copying the selection, for terminal programs such as Claude Code and nvim that leave no selection to copy. Clipboard text a password manager marked as secret is not read. Also available as `--speak-clipboard`.
- Settings refuses a shortcut that another one already uses. After an update, a new shortcut whose keys you already use starts unset.
- The app ships the licences of Mouthy and the software it includes, ONNX Runtime's third-party notices among them; Settings → About → Third-party licences opens them.

### Changed

- New app icon and menu-bar icons: a pair of lips, open while Mouthy is speaking.

### Notes

- Mouthy reads every text as English, so the non-English voices read English with their language's accent, not their own language.
- Going back to 0.3.0 with a blend selected: 0.3.0 reports the blend as a missing voice until you pick a single voice.

## 0.3.0 — 2026-10-24

Reading copied text as prose: lines wrapped by terminals, email and PDFs are joined again, and the offline voice says initialisms, dotted names, number ranges and abbreviations as a person would. New installs default to the American English voice `af_alloy`.

### Added

- Text wrapped onto several lines, as terminals, man pages, email and PDFs deliver it, is joined again before reading, so a sentence is no longer cut at every line end. A line is joined to the next only when the next line's first word would not have fitted on it, whether it starts with a capital or not, so lines of a similar width with no punctuation, such as an unmarked list, join too. Headings, list items, quotes, tables, chat lines, fenced code, code that opens a block with `{` or `:` and lines ending in punctuation keep their breaks, as do lines starting with a number, a code such as a commit hash, or a word in capitals such as a log level, outside lower-case prose.
- The offline voice spells initialisms by their letter names ("ID", "the API URL", "IDs", "U.S.", "e.g.") and reads camel-case names as their words ("GitHub", "macOS", "HTMLParser"). Capitals its dictionary knows as words stay words ("NASA", "RAM", "NOTE"), and JSON, YAML, TOML, README, TODO and FIXME are said as words.

### Changed

- New installs default to the American English voice `af_alloy` instead of `bm_lewis`; existing installs keep the voice they use.
- Settings with no speech engine saved, or an unreadable one, now use the offline voice instead of the HTTP server; installs that chose the HTTP server keep it.

### Fixed

- With the offline voice, a dash between two plain numbers reads "to", so "pages 10-12" is "pages ten to twelve" and "a 3-1 win" is "three to one".
- With the offline voice, a full stop inside a name no longer ends a sentence: "Node.js", "example.com" and ".env" are read with "dot", and "e.g." or "U.S." without pauses.
- With the offline voice, titles and common abbreviations are said in full without a pause after them: "Dr. Smith" is "Doctor Smith", and "Mr.", "Mrs.", "Ms.", "St.", "etc.", "vs.", "approx." and "No. 5" likewise.

## 0.2.0 — 2026-10-14

Offline speech: the Kokoro-82M voice runs inside Mouthy through ONNX Runtime, with the speech server kept as an alternative. The release app bundle is 62 MB on Apple Silicon (19.8 MB zipped), most of it ONNX Runtime and the offline voice's English lexicons.

### Added

- Offline speech: with Speech Engine set to Local (offline), the Kokoro-82M voice runs inside Mouthy from model files in its models folder, with no server. It loads in the background at launch, British voices (`b…`) get British pronunciations, and stopping ends synthesis at once. It reads each sentence in one go, so the intonation carries through to its end (only a sentence over 450 characters is cut, at a clause break), and trims the voice's padding so sentences join with natural pauses and speech starts sooner. Its memory reaches about 0.6–1.1 GB after long sentences and stays there while Mouthy runs. Missing files show a notice with Open Settings.
- The offline voice reads money, decimals, version numbers, years and decades, ordinals, times (including 7.30pm) and percentages as words, and leaves dates such as 2026-10-13 and phone or card numbers as written. Curly apostrophes and double quotes, accented letters (including an accent typed as a separate mark), ligatures and the minus sign are read as plain characters, so "don’t" and "café" are no longer spelled out, and a spaced dash keeps its pause.
- Settings → General → Pronounce unknown words with espeak-ng (off by default, Local only): with a separately installed espeak-ng (`brew install espeak-ng`), the offline voice asks it how to say words its dictionary lacks, such as names, instead of spelling them out. Mouthy does not bundle espeak-ng (GPL-3); it runs it as a separate program.
- Settings → Models downloads the offline voice from Hugging Face: the int8 or fp32 model and any of 28 English voices, with progress, cancel and resume, each checked against its published SHA-256. The page also picks the model and voice and deletes files; deleting the files in use frees their memory. Its status names a selected voice that has no file, such as a typed name, and shows why the voice failed to load. The missing-files notice's Open Settings opens it.

### Changed

- New installs use the offline voice by default; installs that used the HTTP server keep it, as do settings whose speech engine value cannot be read.
- With the offline voice, a long first sentence starts playing after its first clause (never inside a range such as 1914–1918), so speech begins sooner.
- Requires macOS 13.4 or later.
- Building downloads a prebuilt ONNX Runtime (about 10 MB, cached after the first build) for the offline voice and needs Rust 1.92 or newer. Intel and universal macOS builds no longer link.

### Fixed

- × on the overlay closes it without bringing the Settings window to the front.

## 0.1.0 (not released)

Mouthy starts as a fork of [Handy](https://github.com/cjpais/Handy) (CJ Pais, MIT) at upstream commit 7b2a28a, with speech-to-text replaced by text-to-speech. The release app bundle is 9.6 MB on Apple Silicon (4.4 MB zipped).

### Added

- Speak selection: press ⌥⎋ (Alt+Esc on Windows/Linux) to read the selected text aloud, and press again to stop. Playback starts once the first sentence is ready while the rest is still being synthesised.
- Speech through an OpenAI-compatible server that supports `pcm` output, such as Kokoro-FastAPI (default `http://127.0.0.1:8880`, voice `bm_lewis`). Errors show the server's own message, and a system proxy does not get in the way.
- Text clean-up before reading: links become "link", markdown symbols and extra whitespace go, lines without punctuation (headings, bullets) read as separate sentences, and common abbreviations such as "Dr." do not end a sentence. A sentence the server cannot speak is skipped.
- Selection capture that restores the clipboard afterwards, including rich content and password-manager privacy markers. It waits briefly for the hotkey's modifiers to be released before copying. Clipboards over 16 MB are not restored.
- Overlay states for speaking, "nothing selected" and errors, with an Open Settings button and a stop button.
- Tray items Speak Selection and Stop, the `--speak-selection` and `--stop` flags, and the signals `SIGUSR2` (speak) and `SIGUSR1` (stop, macOS only).
- Speech settings: server URL, voice (typed, or picked from the server's voice list), speed (0.5×–2×) and volume.

### Changed

- Rebranded to Mouthy: name, bundle identifier `com.azizi.mouthy`, placeholder icons, an indigo accent, and attribution to Handy in README, LICENSE and About.
- Launch at login, start hidden and the overlay settings live on the General page with the hotkey and speech settings.
- Wording no longer mentions transcription, recording or feedback sounds. Text whose meaning changed shows in English in other languages until translated.
- The Windows installer uses Tauri's standard template.

### Removed

- Speech-to-text: microphone capture, voice activity detection, recognition engines, the model catalog, downloader and Models page, and the microphone permission.
- Post-processing (LLM clean-up, Apple Intelligence, custom words, filler-word removal, Chinese script conversion, language detection) and transcript history.
- Pasting or typing text into the focused app and every paste-related setting.
- Start/stop sounds and sound themes; the output device setting stays.
- The Cancel shortcut, push-to-talk and hold modes, and the `--toggle-transcription`, `--toggle-post-process`, `--cancel`, `--transcribe-file`, `--list-devices` and `--list-models` flags.
- The auto-updater, What's New notes, Windows portable mode and settings migrations from Handy.
- Handy's sponsor images, donate link, CI workflows and Nix packaging, plus dependencies left unused by the above.

### Fixed

- Speech plays on output devices that reject the default 50 ms buffer, such as Bluetooth headsets.
- Holding the hotkey no longer stops the speech it started: a press stops speech only after the hotkey has been released.
