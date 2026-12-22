//! System tray icon and menu.
//!
//! The tray is driven by a single *desired state* snapshot ([`TrayDesired`])
//! that callers update through [`set_tray_state`], [`refresh_tray_icon`] and
//! [`update_tray_menu`]. Every such call just records intent and schedules a
//! single applier on the main thread, which diffs the desired snapshot against
//! what is currently displayed and touches the native tray only for the parts
//! that actually changed. Requests that arrive while an apply is pending are
//! coalesced into it, so bursts of state changes never queue up native work.
//!
//! Why: native tray updates are the lever we control for the macOS tray
//! disappearance bug (tauri-apps/tauri#12060, cjpais/Handy#1948). Rebuilding
//! the full menu several times per session from several threads let concurrent
//! rebuilds interleave and leave a stale menu behind.
//!
//! Exception: [`set_tray_visibility`] and [`recreate_tray_icon`] call the tray
//! directly. Visibility is a separate attribute that never participates in the
//! icon/menu diff, both are rare and user-initiated, and Tauri marshals them
//! onto the main thread so they serialize with the applier anyway. Re-showing
//! a hidden tray relies on tray-icon recreating it from the last applied
//! icon/menu/tooltip, so those must only ever be set through the applier.

use crate::settings::{self, AppSettings, ReadingLanguage, TtsBackend};
use crate::tray_i18n::{get_tray_translations, TrayStrings};
use crate::tts::catalog::{self, VoiceLanguage};
use crate::tts::voice::{self, VoiceSpec};
use log::{debug, error, info, trace, warn};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIcon;
use tauri::{AppHandle, Emitter, Manager, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIconState {
    Idle,
    Speaking,
}

impl TrayIconState {
    /// Whether the menu's Stop item is enabled.
    fn is_busy(self) -> bool {
        self == TrayIconState::Speaking
    }
}

/// Everything the tray *menu* (and tooltip) depends on. When two snapshots
/// compare equal the menu is not rebuilt.
#[derive(Clone, Debug, PartialEq, Eq)]
struct MenuInputs {
    busy: bool,
    /// Shortcuts are blocked (macOS Secure Input).
    secure_input: bool,
    /// A failure's notice is up: a read failed, or the voice cannot read.
    cannot_read: bool,
    locale: String,
    voice: Option<VoiceMenu>,
}

/// The Voice submenu and Read as English, for the local engine only: the tray
/// never asks a server for its voices.
#[derive(Clone, Debug, PartialEq, Eq)]
struct VoiceMenu {
    title: String,
    /// The blend in use, worded as Settings words it; no voice is ticked then.
    blend: Option<String>,
    /// Installed voices under their language headings, as the picker orders them.
    languages: Vec<VoiceGroup>,
    read_as_english: Tick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct VoiceGroup {
    heading: String,
    voices: Vec<VoiceItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct VoiceItem {
    id: String,
    name: String,
    ticked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tick {
    label: String,
    ticked: bool,
    enabled: bool,
}

/// From this many language headings ("Other" counts), each language is its
/// own submenu; with fewer, one list under greyed headings.
const NESTED_FROM_LANGUAGES: usize = 3;

impl VoiceMenu {
    fn nested(&self) -> bool {
        self.languages.len() >= NESTED_FROM_LANGUAGES
    }
}

impl MenuInputs {
    /// One badge stands for every line under the version, so it goes only
    /// when the last of them does.
    fn badge(&self) -> bool {
        self.secure_input || self.cannot_read
    }
}

/// Complete description of what the tray should look like.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TrayDesired {
    icon_path: &'static str,
    menu: MenuInputs,
}

struct TrayInner {
    /// Intent set by [`set_tray_state`].
    icon_state: TrayIconState,
    /// Latest computed snapshot, waiting to be (or just) applied.
    desired: Option<TrayDesired>,
    /// Icon the native tray currently shows. Only updated when `set_icon`
    /// succeeds, so a failed update is retried on the next sync.
    applied_icon: Option<&'static str>,
    /// Inputs the native menu was last successfully built from. The tooltip
    /// is derived from the same inputs and set best-effort alongside the menu;
    /// it is not tracked separately.
    applied_menu: Option<MenuInputs>,
    /// An apply is scheduled on the main thread.
    pending: bool,
    /// Decoded icons by resource path so the main thread never touches disk.
    icons: HashMap<&'static str, Image<'static>>,
    /// Handed out to each sync request in trigger order, so a slow request
    /// can't overwrite the snapshot of one that was triggered after it.
    next_seq: u64,
    /// Sequence number of the request that produced `desired`.
    desired_seq: u64,
    /// The installed voices, listed off the main thread (`refresh_voice_menu`).
    voices: Vec<String>,
    /// Handed out to each listing, so a slow one can't overwrite a later one.
    voices_asked: u64,
    /// The listing `voices` came from.
    voices_listed: u64,
}

/// Tauri managed state owning the tray's desired/applied snapshots.
pub struct TrayState(Mutex<TrayInner>);

impl TrayState {
    pub fn new() -> Self {
        Self(Mutex::new(TrayInner {
            icon_state: TrayIconState::Idle,
            desired: None,
            applied_icon: None,
            applied_menu: None,
            pending: false,
            icons: HashMap::new(),
            next_seq: 0,
            desired_seq: 0,
            voices: Vec::new(),
            voices_asked: 0,
            voices_listed: 0,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, TrayInner> {
        self.0.lock().unwrap_or_else(|poisoned| {
            warn!("Tray state mutex was poisoned, recovering");
            poisoned.into_inner()
        })
    }
}

impl Default for TrayState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppTheme {
    Dark,
    Light,
}

/// Gets the theme of the bar the tray icon sits on.
pub fn get_current_theme(app: &AppHandle) -> AppTheme {
    if cfg!(target_os = "linux") {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let config = app.path().config_dir().ok();
        // Not the window theme: on Linux that is the colour-scheme portal, not the panel.
        plasma_panel_theme(&desktop, |name| {
            std::fs::read_to_string(config.as_ref()?.join(name)).ok()
        })
        .unwrap_or(AppTheme::Dark)
    } else {
        // On Windows the tray icon sits on the taskbar, which follows the
        // *system* theme (SystemUsesLightTheme), not the app theme. With the
        // "Custom" personalization mode the two can differ (e.g. dark taskbar
        // + light apps), and the window theme would pick an icon that is
        // invisible against the taskbar.
        #[cfg(target_os = "windows")]
        if let Some(theme) = windows_taskbar_theme() {
            return theme;
        }

        // On other platforms, map system theme to our app theme
        if let Some(main_window) = app.get_webview_window("main") {
            match main_window.theme().unwrap_or(Theme::Dark) {
                Theme::Light => AppTheme::Light,
                Theme::Dark => AppTheme::Dark,
                _ => AppTheme::Dark, // Default fallback
            }
        } else {
            AppTheme::Dark
        }
    }
}

/// Reads the Windows taskbar theme from the registry.
///
/// Returns None if the value is missing (older Windows 10 builds default to a
/// dark taskbar there, but falling back to the window theme is safer than
/// guessing).
#[cfg(target_os = "windows")]
fn windows_taskbar_theme() -> Option<AppTheme> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let personalize = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .ok()?;
    let system_uses_light: u32 = personalize.get_value("SystemUsesLightTheme").ok()?;
    Some(if system_uses_light == 1 {
        AppTheme::Light
    } else {
        AppTheme::Dark
    })
}

/// The KDE Plasma panel's theme, from the Plasma config files `read` returns
/// by name. None off Plasma, or when the files don't say for sure.
fn plasma_panel_theme(desktop: &str, read: impl Fn(&str) -> Option<String>) -> Option<AppTheme> {
    if !desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE")) {
        return None;
    }
    let style = read("plasmarc")
        .and_then(|text| config_value(&text, "Theme", "name").map(str::to_lowercase));
    match style.as_deref() {
        // The default Breeze style colours the panel from the colour scheme.
        None | Some("default") => {
            let kdeglobals = read("kdeglobals")?;
            let mut rgb = config_value(&kdeglobals, "Colors:Window", "BackgroundNormal")?
                .split(',')
                .map(|part| part.trim().parse::<u8>().ok().map(u32::from));
            let (r, g, b) = (rgb.next()??, rgb.next()??, rgb.next()??);
            // Qt's qGray: darker than mid-grey is a dark panel.
            Some(if (r * 11 + g * 16 + b * 5) / 32 < 128 {
                AppTheme::Dark
            } else {
                AppTheme::Light
            })
        }
        // Light only by exact name: "light" is also in dark styles' names
        // (Twilight, Moonlight), and white is the default anyway.
        Some(name) if name.contains("dark") => Some(AppTheme::Dark),
        Some("breeze-light") => Some(AppTheme::Light),
        Some(_) => None,
    }
}

/// A key's value in a KConfig (INI-style) file.
fn config_value<'a>(text: &'a str, group: &str, key: &str) -> Option<&'a str> {
    let mut in_group = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_group = name == group;
        } else if in_group {
            match line.split_once('=') {
                Some((k, v)) if k.trim() == key => return Some(v.trim()),
                _ => {}
            }
        }
    }
    None
}

/// Gets the appropriate icon path for the given theme and state.
///
/// `warning` overlays a badge on the idle icon while keyboard shortcuts are
/// blocked (macOS Secure Input) or a failure's notice is up; the speaking
/// icon is kept so in-flight activity stays recognizable.
pub fn get_icon_path(theme: AppTheme, state: TrayIconState, warning: bool) -> &'static str {
    if warning && state == TrayIconState::Idle {
        return match theme {
            AppTheme::Dark => "resources/tray_idle_warning.png",
            AppTheme::Light => "resources/tray_idle_warning_dark.png",
        };
    }
    match (theme, state) {
        // Dark theme uses light icons
        (AppTheme::Dark, TrayIconState::Idle) => "resources/tray_idle.png",
        (AppTheme::Dark, TrayIconState::Speaking) => "resources/tray_speaking.png",
        // Light theme uses dark icons
        (AppTheme::Light, TrayIconState::Idle) => "resources/tray_idle_dark.png",
        (AppTheme::Light, TrayIconState::Speaking) => "resources/tray_speaking_dark.png",
    }
}

/// Sets the state shown by the tray (icon + Stop menu item).
pub fn set_tray_state(app: &AppHandle, state: TrayIconState) {
    sync_tray_with(app, |inner| inner.icon_state = state);
}

/// Re-syncs the tray after something other than the speaking state changed
/// (theme, Secure Input warning, notice). The speaking state itself is
/// preserved.
pub fn refresh_tray_icon(app: &AppHandle) {
    sync_tray(app);
}

/// Re-syncs the tray after something the menu depends on changed (language,
/// settings).
pub fn update_tray_menu(app: &AppHandle) {
    sync_tray(app);
}

/// Rebuilds the menu even if nothing it shows changed: clicking a check item
/// ticks or unticks it natively, so re-choosing the voice in use would leave
/// it unticked (as in cjpais/Handy#1319).
fn rebuild_tray_menu(app: &AppHandle) {
    sync_tray_with(app, forget_applied_menu);
}

fn forget_applied_menu(inner: &mut TrayInner) {
    inner.applied_menu = None;
}

/// Whether the icon and the menu differ from what the tray shows.
fn stale(inner: &TrayInner, desired: &TrayDesired) -> (bool, bool) {
    (
        inner.applied_icon != Some(desired.icon_path),
        inner.applied_menu.as_ref() != Some(&desired.menu),
    )
}

/// Re-syncs the tray after the voices, the voice or its reading language may
/// have changed: at once from the settings, then again if listing the
/// installed voices, off the main thread, finds them changed.
pub fn refresh_voice_menu(app: &AppHandle) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    sync_tray(app);
    let asked = {
        let mut inner = state.lock();
        inner.voices_asked += 1;
        inner.voices_asked
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let voices = crate::commands::models_dir(&app)
            .map(|dir| crate::tts::local::installed_voices(&dir))
            .unwrap_or_default();
        let Some(state) = app.try_state::<TrayState>() else {
            return;
        };
        {
            let mut inner = state.lock();
            if asked < inner.voices_listed {
                return;
            }
            inner.voices_listed = asked;
            if inner.voices == voices {
                return;
            }
            inner.voices = voices;
        }
        sync_tray(&app);
    });
}

/// Records the current desired tray state and schedules one apply on the main
/// thread (or lets an already-pending apply pick it up). Never blocks on the
/// main thread.
///
/// The snapshot (settings, Secure Input state, notice) is computed on the
/// *calling* thread on purpose: the main-thread applier must not take locks
/// that a worker may hold across slow work (see cjpais/Handy#1716).
pub fn sync_tray(app: &AppHandle) {
    sync_tray_with(app, |_| {});
}

fn sync_tray_with(app: &AppHandle, update: impl FnOnce(&mut TrayInner)) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };

    // Record intent and claim a sequence number in one critical section, so
    // sequence order == the order in which state changes were requested.
    let (seq, icon_state, voices) = {
        let mut inner = state.lock();
        update(&mut inner);
        inner.next_seq += 1;
        (inner.next_seq, inner.icon_state, inner.voices.clone())
    };

    // Tray not built yet (early secure-input monitor callbacks). The intent
    // is kept and picked up by the first sync after the tray exists.
    if app.try_state::<TrayIcon>().is_none() {
        return;
    }

    let desired = compute_desired(app, icon_state, &voices);

    // Decode the icon off the main thread, once per path, outside the lock.
    let needs_icon = !state.lock().icons.contains_key(desired.icon_path);
    let loaded_icon = if needs_icon {
        match load_tray_icon(
            app.path()
                .resolve(desired.icon_path, tauri::path::BaseDirectory::Resource),
        ) {
            Ok(image) => Some(image),
            Err(err) => {
                error!("Failed to load tray icon '{}': {err}", desired.icon_path);
                None
            }
        }
    } else {
        None
    };

    let schedule = {
        let mut inner = state.lock();
        if let Some(image) = loaded_icon {
            inner.icons.insert(desired.icon_path, image);
        }
        if seq < inner.desired_seq {
            // A request triggered after this one already stored its snapshot
            // (and scheduled an apply). Ours is stale; drop it.
            trace!(
                "tray sync: request {seq} superseded by {}",
                inner.desired_seq
            );
            return;
        }
        inner.desired = Some(desired);
        inner.desired_seq = seq;
        // If an apply is already pending it will read the snapshot we just
        // stored; otherwise schedule one.
        !std::mem::replace(&mut inner.pending, true)
    };

    if schedule {
        post_apply(app);
    } else {
        trace!("tray sync: apply already pending");
    }
}

fn compute_desired(app: &AppHandle, icon_state: TrayIconState, voices: &[String]) -> TrayDesired {
    let settings = settings::get_settings(app);
    let strings = get_tray_translations(Some(settings.app_language.clone()));
    desired(
        get_current_theme(app),
        icon_state,
        MenuInputs {
            busy: icon_state.is_busy(),
            secure_input: crate::secure_input::tray_warning_active(app),
            cannot_read: crate::overlay::has_notice(app),
            voice: voice_menu(&settings, voices, &strings),
            locale: settings.app_language,
        },
    )
}

/// The Voice submenu and Read as English for `settings`, listing `installed`.
fn voice_menu(
    settings: &AppSettings,
    installed: &[String],
    strings: &TrayStrings,
) -> Option<VoiceMenu> {
    if settings.tts_backend != TtsBackend::Local {
        return None;
    }
    let spec = VoiceSpec::parse(&settings.tts_voice).ok();
    let parts: Vec<(&str, f32)> = spec
        .as_ref()
        .map_or_else(Vec::new, |spec| spec.shares().collect());
    let current = match parts.as_slice() {
        [(voice, _)] => Some(*voice),
        _ => None,
    };
    let blend = (parts.len() > 1).then(|| {
        let shared = shared_with(installed, &parts);
        let voices = voice::blend_percents(parts.iter().copied())
            .into_iter()
            .map(|(id, percent)| format!("{} {percent}%", voice_label(id, &shared, strings)))
            .collect::<Vec<_>>()
            .join(" + ");
        strings.blend_summary.replace("{{voices}}", &voices)
    });
    // The engine reads a blend in its first voice's language, and an id
    // naming none as American English.
    let first = parts
        .first()
        .map_or(settings.tts_voice.as_str(), |&(id, _)| id);
    let english_voice = matches!(
        VoiceLanguage::of(first),
        None | Some(VoiceLanguage::AmericanEnglish | VoiceLanguage::BritishEnglish)
    );
    let read_as_english = Tick {
        label: strings.read_as_english.clone(),
        ticked: settings.tts_language == ReadingLanguage::English,
        enabled: !english_voice,
    };
    let name = match (current, &blend) {
        (_, Some(_)) => strings.blend_title.clone(),
        (Some(voice), None) => voice_label(voice, &shared_with(installed, &parts), strings),
        (None, None) => catalog::display_name(&settings.tts_voice),
    };
    // Only where Read as English changes what is heard.
    let title = if read_as_english.enabled && read_as_english.ticked {
        &strings.current_voice_as_english
    } else {
        &strings.current_voice
    };
    Some(VoiceMenu {
        title: title.replace("{{voice}}", &name),
        blend,
        languages: voice_groups(installed, current, strings),
        read_as_english,
    })
}

/// Ids whose name another installed voice or another part of the voice in
/// use shares: outside a heading, a name carries its language only then.
fn shared_with(installed: &[String], parts: &[(&str, f32)]) -> HashSet<String> {
    catalog::shared_names(
        installed
            .iter()
            .map(String::as_str)
            .chain(parts.iter().map(|&(id, _)| id)),
    )
}

/// `installed` as the picker lists them: by language, English first, then
/// in the catalog's order, ids naming no language last; names A–Z.
fn voice_groups(
    installed: &[String],
    current: Option<&str>,
    strings: &TrayStrings,
) -> Vec<VoiceGroup> {
    let mut ids: Vec<&str> = installed.iter().map(String::as_str).collect();
    ids.sort_by_key(|id| (catalog::voice_position(id).unwrap_or(usize::MAX), *id));
    let mut groups: Vec<(Option<VoiceLanguage>, Vec<&str>)> = vec![
        (Some(VoiceLanguage::BritishEnglish), Vec::new()),
        (Some(VoiceLanguage::AmericanEnglish), Vec::new()),
    ];
    for id in ids {
        let language = catalog::display_language(id);
        match groups.iter_mut().find(|(key, _)| *key == language) {
            Some((_, voices)) => voices.push(id),
            None => groups.push((language, vec![id])),
        }
    }
    groups.sort_by_key(|(language, _)| language.is_none());
    groups
        .into_iter()
        .filter(|(_, voices)| !voices.is_empty())
        .map(|(language, mut voices)| {
            voices.sort_by_cached_key(|id| {
                let name = catalog::display_name(id);
                (name.to_lowercase(), name, id.to_string())
            });
            VoiceGroup {
                heading: language.map_or_else(
                    || strings.other_group.clone(),
                    |language| language_name(strings, language).to_string(),
                ),
                voices: voices
                    .into_iter()
                    .map(|id| VoiceItem {
                        id: id.to_string(),
                        name: catalog::display_name(id),
                        ticked: current == Some(id),
                    })
                    .collect(),
            }
        })
        .collect()
}

fn language_name(strings: &TrayStrings, language: VoiceLanguage) -> &str {
    match language {
        VoiceLanguage::AmericanEnglish => &strings.language_american_english,
        VoiceLanguage::BritishEnglish => &strings.language_british_english,
        VoiceLanguage::Japanese => &strings.language_japanese,
        VoiceLanguage::Mandarin => &strings.language_mandarin,
        VoiceLanguage::Spanish => &strings.language_spanish,
        VoiceLanguage::French => &strings.language_french,
        VoiceLanguage::Hindi => &strings.language_hindi,
        VoiceLanguage::Italian => &strings.language_italian,
        VoiceLanguage::BrazilianPortuguese => &strings.language_brazilian_portuguese,
    }
}

/// A voice outside a language heading: its name, with its language where
/// another voice here shares the name ("Dora (Spanish)").
fn voice_label(id: &str, shared: &HashSet<String>, strings: &TrayStrings) -> String {
    match catalog::display_language(id) {
        Some(language) if shared.contains(id) => {
            format!(
                "{} ({})",
                catalog::display_name(id),
                language_name(strings, language)
            )
        }
        _ => catalog::display_name(id),
    }
}

fn desired(theme: AppTheme, icon_state: TrayIconState, menu: MenuInputs) -> TrayDesired {
    TrayDesired {
        icon_path: get_icon_path(theme, icon_state, menu.badge()),
        menu,
    }
}

fn post_apply(app: &AppHandle) {
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || apply_on_main(&handle)) {
        // Event loop is gone (shutdown). Clear `pending` so a later call, if
        // any, doesn't wait forever for an apply that will never run.
        error!("Failed to dispatch tray update to the main thread: {err}");
        if let Some(state) = app.try_state::<TrayState>() {
            state.lock().pending = false;
        }
    }
}

/// The single writer to the native tray. Runs on the main thread.
fn apply_on_main(app: &AppHandle) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    let Some(tray) = app.try_state::<TrayIcon>() else {
        return;
    };

    let started = Instant::now();
    let (desired, icon, icon_changed, menu_changed) = {
        let mut inner = state.lock();
        inner.pending = false;
        let Some(desired) = inner.desired.clone() else {
            return;
        };
        let (icon_changed, menu_changed) = stale(&inner, &desired);
        if !icon_changed && !menu_changed {
            trace!("tray apply: nothing changed");
            return;
        }
        let icon = inner.icons.get(desired.icon_path).cloned();
        (desired, icon, icon_changed, menu_changed)
    };

    // Each part is recorded as applied only if its native call succeeded, so a
    // transient failure is retried on the next sync instead of being
    // remembered as displayed.
    let mut icon_ok = false;
    if icon_changed {
        match icon {
            Some(image) => match tray.set_icon_with_as_template(Some(image), true) {
                Ok(()) => icon_ok = true,
                Err(err) => error!("Failed to update tray icon '{}': {err}", desired.icon_path),
            },
            None => error!("Tray icon '{}' is not loaded", desired.icon_path),
        }
    }

    let mut menu_ok = false;
    if menu_changed {
        match build_menu(app, &desired.menu) {
            Ok((menu, tooltip)) => match tray.set_menu(Some(menu)) {
                Ok(()) => {
                    menu_ok = true;
                    // Best-effort: logged, not retried. The tooltip is cosmetic
                    // and can only fail on Windows, where a failing
                    // Shell_NotifyIcon call means the icon is failing too.
                    // Gating `menu_ok` on it would re-run the full menu
                    // rebuild on every sync for the cheapest mutation.
                    if let Err(err) = tray.set_tooltip(Some(tooltip)) {
                        error!("Failed to set tray tooltip: {err}");
                    }
                }
                Err(err) => error!("Failed to set tray menu: {err}"),
            },
            Err(err) => error!("Failed to build tray menu: {err}"),
        }
    }

    {
        let mut inner = state.lock();
        if icon_ok {
            inner.applied_icon = Some(desired.icon_path);
        }
        if menu_ok {
            inner.applied_menu = Some(desired.menu.clone());
        }
    }

    debug!(
        "tray apply: icon={} menu={} busy={} took={:?}",
        if icon_changed {
            desired.icon_path
        } else {
            "unchanged"
        },
        if menu_changed { "rebuilt" } else { "unchanged" },
        desired.menu.busy,
        started.elapsed()
    );
}

fn load_tray_icon(resolved_icon_path: tauri::Result<PathBuf>) -> tauri::Result<Image<'static>> {
    let resolved_icon_path = resolved_icon_path?;
    Image::from_path(&resolved_icon_path).map(Image::to_owned)
}

pub fn tray_tooltip() -> String {
    version_label()
}

fn version_label() -> String {
    if cfg!(debug_assertions) {
        format!("Mouthy v{} (Dev)", env!("CARGO_PKG_VERSION"))
    } else {
        format!("Mouthy v{}", env!("CARGO_PKG_VERSION"))
    }
}

/// The lines under the version, each opening Settings, where the full story
/// is, in Settings' order: blocked shortcuts (macOS Secure Input), then a
/// failure: a read that failed, or a voice that cannot read.
fn warning_lines(inputs: &MenuInputs, strings: &TrayStrings) -> Vec<(&'static str, String)> {
    let mut lines = Vec::new();
    if inputs.secure_input {
        lines.push(("secure_input_warning", strings.secure_input_warning.clone()));
    }
    if inputs.cannot_read {
        lines.push(("cannot_read", strings.cannot_read.clone()));
    }
    lines
}

/// Builds the tray menu and tooltip for the given inputs. Pure with respect
/// to app state: everything it depends on is in `inputs`.
fn build_menu(app: &AppHandle, inputs: &MenuInputs) -> tauri::Result<(Menu<tauri::Wry>, String)> {
    let strings = get_tray_translations(Some(inputs.locale.clone()));

    // Platform-specific accelerators
    #[cfg(target_os = "macos")]
    let (settings_accelerator, quit_accelerator) = (Some("Cmd+,"), Some("Cmd+Q"));
    #[cfg(not(target_os = "macos"))]
    let (settings_accelerator, quit_accelerator) = (Some("Ctrl+,"), Some("Ctrl+Q"));

    let separator = || PredefinedMenuItem::separator(app);
    let menu = Menu::new(app)?;
    let version_label = version_label();
    menu.append(&MenuItem::with_id(
        app,
        "version",
        &version_label,
        false,
        None::<&str>,
    )?)?;
    menu.append(&separator()?)?;

    // Right below the version line, so they're the first actionable thing seen.
    let mut tooltip = version_label;
    let lines = warning_lines(inputs, &strings);
    for (id, label) in &lines {
        menu.append(&MenuItem::with_id(app, *id, label, true, None::<&str>)?)?;
        tooltip = format!("{tooltip} — {label}");
    }
    if !lines.is_empty() {
        menu.append(&separator()?)?;
    }

    menu.append(&MenuItem::with_id(
        app,
        "speak_selection",
        &strings.speak_selection,
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "stop",
        &strings.stop,
        inputs.busy,
        None::<&str>,
    )?)?;
    if let Some(voice) = &inputs.voice {
        menu.append(&voice_submenu(app, voice)?)?;
        let read_as_english = &voice.read_as_english;
        menu.append(&CheckMenuItem::with_id(
            app,
            "read_as_english",
            &read_as_english.label,
            read_as_english.enabled,
            read_as_english.ticked,
            None::<&str>,
        )?)?;
    }
    menu.append(&separator()?)?;
    menu.append(&MenuItem::with_id(
        app,
        "settings",
        &strings.settings,
        true,
        settings_accelerator,
    )?)?;
    menu.append(&separator()?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        &strings.quit,
        true,
        quit_accelerator,
    )?)?;

    Ok((menu, tooltip))
}

fn voice_submenu(app: &AppHandle, menu: &VoiceMenu) -> tauri::Result<Submenu<tauri::Wry>> {
    let choices = menu.blend.is_some() || !menu.languages.is_empty();
    let submenu = Submenu::with_id(app, "voice", &menu.title, choices)?;
    if let Some(blend) = &menu.blend {
        // Disabled: it says what is in use, and choosing a voice replaces it.
        submenu.append(&CheckMenuItem::with_id(
            app,
            "voice_blend",
            blend,
            false,
            true,
            None::<&str>,
        )?)?;
        submenu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let item = |voice: &VoiceItem| {
        CheckMenuItem::with_id(
            app,
            format!("voice:{}", voice.id),
            &voice.name,
            true,
            voice.ticked,
            None::<&str>,
        )
    };
    for (i, group) in menu.languages.iter().enumerate() {
        if menu.nested() {
            let language =
                Submenu::with_id(app, format!("voice_language:{i}"), &group.heading, true)?;
            for voice in &group.voices {
                language.append(&item(voice)?)?;
            }
            submenu.append(&language)?;
        } else {
            submenu.append(&MenuItem::with_id(
                app,
                format!("voice_heading:{i}"),
                &group.heading,
                false,
                None::<&str>,
            )?)?;
            for voice in &group.voices {
                submenu.append(&item(voice)?)?;
            }
        }
    }
    Ok(submenu)
}

/// What a click on the Voice submenu or Read as English changes.
#[derive(Debug, PartialEq, Eq)]
enum VoiceChange {
    Voice(String),
    /// The reading language, as `change_tts_language_setting` takes it.
    Language(&'static str),
}

/// The setting a click on menu item `id` changes, or `None` when it changes
/// nothing: the voice already in use, or an item outside the voice menu.
fn voice_change(id: &str, settings: &AppSettings) -> Option<VoiceChange> {
    if id == "read_as_english" {
        return Some(VoiceChange::Language(match settings.tts_language {
            ReadingLanguage::English => "voice",
            ReadingLanguage::Voice => "en",
        }));
    }
    let voice = id.strip_prefix("voice:")?;
    (voice != settings.tts_voice).then(|| VoiceChange::Voice(voice.to_string()))
}

/// Applies a click on the Voice submenu or Read as English as Settings would,
/// then rebuilds the menu from the settings, so every tick shows what is
/// stored whatever the click did to it.
pub fn voice_menu_clicked(app: &AppHandle, id: &str) {
    if id != "read_as_english" && !id.starts_with("voice:") {
        return;
    }
    if let Some(change) = voice_change(id, &settings::get_settings(app)) {
        let (setting, value, changed) = match change {
            VoiceChange::Voice(voice) => (
                "tts_voice",
                voice.clone(),
                crate::shortcut::change_tts_voice_setting(app.clone(), voice),
            ),
            VoiceChange::Language(language) => (
                "tts_language",
                language.to_string(),
                crate::shortcut::change_tts_language_setting(app.clone(), language.to_string()),
            ),
        };
        match changed {
            Ok(()) => {
                info!("Changed {setting} to {value} from the tray");
                let change = serde_json::json!({ "setting": setting, "value": value });
                if let Err(e) = app.emit("settings-changed", change) {
                    warn!("Failed to report the {setting} change: {e}");
                }
                // No Settings page is in sight to say why it cannot read.
                crate::actions::show_if_unreadable(app);
            }
            Err(e) => error!("Failed to change {setting} from the tray: {e}"),
        }
    }
    rebuild_tray_menu(app);
}

pub fn set_tray_visibility(app: &AppHandle, visible: bool) {
    let Some(tray) = app.try_state::<TrayIcon>() else {
        return;
    };
    if let Err(e) = tray.set_visible(visible) {
        error!("Failed to set tray visibility: {}", e);
    } else {
        info!("Tray visibility set to: {}", visible);
    }
}

/// Recovery for the macOS tray-disappearance bug (#1948, tauri-apps/tauri#12060):
/// the `NSStatusItem` can silently vanish with no error surfaced to the app.
/// Hiding and re-showing the tray recreates it with its current icon, menu and
/// tooltip. Called when the user "relaunches" Mouthy while it is already running
/// (`RunEvent::Reopen` for Spotlight/Finder/Dock, the single-instance callback
/// for a second process) — the natural "where did my icon go?" moment — so a
/// relaunch brings the icon back without a full quit.
#[cfg(target_os = "macos")]
pub fn recreate_tray_icon(app: &AppHandle) {
    let no_tray = app
        .try_state::<crate::cli::CliArgs>()
        .map(|args| args.no_tray)
        .unwrap_or(false);
    if no_tray || !settings::get_settings(app).show_tray_icon {
        return;
    }
    let Some(tray) = app.try_state::<TrayIcon>() else {
        return;
    };
    info!("Recreating tray icon on relaunch");
    if let Err(e) = tray.set_visible(false).and_then(|_| tray.set_visible(true)) {
        error!("Failed to recreate tray icon: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        desired, forget_applied_menu, get_icon_path, load_tray_icon, plasma_panel_theme, stale,
        voice_change, voice_menu, warning_lines, AppTheme, MenuInputs, TrayIconState, TrayState,
        VoiceChange, VoiceMenu,
    };
    use crate::overlay::{Notice, OverlayView};
    use crate::settings::{self, AppSettings, ReadingLanguage, TtsBackend};
    use crate::tray_i18n::{get_tray_translations, TrayStrings, TRANSLATIONS};
    use crate::tts::catalog::{self, ModelFileKind};
    use crate::tts::voice::VoiceSpec;

    fn inputs(busy: bool) -> MenuInputs {
        MenuInputs {
            busy,
            secure_input: false,
            cannot_read: false,
            locale: "en".to_string(),
            voice: None,
        }
    }

    fn english() -> TrayStrings {
        get_tray_translations(Some("en".into()))
    }

    fn local(voice: &str, language: ReadingLanguage) -> AppSettings {
        AppSettings {
            tts_backend: TtsBackend::Local,
            tts_voice: voice.into(),
            tts_language: language,
            ..settings::get_default_settings()
        }
    }

    fn installed(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    fn menu(voice: &str, language: ReadingLanguage, ids: &[&str]) -> VoiceMenu {
        voice_menu(&local(voice, language), &installed(ids), &english()).unwrap()
    }

    /// Each heading with its voices, the ticked ones marked.
    fn listed(menu: &VoiceMenu) -> Vec<(String, Vec<String>)> {
        menu.languages
            .iter()
            .map(|group| {
                let voices = group
                    .voices
                    .iter()
                    .map(|voice| format!("{}{}", voice.name, if voice.ticked { " ✓" } else { "" }))
                    .collect();
                (group.heading.clone(), voices)
            })
            .collect()
    }

    #[test]
    fn the_server_gets_no_voice_menu() {
        let settings = AppSettings {
            tts_backend: TtsBackend::Http,
            ..local("af_alloy", ReadingLanguage::Voice)
        };
        assert_eq!(
            voice_menu(&settings, &installed(&["af_alloy"]), &english()),
            None
        );
    }

    #[test]
    fn installed_voices_are_listed_as_the_picker_lists_them() {
        let menu = menu(
            "bm_lewis",
            ReadingLanguage::Voice,
            &[
                "pf_dora",
                "zf_xiaobei",
                "my_voice",
                "jf_alpha",
                "em_alex",
                "bm_lewis",
                "bf_emma",
                "am_adam",
                "bm_george",
                "af_alloy",
                "ef_dora",
            ],
        );
        let own = |heading: &str, voices: &[&str]| {
            (
                heading.to_string(),
                voices.iter().map(|v| v.to_string()).collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            listed(&menu),
            [
                own("British English", &["Emma", "George", "Lewis ✓"]),
                own("American English", &["Adam", "Alloy"]),
                own("Japanese", &["Alpha"]),
                own("Mandarin Chinese", &["Xiaobei"]),
                own("Spanish", &["Alex", "Dora"]),
                own("Brazilian Portuguese", &["Dora"]),
                own("Other", &["my_voice"]),
            ]
        );
        assert_eq!(menu.blend, None);
        assert_eq!(menu.title, "Voice: Lewis");
        assert!(menu.nested(), "seven headings");
    }

    #[test]
    fn the_submenu_names_the_voice_in_use() {
        let title = |voice: &str, ids: &[&str]| menu(voice, ReadingLanguage::Voice, ids).title;
        assert_eq!(title("bf_emma", &["bf_emma"]), "Voice: Emma");
        assert_eq!(
            title("ef_dora", &["ef_dora", "pf_dora"]),
            "Voice: Dora (Spanish)"
        );
        assert_eq!(title("ef_dora", &["ef_dora"]), "Voice: Dora");
        assert_eq!(title("bf_alice", &[]), "Voice: Alice");
        assert_eq!(
            title("bm_lewis(70)+bm_george(30)", &["bm_lewis"]),
            "Voice: Blend"
        );
        assert_eq!(title("not a voice", &[]), "Voice: not a voice");

        // Read as English shows only where it changes what is heard.
        let titled = |voice: &str, language| menu(voice, language, &["ef_dora", "bf_emma"]).title;
        assert_eq!(
            titled("ef_dora", ReadingLanguage::English),
            "Voice: Dora, as English"
        );
        assert_eq!(titled("ef_dora", ReadingLanguage::Voice), "Voice: Dora");
        assert_eq!(titled("bf_emma", ReadingLanguage::English), "Voice: Emma");
        assert_eq!(
            titled("ef_dora(70)+bf_emma(30)", ReadingLanguage::English),
            "Voice: Blend, as English"
        );
        assert_eq!(
            titled("bf_emma(70)+ef_dora(30)", ReadingLanguage::English),
            "Voice: Blend"
        );
        assert_eq!(
            titled("ef_dora(70)+bf_emma(30)", ReadingLanguage::Voice),
            "Voice: Blend"
        );
    }

    #[test]
    fn a_click_rebuilds_the_menu_even_when_nothing_it_shows_changed() {
        let state = TrayState::new();
        let mut inner = state.lock();
        let shown = desired(
            AppTheme::Dark,
            TrayIconState::Idle,
            MenuInputs {
                voice: Some(menu(
                    "bf_emma",
                    ReadingLanguage::Voice,
                    &["bf_emma", "bm_lewis"],
                )),
                ..inputs(false)
            },
        );
        inner.applied_icon = Some(shown.icon_path);
        inner.applied_menu = Some(shown.menu.clone());
        // Re-choosing Emma changes no setting, so the menu built after it is
        // the one shown; only the forgotten menu makes the apply rebuild it,
        // putting back the tick the click took away.
        assert_eq!(stale(&inner, &shown), (false, false));
        forget_applied_menu(&mut inner);
        assert_eq!(stale(&inner, &shown), (false, true));
    }

    #[test]
    fn a_blend_is_one_line_and_ticks_no_voice() {
        let menu = menu(
            "bm_lewis(70)+bm_george(30)",
            ReadingLanguage::Voice,
            &["bm_lewis", "bm_george"],
        );
        assert_eq!(menu.blend.as_deref(), Some("Blend: Lewis 70% + George 30%"));
        assert!(menu
            .languages
            .iter()
            .flat_map(|group| &group.voices)
            .all(|voice| !voice.ticked));
        // A voice that is not installed ticks nothing either.
        let menu = self::menu("bf_alice", ReadingLanguage::Voice, &["bm_lewis"]);
        assert_eq!(
            listed(&menu),
            [("British English".to_string(), vec!["Lewis".to_string()])]
        );
    }

    /// Shared with `src/lib/utils/voiceName.test.ts`, so the tray and
    /// Settings word a blend alike.
    const BLEND_LABELS: &str = include_str!("tts/fixtures/blend-labels.tsv");

    #[test]
    fn a_blend_reads_as_settings_words_it() {
        let every_voice: Vec<String> = catalog::all(std::path::Path::new("/models"))
            .into_iter()
            .filter(|file| file.kind == ModelFileKind::Voice)
            .map(|file| file.id)
            .collect();
        for line in BLEND_LABELS.lines().filter(|line| !line.starts_with('#')) {
            let [spec, shares, voices] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("a row needs three columns: {line}");
            };
            let sent: Vec<String> = VoiceSpec::parse(spec)
                .unwrap()
                .shares()
                .map(|(id, share)| {
                    let json = serde_json::to_string(&share).unwrap();
                    // As `blend_percents` reads a share.
                    assert_eq!(
                        json.parse::<f64>(),
                        share.to_string().parse::<f64>(),
                        "{spec}"
                    );
                    format!("{id} {json}")
                })
                .collect();
            assert_eq!(
                sent.join(", "),
                shares,
                "{spec}: what the backend sends Settings"
            );
            let menu = voice_menu(
                &local(spec, ReadingLanguage::Voice),
                &every_voice,
                &english(),
            )
            .unwrap();
            assert_eq!(menu.blend, Some(format!("Blend: {voices}")), "{spec}");
        }
    }

    #[test]
    fn read_as_english_is_greyed_for_an_english_voice() {
        let ids = ["bf_emma", "ef_dora", "pf_dora"];
        for (voice, enabled) in [
            ("bf_emma", false),
            ("af_alloy", false),
            ("my_voice", false),
            ("ef_dora", true),
            ("ef_dora+bf_emma", true),
            ("bf_emma+ef_dora", false),
        ] {
            for language in [ReadingLanguage::Voice, ReadingLanguage::English] {
                let tick = menu(voice, language, &ids).read_as_english;
                assert_eq!(tick.label, "Read as English");
                assert_eq!(tick.enabled, enabled, "{voice}");
                assert_eq!(tick.ticked, language == ReadingLanguage::English, "{voice}");
            }
        }
    }

    #[test]
    fn three_languages_get_a_submenu_each() {
        let nested = |ids: &[&str]| menu("bf_emma", ReadingLanguage::Voice, ids).nested();
        assert!(!nested(&["bf_emma", "bm_lewis"]), "one heading");
        assert!(!nested(&["bf_emma", "af_alloy"]), "two headings");
        // British and American English are separate headings, and so is Other.
        assert!(
            nested(&["bf_emma", "af_alloy", "ef_dora"]),
            "three headings"
        );
        assert!(nested(&["bf_emma", "af_alloy", "my_voice"]), "Other counts");
        // However many voices there are.
        let every_voice: Vec<String> = catalog::all(std::path::Path::new("/models"))
            .into_iter()
            .filter(|file| file.kind == ModelFileKind::Voice)
            .map(|file| file.id)
            .collect();
        let english: Vec<&str> = every_voice
            .iter()
            .map(String::as_str)
            .filter(|id| id.starts_with('a') || id.starts_with('b'))
            .collect();
        assert_eq!(english.len(), 28);
        assert!(!nested(&english), "28 voices in two languages");
        let all: Vec<&str> = every_voice.iter().map(String::as_str).collect();
        let menu = menu("ef_dora", ReadingLanguage::Voice, &all);
        assert!(menu.nested());
        assert_eq!(menu.languages.len(), 9);
        // The voice in use is ticked inside its language's submenu.
        let ticked: Vec<(String, String)> = listed(&menu)
            .into_iter()
            .flat_map(|(heading, voices)| {
                voices
                    .into_iter()
                    .map(move |voice| (heading.clone(), voice))
            })
            .filter(|(_, voice)| voice.ends_with('✓'))
            .collect();
        assert_eq!(ticked, [("Spanish".to_string(), "Dora ✓".to_string())]);
    }

    #[test]
    fn a_click_changes_only_what_differs_from_the_settings() {
        let settings = local("bf_emma", ReadingLanguage::Voice);
        // The voice in use: nothing to write; the rebuilt menu ticks it again.
        assert_eq!(voice_change("voice:bf_emma", &settings), None);
        assert!(
            listed(&menu("bf_emma", ReadingLanguage::Voice, &["bf_emma"]))[0].1[0].ends_with('✓')
        );
        assert_eq!(
            voice_change("voice:bm_lewis", &settings),
            Some(VoiceChange::Voice("bm_lewis".into()))
        );
        assert_eq!(
            voice_change("read_as_english", &settings),
            Some(VoiceChange::Language("en"))
        );
        assert_eq!(
            voice_change(
                "read_as_english",
                &local("ef_dora", ReadingLanguage::English)
            ),
            Some(VoiceChange::Language("voice"))
        );
        for id in [
            "voice_blend",
            "voice_heading:0",
            "voice",
            "settings",
            "voices:bf_emma",
        ] {
            assert_eq!(voice_change(id, &settings), None, "{id}");
        }
        // The codes are the ones the setting stores and its command takes.
        for (code, language) in [
            ("en", ReadingLanguage::English),
            ("voice", ReadingLanguage::Voice),
        ] {
            assert_eq!(
                serde_json::from_value::<ReadingLanguage>(code.into()).unwrap(),
                language
            );
        }
    }

    /// The idle icon and the ids of the lines under the version.
    fn shown(secure_input: bool, notice: &Notice) -> (&'static str, Vec<&'static str>) {
        let menu = MenuInputs {
            secure_input,
            cannot_read: notice.is_full(),
            ..inputs(false)
        };
        let lines = warning_lines(&menu, &get_tray_translations(Some("en".into())));
        (
            desired(AppTheme::Dark, TrayIconState::Idle, menu).icon_path,
            lines.into_iter().map(|(id, _)| id).collect(),
        )
    }

    #[test]
    fn the_badge_stays_until_both_secure_input_and_the_notice_are_gone() {
        #[derive(Clone, Copy, Debug)]
        enum Step {
            SecureInputOn,
            SecureInputOff,
            NoticeKept,
            NoticeCleared,
        }
        use Step::*;
        // Every order in which each comes on before it goes off.
        let orders = [
            [SecureInputOn, SecureInputOff, NoticeKept, NoticeCleared],
            [SecureInputOn, NoticeKept, SecureInputOff, NoticeCleared],
            [SecureInputOn, NoticeKept, NoticeCleared, SecureInputOff],
            [NoticeKept, SecureInputOn, SecureInputOff, NoticeCleared],
            [NoticeKept, SecureInputOn, NoticeCleared, SecureInputOff],
            [NoticeKept, NoticeCleared, SecureInputOn, SecureInputOff],
        ];
        let failure = OverlayView::Error {
            message: "Could not reach the server".into(),
        };
        for order in orders {
            let notice = Notice::default();
            let mut secure_input = false;
            for step in order {
                match step {
                    SecureInputOn => secure_input = true,
                    SecureInputOff => secure_input = false,
                    NoticeKept => assert!(notice.keep(&failure)),
                    NoticeCleared => assert!(notice.clear()),
                }
                let (icon, lines) = shown(secure_input, &notice);
                let mut expected = Vec::new();
                if secure_input {
                    expected.push("secure_input_warning");
                }
                if notice.is_full() {
                    expected.push("cannot_read");
                }
                let badge = secure_input || notice.is_full();
                assert_eq!(
                    icon,
                    if badge {
                        "resources/tray_idle_warning.png"
                    } else {
                        "resources/tray_idle.png"
                    },
                    "{order:?} after {step:?}"
                );
                assert_eq!(lines, expected, "{order:?} after {step:?}");
            }
        }
    }

    #[test]
    fn the_secure_input_line_comes_first_as_in_settings() {
        let menu = MenuInputs {
            secure_input: true,
            cannot_read: true,
            ..inputs(false)
        };
        let lines = warning_lines(&menu, &get_tray_translations(Some("en".into())));
        assert_eq!(
            lines,
            [
                (
                    "secure_input_warning",
                    "⚠ Shortcuts blocked by Secure Input".to_string()
                ),
                ("cannot_read", "⚠ Mouthy can't read right now".to_string()),
            ]
        );
    }

    #[test]
    fn every_locale_has_the_cannot_read_line() {
        let menu = MenuInputs {
            cannot_read: true,
            ..inputs(false)
        };
        for (locale, strings) in TRANSLATIONS.iter() {
            // build.rs writes "" for a key a locale lacks.
            assert!(!strings.cannot_read.is_empty(), "{locale}");
            assert_eq!(
                warning_lines(&menu, strings),
                [("cannot_read", strings.cannot_read.clone())],
                "{locale}"
            );
        }
    }

    #[test]
    fn speaking_keeps_its_icon_over_a_notice() {
        let menu = MenuInputs {
            cannot_read: true,
            ..inputs(true)
        };
        assert_eq!(
            desired(AppTheme::Light, TrayIconState::Speaking, menu).icon_path,
            "resources/tray_speaking_dark.png"
        );
    }

    #[test]
    fn tray_icon_resolution_failure_is_returned_instead_of_panicking() {
        assert!(load_tray_icon(Err(tauri::Error::UnknownPath)).is_err());
    }

    #[test]
    fn tray_icon_returns_err_when_file_does_not_exist() {
        let dir = tempfile::tempdir().expect("failed to create tempdir");
        let missing = dir.path().join("does_not_exist.png");
        assert!(load_tray_icon(Ok(missing)).is_err());
    }

    #[test]
    fn idle_and_busy_menus_differ() {
        // The Stop item is enabled only while speaking.
        assert!(!TrayIconState::Idle.is_busy());
        assert!(TrayIconState::Speaking.is_busy());
        assert_ne!(
            inputs(TrayIconState::Idle.is_busy()),
            inputs(TrayIconState::Speaking.is_busy())
        );
    }

    #[test]
    fn speaking_icon_keeps_priority_over_the_warning_badge() {
        assert_eq!(
            get_icon_path(AppTheme::Dark, TrayIconState::Speaking, true),
            "resources/tray_speaking.png"
        );
        assert_eq!(
            get_icon_path(AppTheme::Light, TrayIconState::Idle, true),
            "resources/tray_idle_warning_dark.png"
        );
    }

    #[test]
    fn every_tray_icon_is_a_resource() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for theme in [AppTheme::Dark, AppTheme::Light] {
            for state in [TrayIconState::Idle, TrayIconState::Speaking] {
                for warning in [false, true] {
                    let path = get_icon_path(theme.clone(), state, warning);
                    assert!(path.starts_with("resources/"), "{path}");
                    assert!(
                        load_tray_icon(Ok(manifest_dir.join(path))).is_ok(),
                        "{path}"
                    );
                }
            }
        }
    }

    /// The Linux tray's choice for a desktop and Plasma config files.
    fn linux_icon(desktop: &str, files: &[(&str, &str)], state: TrayIconState) -> &'static str {
        let read = |name: &str| {
            files
                .iter()
                .find(|(file, _)| *file == name)
                .map(|(_, text)| text.to_string())
        };
        let theme = plasma_panel_theme(desktop, read).unwrap_or(AppTheme::Dark);
        get_icon_path(theme, state, false)
    }

    const BREEZE_DARK_COLOURS: &str =
        "[General]\nColorScheme=BreezeDark\n\n[Colors:Window]\nBackgroundAlternate=42,46,50\nBackgroundNormal=32,35,38\n";
    const BREEZE_LIGHT_COLOURS: &str =
        "[Colors:View]\nBackgroundNormal=20,20,20\n\n[Colors:Window]\nBackgroundNormal=239,240,241\nForegroundNormal=35,38,41\n";

    #[test]
    fn linux_tray_is_white_unless_the_plasma_panel_is_light() {
        use TrayIconState::{Idle, Speaking};
        let light = [("kdeglobals", BREEZE_LIGHT_COLOURS)];
        // Off Plasma nothing is read: GNOME's top bar is dark, others unknown.
        assert_eq!(linux_icon("GNOME", &light, Idle), "resources/tray_idle.png");
        assert_eq!(linux_icon("", &light, Idle), "resources/tray_idle.png");
        // Breeze's default style follows the colour scheme.
        assert_eq!(
            linux_icon("KDE", &light, Idle),
            "resources/tray_idle_dark.png"
        );
        assert_eq!(
            linux_icon("KDE", &light, Speaking),
            "resources/tray_speaking_dark.png"
        );
        assert_eq!(
            linux_icon("KDE", &[("kdeglobals", BREEZE_DARK_COLOURS)], Speaking),
            "resources/tray_speaking.png"
        );
        assert_eq!(
            linux_icon(
                "ubuntu:kde",
                &[
                    ("plasmarc", "[Theme]\nname=default\n"),
                    ("kdeglobals", BREEZE_LIGHT_COLOURS)
                ],
                Idle
            ),
            "resources/tray_idle_dark.png"
        );
        // A named style decides, whatever the colours.
        assert_eq!(
            linux_icon(
                "KDE",
                &[
                    ("plasmarc", "[Theme]\nname=breeze-dark\n"),
                    ("kdeglobals", BREEZE_LIGHT_COLOURS)
                ],
                Idle
            ),
            "resources/tray_idle.png"
        );
        assert_eq!(
            linux_icon("KDE", &[("plasmarc", "[Theme]\nname=Breeze-Light\n")], Idle),
            "resources/tray_idle_dark.png"
        );
        // Anything unknown is white.
        for files in [
            &[][..],
            &[
                ("plasmarc", "[Theme]\nname=Sweet\n"),
                ("kdeglobals", BREEZE_LIGHT_COLOURS),
            ][..],
            &[(
                "kdeglobals",
                "[Colors:View]\nBackgroundNormal=239,240,241\n",
            )][..],
            &[("kdeglobals", "[Colors:Window]\nBackgroundNormal=#efeff1\n")][..],
            &[(
                "kdeglobals",
                "[Colors:Window]\nBackgroundNormal=999999999,0,0\n",
            )][..],
            // Dark panels with light app colours.
            &[
                ("plasmarc", "[Theme]\nname=Twilight\n"),
                ("kdeglobals", BREEZE_LIGHT_COLOURS),
            ][..],
            &[
                ("plasmarc", "[Theme]\nname=breeze-twilight\n"),
                ("kdeglobals", BREEZE_LIGHT_COLOURS),
            ][..],
            &[
                ("plasmarc", "[Theme]\nname=Moonlight\n"),
                ("kdeglobals", BREEZE_LIGHT_COLOURS),
            ][..],
        ] {
            assert_eq!(linux_icon("KDE", files, Idle), "resources/tray_idle.png");
        }
    }
}
