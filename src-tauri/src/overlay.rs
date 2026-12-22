use crate::input;
use crate::settings;
use crate::settings::{OverlayPosition, OverlayStyle};
use crate::tray;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

#[cfg(not(target_os = "macos"))]
use log::debug;

#[cfg(not(target_os = "macos"))]
use tauri::WebviewWindowBuilder;

#[cfg(target_os = "macos")]
use tauri::WebviewUrl;

#[cfg(target_os = "macos")]
use tauri_nspanel::{tauri_panel, CollectionBehavior, PanelBuilder, PanelLevel, StyleMask};

#[cfg(target_os = "linux")]
use crate::utils;

#[cfg(target_os = "linux")]
use gtk_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

#[cfg(target_os = "macos")]
tauri_panel! {
    panel!(OverlayPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

const OVERLAY_LABEL: &str = "overlay";
const OVERLAY_TITLE: &str = "Mouthy Overlay";

// Native overlay window sizes (logical points), chosen at each show and never
// changed while shown. The pill must fit every card in SpeakingOverlay.css
// but the read-along panel's: the largest is the error card's two-line
// message, Open Settings button and close button.
//
// On Windows the size is additionally multiplied by the accessibility text
// scale (see windows_text_scale_factor), which WebView2 applies as a zoom.
const OVERLAY_WIDTH: f64 = 360.0;
const OVERLAY_HEIGHT: f64 = 60.0;
/// The read-along panel: a header row and four lines of text.
const PANEL_WIDTH: f64 = 400.0;
const PANEL_HEIGHT: f64 = 120.0;

/// Whether `view` shows in the read-along panel rather than the pill: speech
/// and failures do; quick notices keep the pill in every style.
fn uses_panel(style: OverlayStyle, view: &OverlayView) -> bool {
    style == OverlayStyle::ReadAlong
        && matches!(
            view,
            OverlayView::Speaking | OverlayView::Error { .. } | OverlayView::ModelMissing
        )
}

fn window_size(panel: bool) -> (f64, f64) {
    if panel {
        (PANEL_WIDTH, PANEL_HEIGHT)
    } else {
        (OVERLAY_WIDTH, OVERLAY_HEIGHT)
    }
}

/// Whether the window was last sized for the panel. Set on the main thread,
/// with shows.
static PANEL_SHOWN: AtomicBool = AtomicBool::new(false);

/// The `show-overlay` payload.
#[derive(Clone, Debug, Serialize, Type)]
pub struct ShownOverlay {
    pub view: OverlayView,
    /// In the read-along panel, which the window is sized for.
    pub panel: bool,
}

/// What the overlay window shows, and at which size.
#[derive(Clone, Debug, PartialEq)]
struct OnScreen {
    view: OverlayView,
    panel: bool,
}

/// Set and read on the main thread, with shows and hides.
static ON_SCREEN: Mutex<Option<OnScreen>> = Mutex::new(None);

fn on_screen() -> MutexGuard<'static, Option<OnScreen>> {
    ON_SCREEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the piece being spoken may be sent: only to the read-along panel
/// while it shows speech, never to a pill, a failure or a hidden window.
fn takes_progress(on_screen: Option<&OnScreen>) -> bool {
    on_screen.is_some_and(|shown| shown.panel && shown.view == OverlayView::Speaking)
}

/// What the overlay window does next.
#[derive(Debug, PartialEq)]
enum Next {
    Show { panel: bool },
    Hide,
    Stay,
}

/// On a show of `view` with the overlay set to `style`: shown at the size the
/// style gives it, or, with the style None, hidden if anything is still on
/// screen (shown before the style changed).
fn next_for_show(style: OverlayStyle, view: &OverlayView, on_screen: bool) -> Next {
    match style {
        OverlayStyle::None if on_screen => Next::Hide,
        OverlayStyle::None => Next::Stay,
        _ => Next::Show {
            panel: uses_panel(style, view),
        },
    }
}

/// On a change to `style`: what is on screen is hidden (None), or shown again
/// at the size the new style gives it.
fn next_for_style(style: OverlayStyle, on_screen: Option<&OnScreen>) -> Next {
    let Some(shown) = on_screen else {
        return Next::Stay;
    };
    if style == OverlayStyle::None {
        return Next::Hide;
    }
    let panel = uses_panel(style, &shown.view);
    if panel == shown.panel {
        Next::Stay
    } else {
        Next::Show { panel }
    }
}

/// Follows a change of the overlay style at once, even mid-read: so a panel
/// never lingers once the overlay is off, and no text reaches a pill.
pub fn restyle(app_handle: &AppHandle) {
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        let style = settings::get_settings(&handle).overlay_style;
        let shown = on_screen().clone();
        match (next_for_style(style, shown.as_ref()), shown) {
            (Next::Show { panel }, Some(shown)) => {
                show_overlay_state_on_main(&handle, shown.view, panel)
            }
            (Next::Hide, _) => hide_overlay(&handle),
            _ => {}
        }
    });
}

/// Sends the read-along panel the piece being spoken: to the overlay window
/// only, and only while the panel shows speech. Call on the main thread.
pub fn show_progress(app: &AppHandle, progress: &crate::actions::SpeechProgress) {
    if !takes_progress(on_screen().as_ref()) {
        return;
    }
    if let Err(e) = app.emit_to(OVERLAY_LABEL, "speech-progress", progress) {
        log::warn!("Failed to send the overlay the piece being spoken: {e}");
    }
}

#[cfg(target_os = "macos")]
const OVERLAY_TOP_OFFSET: f64 = 46.0;
#[cfg(any(target_os = "windows", target_os = "linux"))]
const OVERLAY_TOP_OFFSET: f64 = 4.0;

#[cfg(target_os = "macos")]
const OVERLAY_BOTTOM_OFFSET: f64 = 15.0;

#[cfg(any(target_os = "windows", target_os = "linux"))]
const OVERLAY_BOTTOM_OFFSET: f64 = 40.0;

/// Configures the edge and offset of a GTK layer surface. gtk-layer-shell
/// commits anchor and margin changes itself, including while the surface is
/// mapped, so changing position does not require a manual hide/show cycle.
#[cfg(target_os = "linux")]
fn configure_layer_shell_position(gtk_window: &gtk::ApplicationWindow, position: OverlayPosition) {
    let (edge, opposite_edge, margin) = match position {
        OverlayPosition::Top => (Edge::Top, Edge::Bottom, OVERLAY_TOP_OFFSET),
        OverlayPosition::Bottom => (Edge::Bottom, Edge::Top, OVERLAY_BOTTOM_OFFSET),
        // The compositor centres a surface on any axis with no edge anchored.
        OverlayPosition::Center => {
            for edge in [Edge::Top, Edge::Bottom] {
                gtk_window.set_anchor(edge, false);
                gtk_window.set_layer_shell_margin(edge, 0);
            }
            return;
        }
    };

    gtk_window.set_anchor(edge, true);
    gtk_window.set_anchor(opposite_edge, false);
    gtk_window.set_layer_shell_margin(edge, margin.round() as i32);
    gtk_window.set_layer_shell_margin(opposite_edge, 0);
}

/// Configures a GTK layer surface before it is shown.
///
/// Tauri's normal `set_size` path calls `gtk_window_resize`, but layer surfaces
/// derive their dimensions from GTK's size request. gtk-layer-shell documents
/// the `set_size_request` + `resize(1, 1)` sequence for forcing a new size.
#[cfg(target_os = "linux")]
fn configure_layer_shell_surface(
    gtk_window: &gtk::ApplicationWindow,
    position: OverlayPosition,
    width: f64,
    height: f64,
) {
    configure_layer_shell_position(gtk_window, position);
    request_gtk_size(gtk_window, width, height);
}

/// Sizes a GTK window from its size request, as a layer surface and a window
/// that is not resizable take their size.
#[cfg(target_os = "linux")]
fn request_gtk_size(gtk_window: &gtk::ApplicationWindow, width: f64, height: f64) {
    use gtk::prelude::{GtkWindowExt, WidgetExt};

    gtk_window.set_size_request(
        width.round().max(1.0) as i32,
        height.round().max(1.0) as i32,
    );
    gtk_window.resize(1, 1);
}

/// Initializes GTK layer shell for Linux overlay window
/// Returns true if layer shell was successfully initialized, false otherwise
#[cfg(target_os = "linux")]
fn init_gtk_layer_shell(overlay_window: &tauri::webview::WebviewWindow) -> bool {
    if utils::env_flag_enabled("MOUTHY_NO_GTK_LAYER_SHELL") {
        debug!("Skipping GTK layer shell init (MOUTHY_NO_GTK_LAYER_SHELL is enabled)");
        return false;
    }

    if !gtk_layer_shell::is_supported() {
        return false;
    }

    // Try to get the GTK window from the Tauri webview
    if let Ok(gtk_window) = overlay_window.gtk_window() {
        gtk_window.init_layer_shell();
        gtk_window.set_layer(Layer::Overlay);
        gtk_window.set_keyboard_mode(KeyboardMode::None);
        gtk_window.set_exclusive_zone(0);

        let overlay_position = settings::get_settings(overlay_window.app_handle()).overlay_position;
        configure_layer_shell_surface(&gtk_window, overlay_position, OVERLAY_WIDTH, OVERLAY_HEIGHT);

        let initialized = gtk_window.is_layer_window();
        LAYER_SHELL_ACTIVE.store(initialized, Ordering::SeqCst);
        return initialized;
    }
    false
}

/// Stops the window manager focusing the fallback overlay when it shows, which
/// would take the keyboard from the app being typed in. `.focusable(false)`
/// only clears the X11 input hint; GTK still offers `WM_TAKE_FOCUS`, so KWin
/// and Mutter focus the window anyway. Both hints are read at map, so set them
/// before the first show. GDK's Wayland backend ignores both: there the
/// compositor decides.
#[cfg(target_os = "linux")]
fn refuse_focus_on_map(overlay_window: &tauri::webview::WebviewWindow) {
    use gtk::prelude::GtkWindowExt;

    match overlay_window.gtk_window() {
        Ok(gtk_window) => {
            // Maps with _NET_WM_USER_TIME 0, which asks not to be focused.
            gtk_window.set_focus_on_map(false);
            // A notification is never focused on map, even once a click on
            // its buttons has given the window a newer user time.
            gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Notification);
        }
        Err(error) => log::error!("Failed to access GTK overlay window: {error}"),
    }
}

/// Forces a window to be topmost using Win32 API (Windows only)
/// This is more reliable than Tauri's set_always_on_top which can be overridden
#[cfg(target_os = "windows")]
fn force_overlay_topmost(overlay_window: &tauri::webview::WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    };

    // Clone because run_on_main_thread takes 'static
    let overlay_clone = overlay_window.clone();

    // Make sure the Win32 call happens on the UI thread
    let _ = overlay_clone.clone().run_on_main_thread(move || {
        if let Ok(hwnd) = overlay_clone.hwnd() {
            unsafe {
                // Force Z-order: make this window topmost without changing size/pos or stealing focus
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    });
}

fn get_monitor_with_cursor(app_handle: &AppHandle) -> Option<tauri::Monitor> {
    if let Some(mouse_location) = input::get_cursor_position(app_handle) {
        if let Ok(monitors) = app_handle.available_monitors() {
            for monitor in monitors {
                // On Windows both the cursor (enigo -> GetCursorPos) and the
                // monitor bounds are physical pixels, so compare them directly.
                #[cfg(target_os = "windows")]
                if is_mouse_within_monitor(mouse_location, monitor.position(), monitor.size()) {
                    return Some(monitor);
                }

                // macOS/Linux: enigo returns logical coords, so scale the bounds down.
                #[cfg(not(target_os = "windows"))]
                {
                    let scale = monitor.scale_factor();
                    let pos = PhysicalPosition::new(
                        (monitor.position().x as f64 / scale) as i32,
                        (monitor.position().y as f64 / scale) as i32,
                    );
                    let size = PhysicalSize::new(
                        (monitor.size().width as f64 / scale) as u32,
                        (monitor.size().height as f64 / scale) as u32,
                    );
                    if is_mouse_within_monitor(mouse_location, &pos, &size) {
                        return Some(monitor);
                    }
                }
            }
        }
    }

    app_handle.primary_monitor().ok().flatten()
}

fn is_mouse_within_monitor(
    mouse_pos: (i32, i32),
    monitor_pos: &PhysicalPosition<i32>,
    monitor_size: &PhysicalSize<u32>,
) -> bool {
    let (mouse_x, mouse_y) = mouse_pos;
    let PhysicalPosition {
        x: monitor_x,
        y: monitor_y,
    } = *monitor_pos;
    let PhysicalSize {
        width: monitor_width,
        height: monitor_height,
    } = *monitor_size;

    mouse_x >= monitor_x
        && mouse_x < (monitor_x + monitor_width as i32)
        && mouse_y >= monitor_y
        && mouse_y < (monitor_y + monitor_height as i32)
}

/// Returns overlay position in logical coordinates (points on macOS).
///
/// The Bottom anchor uses the macOS work area (visibleFrame) so the overlay
/// tracks the Dock — above it when shown, at the screen edge when hidden.
/// This relies on tauri 2.11's work_area.position.y fix (#14655), the same
/// bug that led PR #969 to abandon work_area for full monitor bounds. Top and
/// the other platforms keep full monitor bounds plus the fixed offsets
/// (work_area is unreliable on Wayland; Windows' offset clears the taskbar);
/// Center is the monitor's midpoint.
///
/// We must use LogicalPosition (not PhysicalPosition) because Tauri/tao
/// converts PhysicalPosition using the scale factor of the monitor the window
/// is *currently* on, which is wrong when moving cross-monitor. Windows uses
/// `place_windows_overlay` instead (no single logical space across mixed DPI).
fn calculate_overlay_position(
    app_handle: &AppHandle,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    let monitor = get_monitor_with_cursor(app_handle)?;
    let scale = monitor.scale_factor();
    let monitor_x = monitor.position().x as f64 / scale;
    let monitor_y = monitor.position().y as f64 / scale;
    let monitor_width = monitor.size().width as f64 / scale;

    let settings = settings::get_settings(app_handle);

    let x = monitor_x + (monitor_width - width) / 2.0;
    let y = match settings.overlay_position {
        OverlayPosition::Top => monitor_y + OVERLAY_TOP_OFFSET,
        OverlayPosition::Center => {
            let monitor_height = monitor.size().height as f64 / scale;
            monitor_y + (monitor_height - height) / 2.0
        }
        OverlayPosition::Bottom => {
            // work_area.position shares monitor.position's global coordinate
            // space, so no monitor offset is added.
            #[cfg(target_os = "macos")]
            let bottom = {
                let wa = monitor.work_area();
                (wa.position.y as f64 + wa.size.height as f64) / scale
            };
            #[cfg(not(target_os = "macos"))]
            let bottom = monitor_y + monitor.size().height as f64 / scale;

            bottom - height - OVERLAY_BOTTOM_OFFSET
        }
    };

    Some((x, y))
}

/// Windows accessibility text size (Settings > Accessibility > Text size), a
/// separate axis from display scaling that WebView2 applies as a document zoom.
#[cfg(target_os = "windows")]
fn windows_text_scale_factor() -> f64 {
    // Absent until the user moves the slider off 100%; stored as a percentage.
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Accessibility")
        .and_then(|key| key.get_value::<u32, _>("TextScaleFactor"))
        .map(|percent| (percent as f64 / 100.0).clamp(1.0, 2.25))
        .unwrap_or(1.0)
}

/// Overlay rectangle in the destination monitor's physical pixels, so nothing
/// is converted through the window's previous-monitor DPI.
#[cfg(target_os = "windows")]
fn windows_overlay_bounds(
    monitor_position: PhysicalPosition<i32>,
    monitor_size: PhysicalSize<u32>,
    scale: f64,
    text_scale: f64,
    logical_width: f64,
    logical_height: f64,
    overlay_position: OverlayPosition,
) -> (i32, i32, i32, i32) {
    // Grow the window with the text scale; offsets follow DPI alone, so the
    // edge Top or Bottom is placed from stays put as the text grows.
    let content_scale = scale * text_scale;
    let width = (logical_width * content_scale).round().max(1.0) as i32;
    let height = (logical_height * content_scale).round().max(1.0) as i32;
    let x = (monitor_position.x as f64 + (monitor_size.width as f64 - width as f64) / 2.0).round()
        as i32;
    let y = match overlay_position {
        OverlayPosition::Top => {
            (monitor_position.y as f64 + OVERLAY_TOP_OFFSET * scale).round() as i32
        }
        OverlayPosition::Center => (monitor_position.y as f64
            + (monitor_size.height as f64 - height as f64) / 2.0)
            .round() as i32,
        OverlayPosition::Bottom => (monitor_position.y as f64 + monitor_size.height as f64
            - height as f64
            - OVERLAY_BOTTOM_OFFSET * scale)
            .round() as i32,
    };

    (x, y, width, height)
}

/// Moves and sizes the overlay in one native SetWindowPos, bypassing tao's
/// current-DPI logical conversion that mislands cross-monitor moves.
#[cfg(target_os = "windows")]
fn place_windows_overlay(
    app_handle: &AppHandle,
    overlay_window: &tauri::webview::WebviewWindow,
    logical_width: f64,
    logical_height: f64,
) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};

    let monitor = get_monitor_with_cursor(app_handle)
        .ok_or_else(|| "failed to determine the monitor containing the cursor".to_string())?;
    let text_scale = windows_text_scale_factor();
    let (x, y, width, height) = windows_overlay_bounds(
        *monitor.position(),
        *monitor.size(),
        monitor.scale_factor(),
        text_scale,
        logical_width,
        logical_height,
        settings::get_settings(app_handle).overlay_position,
    );
    let hwnd = overlay_window
        .hwnd()
        .map_err(|error| format!("failed to get overlay window handle: {error}"))?;

    unsafe {
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .map_err(|error| format!("failed to set overlay bounds: {error}"))?;
    }

    log::debug!(
        "windows overlay bounds: x={} y={} width={} height={} scale={} text_scale={}",
        x,
        y,
        width,
        height,
        monitor.scale_factor(),
        text_scale
    );
    Ok(())
}

/// Creates the overlay window and keeps it hidden by default
#[cfg(not(target_os = "macos"))]
pub fn create_overlay(app_handle: &AppHandle) {
    // On Linux (Wayland), monitor detection often fails, but we don't need exact coordinates
    // for Layer Shell as we use anchors. On other platforms, we require a monitor.
    #[cfg(not(target_os = "linux"))]
    {
        let position = calculate_overlay_position(app_handle, OVERLAY_WIDTH, OVERLAY_HEIGHT);
        if position.is_none() {
            debug!("Failed to determine overlay position, not creating overlay window");
            return;
        }
    }

    // Position starts unset — update_overlay_position() sets the correct
    // LogicalPosition before the overlay is shown.
    let builder = WebviewWindowBuilder::new(
        app_handle,
        OVERLAY_LABEL,
        tauri::WebviewUrl::App("src/overlay/index.html".into()),
    )
    .title(OVERLAY_TITLE)
    .resizable(false)
    .inner_size(OVERLAY_WIDTH, OVERLAY_HEIGHT)
    .shadow(false)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .accept_first_mouse(true)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .transparent(true)
    .focusable(false)
    .focused(false)
    .visible(false);

    #[allow(unused_variables)]
    match builder.build() {
        Ok(window) => {
            #[cfg(target_os = "linux")]
            {
                // Try to initialize GTK layer shell, ignore errors if compositor doesn't support it
                if init_gtk_layer_shell(&window) {
                    debug!("GTK layer shell initialized for overlay window");
                } else {
                    debug!("GTK layer shell not available, falling back to regular window");
                    refuse_focus_on_map(&window);
                }
            }

            debug!("Overlay window created (hidden)");
        }
        Err(e) => {
            debug!("Failed to create overlay window: {}", e);
        }
    }
}

/// Creates the overlay panel and keeps it hidden by default (macOS)
#[cfg(target_os = "macos")]
pub fn create_overlay(app_handle: &AppHandle) {
    if let Some((x, y)) = calculate_overlay_position(app_handle, OVERLAY_WIDTH, OVERLAY_HEIGHT) {
        // PanelBuilder creates a Tauri window then converts it to NSPanel.
        // The window remains registered, so get_webview_window() still works.
        match PanelBuilder::<_, OverlayPanel>::new(app_handle, OVERLAY_LABEL)
            .url(WebviewUrl::App("src/overlay/index.html".into()))
            .title(OVERLAY_TITLE)
            .position(tauri::Position::Logical(tauri::LogicalPosition { x, y }))
            .level(PanelLevel::Status)
            .size(tauri::Size::Logical(tauri::LogicalSize {
                width: OVERLAY_WIDTH,
                height: OVERLAY_HEIGHT,
            }))
            .has_shadow(false)
            .transparent(true)
            .no_activate(true)
            .corner_radius(0.0)
            .style_mask(StyleMask::empty().borderless().nonactivating_panel())
            .with_window(|w| w.decorations(false).transparent(true).focusable(false))
            .collection_behavior(
                CollectionBehavior::new()
                    .can_join_all_spaces()
                    .full_screen_auxiliary(),
            )
            .build()
        {
            Ok(panel) => {
                prevent_activation(panel.as_panel());
                panel.hide();
            }
            Err(e) => {
                log::error!("Failed to create overlay panel: {}", e);
            }
        }
    }
}

/// AppKit applies a panel's non-activating style only when the window is
/// created with it, and this one becomes a panel afterwards. Without this a
/// click on the overlay activates Mouthy, which brings Settings to the front.
#[cfg(target_os = "macos")]
fn prevent_activation(panel: &tauri_nspanel::NSPanel) {
    let selector = objc2::sel!(_setPreventsActivation:);
    // Private AppKit API: skip it if a macOS release drops it.
    if !objc2::runtime::NSObjectProtocol::respondsToSelector(panel, selector) {
        log::warn!("Overlay clicks will activate Mouthy: no _setPreventsActivation:");
        return;
    }
    unsafe {
        let _: () = objc2::msg_send![panel, _setPreventsActivation: true];
    }
}

/// What the overlay shows, sent as the `show-overlay` payload. A read's
/// failure is also kept as the notice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum OverlayView {
    Speaking,
    NothingSelected,
    /// A file or voice preview with no speakable text.
    NothingToSpeak,
    /// Asked to read the clipboard, but it has no text.
    ClipboardEmpty,
    /// Asked to read the clipboard, but a password manager marked it secret.
    ClipboardSecret,
    Error {
        message: String,
    },
    /// The local backend is selected but its model or voice file is not there.
    ModelMissing,
}

impl OverlayView {
    /// Notices hide themselves; the speaking overlay stays until hidden.
    fn auto_hide(&self) -> Option<Duration> {
        match self {
            OverlayView::Speaking => None,
            OverlayView::NothingSelected
            | OverlayView::NothingToSpeak
            | OverlayView::ClipboardEmpty
            | OverlayView::ClipboardSecret => Some(Duration::from_secs(2)),
            OverlayView::Error { .. } | OverlayView::ModelMissing => Some(Duration::from_secs(6)),
        }
    }

    /// A read that failed, as against a quick notice such as "Nothing selected".
    fn is_failure(&self) -> bool {
        matches!(self, OverlayView::Error { .. } | OverlayView::ModelMissing)
    }
}

/// The last failure: a read's, or the settings voice's when it cannot read.
/// It lasts until it is dismissed, a read plays audio or, for the voice, a
/// change makes it read. With the overlay off or out of sight, Settings and
/// the tray show it from here.
#[derive(Default)]
pub struct Notice(Mutex<Option<Kept>>);

struct Kept {
    view: OverlayView,
    /// It says the settings voice cannot read, so it goes once it can.
    about_voice: bool,
    /// Which notice this is, so a check of the voice made while a newer one
    /// came up settles nothing.
    id: u64,
}

static NEXT_NOTICE_ID: AtomicU64 = AtomicU64::new(1);

impl Notice {
    fn lock(&self) -> MutexGuard<'_, Option<Kept>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps `view` if it is a failure, replacing any older one. Returns
    /// whether the notice changed.
    pub(crate) fn keep(&self, view: &OverlayView) -> bool {
        // Only the settings voice's check finds files missing.
        self.keep_as(view, *view == OverlayView::ModelMissing)
    }

    /// Keeps `view`, which says the settings voice cannot read, so that
    /// `settle_voice_problem` can clear it once it can.
    pub(crate) fn keep_voice_problem(&self, view: &OverlayView) -> bool {
        self.keep_as(view, true)
    }

    fn keep_as(&self, view: &OverlayView, about_voice: bool) -> bool {
        if !view.is_failure() {
            return false;
        }
        let mut notice = self.lock();
        if let Some(kept) = notice.as_mut().filter(|kept| kept.view == *view) {
            kept.about_voice = about_voice;
            return false;
        }
        *notice = Some(Kept {
            view: view.clone(),
            about_voice,
            id: NEXT_NOTICE_ID.fetch_add(1, Ordering::SeqCst),
        });
        true
    }

    /// Clears the notice if `which` says so. Returns whether it did.
    pub(crate) fn clear_if(&self, which: impl FnOnce(&OverlayView) -> bool) -> bool {
        let mut notice = self.lock();
        if notice.as_ref().is_some_and(|kept| which(&kept.view)) {
            *notice = None;
            return true;
        }
        false
    }

    /// Returns whether there was a notice to clear.
    pub(crate) fn clear(&self) -> bool {
        self.clear_if(|_| true)
    }

    /// Clears the notice if it is still `shown`: one that replaced it while
    /// it was on screen has not been seen yet.
    fn dismiss(&self, shown: &OverlayView) -> bool {
        self.clear_if(|current| current == shown)
    }

    /// Which notice says the settings voice cannot read, if one does.
    pub(crate) fn voice_problem(&self) -> Option<u64> {
        self.lock()
            .as_ref()
            .filter(|kept| kept.about_voice)
            .map(|kept| kept.id)
    }

    /// Settles notice `checked`, which says the settings voice cannot read,
    /// with what a check of the voice found since: cleared if it reads, else
    /// the problem it has now. A newer notice, or one about anything else,
    /// stays. Returns whether the notice changed.
    pub(crate) fn settle_voice_problem(&self, checked: u64, now: Result<(), OverlayView>) -> bool {
        let mut notice = self.lock();
        match (notice.as_mut(), now) {
            (Some(kept), _) if !kept.about_voice || kept.id != checked => false,
            (Some(_), Ok(())) => {
                *notice = None;
                true
            }
            (Some(kept), Err(view)) if view.is_failure() && kept.view != view => {
                kept.view = view;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn is_full(&self) -> bool {
        self.lock().is_some()
    }

    pub(crate) fn current(&self) -> Option<OverlayView> {
        self.lock().as_ref().map(|kept| kept.view.clone())
    }
}

/// How a view is kept as the notice: `Notice::keep` or `keep_voice_problem`.
type Keep = fn(&Notice, &OverlayView) -> bool;

/// Keeps a failure as the notice, calling `changed` if that changed it,
/// whatever the overlay style: with the overlay off, Settings and the tray are
/// where a failure shows.
fn keep_notice(notice: Option<(&Notice, Keep)>, view: &OverlayView, changed: impl FnOnce()) {
    if notice.is_some_and(|(notice, keep)| keep(notice, view)) {
        changed();
    }
}

fn notice(app: &AppHandle) -> Option<OverlayView> {
    app.try_state::<Notice>()?.current()
}

/// Whether a failed read's notice is up.
pub fn has_notice(app: &AppHandle) -> bool {
    app.try_state::<Notice>()
        .is_some_and(|notice| notice.is_full())
}

/// Tells Settings and the tray. Each reads the notice as it is by then, so
/// whichever call runs last shows the latest, from any thread.
pub(crate) fn notice_changed(app: &AppHandle) {
    if let Err(e) = app.emit("notice-changed", notice(app)) {
        log::warn!("Failed to report the notice: {e}");
    }
    tray::refresh_tray_icon(app);
}

/// The last failed read's notice, until it is dismissed or a read plays audio.
#[tauri::command]
#[specta::specta]
pub fn get_notice(app: AppHandle) -> Option<OverlayView> {
    notice(&app)
}

/// Clears the notice if it is still the one Settings or the overlay showed,
/// and hides the overlay if it still shows it.
#[tauri::command]
#[specta::specta]
pub fn dismiss_notice(app: AppHandle, notice: OverlayView) {
    if app
        .try_state::<Notice>()
        .is_some_and(|current| current.dismiss(&notice))
    {
        notice_changed(&app);
    }
    // A synchronous command runs on the main thread, as `hide_overlay` must.
    let shown = on_screen()
        .as_ref()
        .is_some_and(|shown| shown.view == notice);
    if shown {
        hide_overlay(&app);
    }
}

/// Shows the overlay, keeping a failure as the notice. A notice hides itself
/// unless the overlay is shown again before then.
pub fn show_overlay(app_handle: &AppHandle, view: OverlayView) {
    show(app_handle, view, Some(Notice::keep));
}

/// Shows the overlay without keeping `view` as the notice: a failure reported
/// elsewhere, such as a voice preview's under its row in the picker.
pub fn show_passing(app_handle: &AppHandle, view: OverlayView) {
    show(app_handle, view, None);
}

/// Shows why the settings voice cannot read, keeping it as a notice that
/// goes once it can; in the overlay window only when `window`.
pub fn show_voice_problem(app_handle: &AppHandle, view: OverlayView, window: bool) {
    if window {
        show(app_handle, view, Some(Notice::keep_voice_problem));
    } else if app_handle
        .try_state::<Notice>()
        .is_some_and(|notice| notice.keep_voice_problem(&view))
    {
        notice_changed(app_handle);
    }
}

fn show(app_handle: &AppHandle, view: OverlayView, keep: Option<Keep>) {
    // Whether the overlay shows at all is governed by overlay_style; position
    // only places it.
    let style = settings::get_settings(app_handle).overlay_style;
    let notice = app_handle.try_state::<Notice>();
    keep_notice(notice.as_deref().zip(keep), &view, || {
        notice_changed(app_handle)
    });

    // The rest queries monitors and the cursor and mutates window geometry. On
    // Linux the monitor/cursor lookups hit GDK/Xlib on the process's shared X11
    // connection, which is only safe from the GTK main thread — running them on
    // a background thread corrupts the connection and hard-crashes the app
    // (issue #227). Hop to the main thread on every platform to keep the
    // geometry path uniform (a no-op cost on Windows, and it also keeps macOS's
    // NSScreen access main-thread-correct). run_on_main_thread runs the closure
    // inline when already on the main thread, so this never deadlocks.
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        let shown = on_screen().is_some();
        match next_for_show(style, &view, shown) {
            Next::Show { panel } => show_overlay_state_on_main(&handle, view, panel),
            Next::Hide => hide_overlay(&handle),
            Next::Stay => {}
        }
    });
}

fn show_overlay_state_on_main(app_handle: &AppHandle, view: OverlayView, panel: bool) {
    let (width, height) = window_size(panel);
    if let Some(overlay_window) = app_handle.get_webview_window(OVERLAY_LABEL) {
        // Invalidate any delayed hide still in flight from a previous session
        // (see `hide_overlay`).
        let shown_at = OVERLAY_SHOW_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;

        // Showing at the other size: hidden first, so a layer surface takes
        // the size before it maps again. The view is sent before the window
        // shows, and each layout paints only in a window of its own size
        // (SpeakingOverlay.css), so what showed before is never drawn at the
        // new size; until the view arrives the window shows nothing.
        let resized = PANEL_SHOWN.swap(panel, Ordering::SeqCst) != panel;
        if resized && overlay_window.is_visible().unwrap_or(false) {
            let _ = overlay_window.hide();
        }
        let _ = overlay_window.emit(
            "show-overlay",
            ShownOverlay {
                view: view.clone(),
                panel,
            },
        );
        *on_screen() = Some(OnScreen {
            view: view.clone(),
            panel,
        });

        #[cfg(target_os = "linux")]
        let shown_with_layer_shell = if LAYER_SHELL_ACTIVE.load(Ordering::SeqCst) {
            let position = settings::get_settings(app_handle).overlay_position;
            match overlay_window.gtk_window() {
                Ok(gtk_window) => {
                    configure_layer_shell_surface(&gtk_window, position, width, height)
                }
                Err(error) => log::error!("Failed to access GTK overlay window: {error}"),
            }
            let _ = overlay_window.show();
            true
        } else {
            false
        };
        #[cfg(not(target_os = "linux"))]
        let shown_with_layer_shell = false;

        if !shown_with_layer_shell {
            let size_started = std::time::Instant::now();
            // Not resizable once mapped: GTK sizes such a window from its size
            // request, so a plain resize would leave it at its first size.
            #[cfg(target_os = "linux")]
            match overlay_window.gtk_window() {
                Ok(gtk_window) => request_gtk_size(&gtk_window, width, height),
                Err(error) => log::error!("Failed to access GTK overlay window: {error}"),
            }
            #[cfg(not(target_os = "windows"))]
            let _ =
                overlay_window.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }));
            let size_elapsed = size_started.elapsed();

            let pos_started = std::time::Instant::now();
            #[cfg(not(target_os = "windows"))]
            let set_pos_elapsed =
                if let Some((x, y)) = calculate_overlay_position(app_handle, width, height) {
                    let set_pos_started = std::time::Instant::now();
                    let _ = overlay_window
                        .set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
                    set_pos_started.elapsed()
                } else {
                    std::time::Duration::ZERO
                };
            #[cfg(target_os = "windows")]
            let set_pos_elapsed = {
                let set_pos_started = std::time::Instant::now();
                if let Err(error) =
                    place_windows_overlay(app_handle, &overlay_window, width, height)
                {
                    log::error!("Failed to place overlay: {error}");
                }
                set_pos_started.elapsed()
            };
            let pos_calc_elapsed = pos_started.elapsed() - set_pos_elapsed;

            let show_started = std::time::Instant::now();
            let _ = overlay_window.show();
            let show_elapsed = show_started.elapsed();

            // On Windows, aggressively re-assert "topmost" in the native Z-order after showing
            #[cfg(target_os = "windows")]
            force_overlay_topmost(&overlay_window);

            // Re-assert bounds after show(): the pre-show move crosses the DPI
            // boundary, and tao's WM_DPICHANGED reflow clobbers the first placement.
            #[cfg(target_os = "windows")]
            if let Err(error) = place_windows_overlay(app_handle, &overlay_window, width, height) {
                log::error!("Failed to re-assert overlay position: {error}");
            }

            log::debug!(
                "overlay {:?}: set_size={:?} pos_calc={:?} set_pos={:?} show={:?}",
                view,
                size_elapsed,
                pos_calc_elapsed,
                set_pos_elapsed,
                show_elapsed
            );
        }

        if let Some(delay) = view.auto_hide() {
            hide_if_current_after(app_handle, shown_at, delay, hide_overlay);
        }
    }
}

/// Updates the overlay window position based on current settings
pub fn update_overlay_position(app_handle: &AppHandle) {
    // Positioning queries monitors/cursor (GDK/Xlib on Linux) and moves the
    // window, so it must run on the main thread — see show_overlay.
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || update_overlay_position_on_main(&handle));
}

fn update_overlay_position_on_main(app_handle: &AppHandle) {
    if let Some(overlay_window) = app_handle.get_webview_window(OVERLAY_LABEL) {
        #[cfg(target_os = "linux")]
        if LAYER_SHELL_ACTIVE.load(Ordering::SeqCst) {
            let position = settings::get_settings(app_handle).overlay_position;
            match overlay_window.gtk_window() {
                Ok(gtk_window) => configure_layer_shell_position(&gtk_window, position),
                Err(error) => log::error!("Failed to access GTK overlay window: {error}"),
            }
            return;
        }

        let (width, height) = window_size(PANEL_SHOWN.load(Ordering::SeqCst));
        #[cfg(target_os = "windows")]
        if let Err(error) = place_windows_overlay(app_handle, &overlay_window, width, height) {
            log::error!("Failed to update overlay position: {error}");
        }

        #[cfg(not(target_os = "windows"))]
        {
            if let Some((x, y)) = calculate_overlay_position(app_handle, width, height) {
                let _ = overlay_window
                    .set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
            }
        }
    }
}

/// Generation counter bumped every time the overlay is shown. Delayed hides
/// (the fade-out below, a notice's auto-hide) only act if no show happened
/// since, so a hide left over from a finished session or notice can never take
/// down the overlay of one that started in the meantime.
static OVERLAY_SHOW_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Hides the overlay window with fade-out animation. Call on the main thread,
/// where shows run, so none can land between the snapshot and the fade.
pub fn hide_overlay(app_handle: &AppHandle) {
    *on_screen() = None;
    // Always hide the overlay regardless of settings - if the setting was
    // changed while it was showing, we still want to hide it properly
    if let Some(overlay_window) = app_handle.get_webview_window(OVERLAY_LABEL) {
        // Snapshot before doing anything observable, so any show that lands
        // after this point invalidates the delayed hide below.
        let scheduled_at = OVERLAY_SHOW_GENERATION.load(Ordering::SeqCst);
        // Emit event to trigger fade-out animation
        let _ = overlay_window.emit("hide-overlay", ());
        // Hide the window after a short delay to allow animation to complete,
        // unless a newer session has shown the overlay again by then.
        hide_if_current_after(
            app_handle,
            scheduled_at,
            Duration::from_millis(300),
            |app| {
                if let Some(overlay_window) = app.get_webview_window(OVERLAY_LABEL) {
                    let _ = overlay_window.hide();
                }
            },
        );
    }
}

/// Runs `hide` on the main thread after `delay`, unless the overlay was shown
/// since `generation`. Shows run on the main thread too, so none can land
/// between the check and the hide.
fn hide_if_current_after(
    app_handle: &AppHandle,
    generation: u64,
    delay: Duration,
    hide: impl FnOnce(&AppHandle) + Send + 'static,
) {
    let handle = app_handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if OVERLAY_SHOW_GENERATION.load(Ordering::SeqCst) == generation {
                hide(&app);
            } else {
                log::debug!("Skipping stale overlay hide: the overlay was shown again");
            }
        });
    });
}

/// Tracks whether gtk-layer-shell was successfully initialized (Linux only).
/// Used to skip layer-shell calls when the window is a regular fallback.
#[cfg(target_os = "linux")]
static LAYER_SHELL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Sets a new store's overlay style once the overlay window exists. Call it
/// after `create_overlay`.
#[cfg(target_os = "linux")]
pub fn choose_first_overlay_style(app_handle: &AppHandle) {
    let style = first_overlay_style(LAYER_SHELL_ACTIVE.load(Ordering::SeqCst));
    debug!("Overlay style for a new store: {style:?}");
    let mut settings = settings::get_settings(app_handle);
    if settings.overlay_style != style {
        settings.overlay_style = style;
        settings::write_settings(app_handle, settings);
    }
}

/// The bar at the screen's edge where the compositor offers the layer shell
/// (KDE Plasma). Elsewhere the overlay is an ordinary window, which a Wayland
/// compositor may focus, so none.
#[cfg(any(target_os = "linux", test))]
fn first_overlay_style(layer_shell: bool) -> OverlayStyle {
    if layer_shell {
        OverlayStyle::Minimal
    } else {
        OverlayStyle::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_along_shows_speech_and_failures_in_the_panel_and_quick_notices_in_the_pill() {
        let panel = [
            OverlayView::Speaking,
            OverlayView::Error {
                message: "boom".into(),
            },
            OverlayView::ModelMissing,
        ];
        let pill = [
            OverlayView::NothingSelected,
            OverlayView::NothingToSpeak,
            OverlayView::ClipboardEmpty,
            OverlayView::ClipboardSecret,
        ];
        for view in &panel {
            assert!(uses_panel(OverlayStyle::ReadAlong, view), "{view:?}");
            assert!(!uses_panel(OverlayStyle::Minimal, view), "{view:?}");
        }
        for view in &pill {
            assert!(!uses_panel(OverlayStyle::ReadAlong, view), "{view:?}");
        }
        assert_eq!(window_size(true), (400.0, 120.0));
        assert_eq!(window_size(false), (360.0, 60.0));
    }

    #[test]
    fn the_show_payload_says_where_the_view_goes() {
        assert_eq!(
            serde_json::to_value(ShownOverlay {
                view: OverlayView::Speaking,
                panel: true
            })
            .unwrap(),
            serde_json::json!({ "view": { "kind": "speaking" }, "panel": true })
        );
    }

    #[test]
    fn a_new_linux_store_shows_the_overlay_only_with_the_layer_shell() {
        assert_eq!(first_overlay_style(true), OverlayStyle::Minimal);
        assert_eq!(first_overlay_style(false), OverlayStyle::None);
    }

    #[test]
    fn overlay_view_is_tagged_by_kind() {
        let json = |view| serde_json::to_value(view).unwrap();
        assert_eq!(
            json(OverlayView::Speaking),
            serde_json::json!({ "kind": "speaking" })
        );
        assert_eq!(
            json(OverlayView::NothingSelected),
            serde_json::json!({ "kind": "nothing-selected" })
        );
        assert_eq!(
            json(OverlayView::NothingToSpeak),
            serde_json::json!({ "kind": "nothing-to-speak" })
        );
        assert_eq!(
            json(OverlayView::ClipboardEmpty),
            serde_json::json!({ "kind": "clipboard-empty" })
        );
        assert_eq!(
            json(OverlayView::ClipboardSecret),
            serde_json::json!({ "kind": "clipboard-secret" })
        );
        assert_eq!(
            json(OverlayView::Error {
                message: "boom".into()
            }),
            serde_json::json!({ "kind": "error", "message": "boom" })
        );
        assert_eq!(
            json(OverlayView::ModelMissing),
            serde_json::json!({ "kind": "model-missing" })
        );
    }

    fn failure(message: &str) -> OverlayView {
        OverlayView::Error {
            message: message.into(),
        }
    }

    #[test]
    fn a_failure_is_kept_until_a_newer_one_replaces_it() {
        let notice = Notice::default();
        assert!(notice.keep(&failure("Could not reach the server")));
        assert_eq!(
            notice.current(),
            Some(failure("Could not reach the server"))
        );
        assert!(!notice.keep(&failure("Could not reach the server")));

        assert!(notice.keep(&OverlayView::ModelMissing));
        assert_eq!(notice.current(), Some(OverlayView::ModelMissing));
        assert!(notice.keep(&failure("Speech synthesis failed")));
        assert_eq!(notice.current(), Some(failure("Speech synthesis failed")));
    }

    #[test]
    fn quick_notices_and_speech_are_not_failures() {
        let notice = Notice::default();
        let others = [
            OverlayView::Speaking,
            OverlayView::NothingSelected,
            OverlayView::ClipboardEmpty,
            OverlayView::ClipboardSecret,
        ];
        for view in &others {
            assert!(!notice.keep(view), "{view:?}");
        }
        assert_eq!(notice.current(), None);

        notice.keep(&failure("boom"));
        for view in &others {
            assert!(!notice.keep(view), "{view:?}");
        }
        assert_eq!(notice.current(), Some(failure("boom")));
    }

    #[test]
    fn dismissing_clears_only_the_notice_that_was_shown() {
        let notice = Notice::default();
        assert!(!notice.dismiss(&failure("boom")));
        notice.keep(&failure("boom"));
        assert!(!notice.dismiss(&failure("an older one")));
        assert!(!notice.dismiss(&OverlayView::ModelMissing));
        assert!(notice.is_full());
        assert!(notice.dismiss(&failure("boom")));
        assert!(!notice.is_full());
        assert!(!notice.dismiss(&failure("boom")));
    }

    #[test]
    fn a_failure_is_kept_whatever_the_overlay_style() {
        let notice = Notice::default();
        let mut changes = 0;
        keep_notice(Some((&notice, Notice::keep)), &failure("boom"), || {
            changes += 1
        });
        assert_eq!(changes, 1);
        assert_eq!(notice.current(), Some(failure("boom")));
        assert_eq!(
            next_for_show(OverlayStyle::None, &failure("boom"), false),
            Next::Stay
        );

        keep_notice(
            Some((&notice, Notice::keep)),
            &OverlayView::NothingSelected,
            || changes += 1,
        );
        assert_eq!(changes, 1, "a quick notice changes nothing");
        assert_eq!(notice.current(), Some(failure("boom")));
    }

    /// Settles whatever voice problem is up, as `recheck_settings_voice` does.
    fn settle(notice: &Notice, now: Result<(), OverlayView>) -> bool {
        notice
            .voice_problem()
            .is_some_and(|id| notice.settle_voice_problem(id, now))
    }

    #[test]
    fn a_voice_problem_goes_once_the_voice_reads_and_tracks_what_is_wrong() {
        let espeak = failure("Spanish voices need espeak-ng");
        let notice = Notice::default();
        assert!(notice.keep_voice_problem(&espeak));
        assert!(notice.voice_problem().is_some());
        // Still unreadable for the same reason: nothing changes.
        assert!(!settle(&notice, Err(espeak.clone())));
        // For another reason: the notice says that one instead.
        assert!(settle(&notice, Err(OverlayView::ModelMissing)));
        assert_eq!(notice.current(), Some(OverlayView::ModelMissing));
        assert!(settle(&notice, Ok(())));
        assert!(!notice.is_full());

        // Missing files are always about the settings voice.
        notice.keep(&OverlayView::ModelMissing);
        assert!(notice.voice_problem().is_some());
        assert!(settle(&notice, Ok(())));

        // Any other failure stays whatever the voice does, and replaces a
        // voice problem as the newer notice.
        notice.keep_voice_problem(&espeak);
        notice.keep(&failure("Cannot reach TTS server"));
        assert_eq!(notice.voice_problem(), None);
        assert!(!settle(&notice, Ok(())));
        assert_eq!(notice.current(), Some(failure("Cannot reach TTS server")));
    }

    #[test]
    fn a_check_made_before_a_newer_voice_problem_settles_nothing() {
        let notice = Notice::default();
        notice.keep(&OverlayView::ModelMissing);
        let checked = notice.voice_problem().unwrap();
        // While the old voice was being found readable, a pick of another
        // voice that cannot read came up.
        let espeak = failure("Spanish voices need espeak-ng");
        notice.keep_voice_problem(&espeak);
        assert!(!notice.settle_voice_problem(checked, Ok(())));
        assert_eq!(notice.current(), Some(espeak));
        let fresh = notice.voice_problem().unwrap();
        assert!(notice.settle_voice_problem(fresh, Ok(())));
    }

    #[test]
    fn a_voice_problem_is_kept_as_one() {
        let notice = Notice::default();
        let mut changes = 0;
        let problem = failure("Spanish voices need espeak-ng");
        keep_notice(
            Some((&notice, Notice::keep_voice_problem)),
            &problem,
            || changes += 1,
        );
        assert_eq!(changes, 1);
        assert!(notice.voice_problem().is_some());
    }

    #[test]
    fn a_failure_shown_in_passing_is_not_kept() {
        // `show_passing` hands over no notice.
        keep_notice(None, &failure("preview"), || panic!("nothing to change"));
    }

    /// What is on screen after `next`, from `before`, for `view`.
    fn after(next: Next, before: Option<OnScreen>, view: OverlayView) -> Option<OnScreen> {
        match next {
            Next::Show { panel } => Some(OnScreen { view, panel }),
            Next::Hide => None,
            Next::Stay => before,
        }
    }

    #[test]
    fn turning_the_overlay_off_mid_read_hides_the_panel_and_its_text() {
        use OverlayStyle::{None as Off, ReadAlong};
        let speaking = OverlayView::Speaking;
        let screen = after(
            next_for_show(ReadAlong, &speaking, false),
            Option::None,
            speaking.clone(),
        );
        assert!(takes_progress(screen.as_ref()));
        // Overlay set to None in Settings during the read.
        let screen = after(
            next_for_style(Off, screen.as_ref()),
            screen,
            speaking.clone(),
        );
        assert_eq!(screen, Option::None);
        assert!(!takes_progress(screen.as_ref()));
        // The read then fails, and the next read starts: nothing shows.
        assert_eq!(next_for_show(Off, &failure("boom"), false), Next::Stay);
        assert_eq!(next_for_show(Off, &speaking, false), Next::Stay);
        // Had anything still been on screen, the show hides it.
        assert_eq!(next_for_show(Off, &failure("boom"), true), Next::Hide);
    }

    #[test]
    fn switching_style_mid_read_shows_the_read_at_the_new_size() {
        use OverlayStyle::{Minimal, ReadAlong};
        let panel = Some(OnScreen {
            view: OverlayView::Speaking,
            panel: true,
        });
        // Read-along to Minimal: the pill, which takes no text.
        let next = next_for_style(Minimal, panel.as_ref());
        assert_eq!(next, Next::Show { panel: false });
        let pill = after(next, panel, OverlayView::Speaking);
        assert!(!takes_progress(pill.as_ref()));
        // And back: the panel again.
        assert_eq!(
            next_for_style(ReadAlong, pill.as_ref()),
            Next::Show { panel: true }
        );
        // A quick notice keeps its pill either way; nothing on screen, nothing to do.
        let notice = Some(OnScreen {
            view: OverlayView::NothingSelected,
            panel: false,
        });
        assert_eq!(next_for_style(ReadAlong, notice.as_ref()), Next::Stay);
        assert_eq!(next_for_style(Minimal, Option::None), Next::Stay);
    }

    #[test]
    fn only_the_panel_showing_speech_takes_the_text() {
        let shown = |view, panel| Some(OnScreen { view, panel });
        assert!(takes_progress(shown(OverlayView::Speaking, true).as_ref()));
        assert!(!takes_progress(
            shown(OverlayView::Speaking, false).as_ref()
        ));
        assert!(!takes_progress(shown(failure("boom"), true).as_ref()));
        assert!(!takes_progress(
            shown(OverlayView::NothingSelected, false).as_ref()
        ));
        assert!(!takes_progress(Option::None));
    }

    #[test]
    fn monitor_hit_test_uses_half_open_physical_bounds() {
        let position = PhysicalPosition::new(-2560, -200);
        let size = PhysicalSize::new(2560, 1440);

        assert!(is_mouse_within_monitor((-2560, -200), &position, &size));
        assert!(is_mouse_within_monitor((-1, 1239), &position, &size));
        assert!(!is_mouse_within_monitor((0, 0), &position, &size));
        assert!(!is_mouse_within_monitor((-1, 1240), &position, &size));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_cursor_hit_test_does_not_scale_physical_monitor_bounds() {
        let position = PhysicalPosition::new(1920, 0);
        let size = PhysicalSize::new(3840, 2160);
        let cursor = (5000, 1000);

        assert!(is_mouse_within_monitor(cursor, &position, &size));

        // This is the old mixed-coordinate comparison. It excludes a cursor
        // that is visibly inside a secondary display running at 150%.
        let scale = 1.5;
        let logical_position = PhysicalPosition::new(
            (position.x as f64 / scale) as i32,
            (position.y as f64 / scale) as i32,
        );
        let logical_size = PhysicalSize::new(
            (size.width as f64 / scale) as u32,
            (size.height as f64 / scale) as u32,
        );
        assert!(!is_mouse_within_monitor(
            cursor,
            &logical_position,
            &logical_size
        ));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_overlay_bounds_use_destination_monitor_scale() {
        let monitor_position = PhysicalPosition::new(1920, 0);
        let monitor_size = PhysicalSize::new(3840, 2160);

        assert_eq!(
            windows_overlay_bounds(
                monitor_position,
                monitor_size,
                1.5,
                1.0,
                OVERLAY_WIDTH,
                OVERLAY_HEIGHT,
                OverlayPosition::Bottom,
            ),
            (3570, 2010, 540, 90)
        );
        assert_eq!(
            windows_overlay_bounds(
                monitor_position,
                monitor_size,
                1.5,
                1.0,
                OVERLAY_WIDTH,
                OVERLAY_HEIGHT,
                OverlayPosition::Top,
            ),
            (3570, 6, 540, 90)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_overlay_bounds_support_negative_monitor_origins() {
        assert_eq!(
            windows_overlay_bounds(
                PhysicalPosition::new(-2560, -200),
                PhysicalSize::new(2560, 1440),
                1.25,
                1.0,
                OVERLAY_WIDTH,
                OVERLAY_HEIGHT,
                OverlayPosition::Bottom,
            ),
            (-1505, 1115, 450, 75)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_overlay_bounds_grow_with_text_scale_without_moving_the_anchored_edge() {
        let monitor_position = PhysicalPosition::new(-2560, -200);
        let monitor_size = PhysicalSize::new(2560, 1440);

        let (x, y, width, height) = windows_overlay_bounds(
            monitor_position,
            monitor_size,
            1.25,
            1.1,
            OVERLAY_WIDTH,
            OVERLAY_HEIGHT,
            OverlayPosition::Bottom,
        );
        // 360x60 logical at 1.25 DPI x 1.1 text, still centered horizontally.
        assert_eq!((x, y, width, height), (-1528, 1107, 495, 83));
        // Bottom edge unchanged from the 1.0 case above (1115 + 75).
        assert_eq!(y + height, 1190);

        let (_, top_y, _, _) = windows_overlay_bounds(
            monitor_position,
            monitor_size,
            1.25,
            1.1,
            OVERLAY_WIDTH,
            OVERLAY_HEIGHT,
            OverlayPosition::Top,
        );
        // Top offset rides the DPI scale alone, so the top edge doesn't move.
        assert_eq!(top_y, -195);
    }
}
