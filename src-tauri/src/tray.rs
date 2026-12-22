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

use crate::settings;
use crate::tray_i18n::{get_tray_translations, TrayStrings};
use log::{debug, error, info, trace, warn};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIcon;
use tauri::{AppHandle, Manager, Theme};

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
    /// A read failed and its notice is still up.
    read_failed: bool,
    locale: String,
}

impl MenuInputs {
    /// One badge stands for every line under the version, so it goes only
    /// when the last of them does.
    fn badge(&self) -> bool {
        self.secure_input || self.read_failed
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
/// blocked (macOS Secure Input) or a failed read's notice is up; the speaking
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
    let (seq, icon_state) = {
        let mut inner = state.lock();
        update(&mut inner);
        inner.next_seq += 1;
        (inner.next_seq, inner.icon_state)
    };

    // Tray not built yet (early secure-input monitor callbacks). The intent
    // is kept and picked up by the first sync after the tray exists.
    if app.try_state::<TrayIcon>().is_none() {
        return;
    }

    let desired = compute_desired(app, icon_state);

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

fn compute_desired(app: &AppHandle, icon_state: TrayIconState) -> TrayDesired {
    let settings = settings::get_settings(app);
    desired(
        get_current_theme(app),
        icon_state,
        MenuInputs {
            busy: icon_state.is_busy(),
            secure_input: crate::secure_input::tray_warning_active(app),
            read_failed: crate::overlay::has_notice(app),
            locale: settings.app_language,
        },
    )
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
        let icon_changed = inner.applied_icon != Some(desired.icon_path);
        let menu_changed = inner.applied_menu.as_ref() != Some(&desired.menu);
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
/// failed read. A locale that lacks a key gets the English string rather than
/// a blank item (build.rs emits "" for missing keys).
fn warning_lines(inputs: &MenuInputs, strings: &TrayStrings) -> Vec<(&'static str, String)> {
    let english = get_tray_translations(Some("en".to_string()));
    let label = |own: &str, english: &str| if own.is_empty() { english } else { own }.to_string();
    let mut lines = Vec::new();
    if inputs.secure_input {
        lines.push((
            "secure_input_warning",
            label(&strings.secure_input_warning, &english.secure_input_warning),
        ));
    }
    if inputs.read_failed {
        lines.push((
            "read_failed",
            label(&strings.read_failed, &english.read_failed),
        ));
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

    // Create common menu items
    let version_label = version_label();
    let version_i = MenuItem::with_id(app, "version", &version_label, false, None::<&str>)?;
    let settings_i = MenuItem::with_id(
        app,
        "settings",
        &strings.settings,
        true,
        settings_accelerator,
    )?;
    let quit_i = MenuItem::with_id(app, "quit", &strings.quit, true, quit_accelerator)?;
    let separator = || PredefinedMenuItem::separator(app);

    let speak_i = MenuItem::with_id(
        app,
        "speak_selection",
        &strings.speak_selection,
        true,
        None::<&str>,
    )?;
    let stop_i = MenuItem::with_id(app, "stop", &strings.stop, inputs.busy, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &version_i,
            &separator()?,
            &speak_i,
            &stop_i,
            &separator()?,
            &settings_i,
            &separator()?,
            &quit_i,
        ],
    )?;

    // The menu starts with [version, separator, ...]; slot the warnings in
    // right below the version line so they're the first actionable thing seen.
    let mut tooltip = version_label;
    let lines = warning_lines(inputs, &strings);
    for (at, (id, label)) in lines.iter().enumerate() {
        let item = MenuItem::with_id(app, *id, label, true, None::<&str>)?;
        menu.insert(&item, 2 + at)?;
        tooltip = format!("{tooltip} — {label}");
    }
    if !lines.is_empty() {
        menu.insert(&separator()?, 2 + lines.len())?;
    }

    Ok((menu, tooltip))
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
        desired, get_icon_path, load_tray_icon, plasma_panel_theme, warning_lines, AppTheme,
        MenuInputs, TrayIconState,
    };
    use crate::overlay::{Notice, OverlayView};
    use crate::tray_i18n::{get_tray_translations, TRANSLATIONS};

    fn inputs(busy: bool) -> MenuInputs {
        MenuInputs {
            busy,
            secure_input: false,
            read_failed: false,
            locale: "en".to_string(),
        }
    }

    /// The idle icon and the ids of the lines under the version.
    fn shown(secure_input: bool, notice: &Notice) -> (&'static str, Vec<&'static str>) {
        let menu = MenuInputs {
            secure_input,
            read_failed: notice.is_full(),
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
                    expected.push("read_failed");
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
            read_failed: true,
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
                ("read_failed", "⚠ The last read failed".to_string()),
            ]
        );
    }

    #[test]
    fn every_locale_names_a_failed_read_in_the_tray() {
        let menu = MenuInputs {
            read_failed: true,
            ..inputs(false)
        };
        for (locale, strings) in TRANSLATIONS.iter() {
            // build.rs writes "" for a key a locale lacks.
            assert!(!strings.read_failed.is_empty(), "{locale}");
            assert_eq!(
                warning_lines(&menu, strings),
                [("read_failed", strings.read_failed.clone())],
                "{locale}"
            );
        }
    }

    #[test]
    fn speaking_keeps_its_icon_over_a_notice() {
        let menu = MenuInputs {
            read_failed: true,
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
