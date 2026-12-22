/**
 * Keyboard utility functions for handling keyboard events
 */

export type OSType = "macos" | "windows" | "linux" | "unknown";

/** IME boundary keydowns can have isComposing=false while keyCode is still 229. */
export const isComposingKeyEvent = (
  event: Pick<KeyboardEvent, "isComposing" | "keyCode">,
): boolean => event.isComposing || event.keyCode === 229;

// Shortcut parsers require compact tokens; keep display labels separate.
const COMPOUND_KEY_DISPLAY: Record<string, string> = {
  capslock: "Caps Lock",
  numlock: "Num Lock",
  pageup: "Page Up",
  pagedown: "Page Down",
  printscreen: "Print Screen",
  scrolllock: "Scroll Lock",
};

/**
 * Extract a consistent key name from a KeyboardEvent
 * This function provides cross-platform keyboard event handling
 * and returns key names appropriate for the target operating system
 */
export const getKeyName = (
  e: KeyboardEvent,
  osType: OSType = "unknown",
): string => {
  // Handle special cases first
  if (e.code) {
    const code = e.code;

    // Handle function keys (F1-F24)
    if (code.match(/^F\d+$/)) {
      return code.toLowerCase(); // F1, F2, ..., F14, F15, etc.
    }

    // Handle regular letter keys (KeyA -> a)
    if (code.match(/^Key[A-Z]$/)) {
      return code.replace("Key", "").toLowerCase();
    }

    // Handle digit keys (Digit0 -> 0)
    if (code.match(/^Digit\d$/)) {
      return code.replace("Digit", "");
    }

    // Handle numpad digit keys (Numpad0 -> numpad 0)
    if (code.match(/^Numpad\d$/)) {
      return code.replace("Numpad", "numpad ").toLowerCase();
    }

    // Handle modifier keys - OS-specific naming
    const getModifierName = (baseModifier: string): string => {
      switch (baseModifier) {
        case "shift":
          return "shift";
        case "ctrl":
          return osType === "macos" ? "ctrl" : "ctrl";
        case "alt":
          return osType === "macos" ? "option" : "alt";
        case "meta":
          // Windows key on Windows/Linux, Command key on Mac
          if (osType === "macos") return "command";
          return "super";
        default:
          return baseModifier;
      }
    };

    const modifierMap: Record<string, string> = {
      ShiftLeft: getModifierName("shift"),
      ShiftRight: getModifierName("shift"),
      ControlLeft: getModifierName("ctrl"),
      ControlRight: getModifierName("ctrl"),
      AltLeft: getModifierName("alt"),
      AltRight: getModifierName("alt"),
      MetaLeft: getModifierName("meta"),
      MetaRight: getModifierName("meta"),
      OSLeft: getModifierName("meta"),
      OSRight: getModifierName("meta"),
      CapsLock: "capslock",
      Tab: "tab",
      Enter: "enter",
      Space: "space",
      Backspace: "backspace",
      Delete: "delete",
      Escape: "esc",
      ArrowUp: "up",
      ArrowDown: "down",
      ArrowLeft: "left",
      ArrowRight: "right",
      Home: "home",
      End: "end",
      PageUp: "pageup",
      PageDown: "pagedown",
      Insert: "insert",
      PrintScreen: "printscreen",
      ScrollLock: "scrolllock",
      Pause: "pause",
      ContextMenu: "menu",
      NumpadMultiply: "numpad *",
      NumpadAdd: "numpad +",
      NumpadSubtract: "numpad -",
      NumpadDecimal: "numpad .",
      NumpadDivide: "numpad /",
      NumLock: "numlock",
    };

    if (modifierMap[code]) {
      return modifierMap[code];
    }

    // Handle punctuation and special characters
    const punctuationMap: Record<string, string> = {
      Semicolon: ";",
      Equal: "=",
      Comma: ",",
      Minus: "-",
      Period: ".",
      Slash: "/",
      Backquote: "`",
      BracketLeft: "[",
      Backslash: "\\",
      BracketRight: "]",
      Quote: "'",
    };

    if (punctuationMap[code]) {
      return punctuationMap[code];
    }

    // Parser names mirror KeyboardEvent.code without spaces.
    return code.toLowerCase();
  }

  // Fallback to e.key if e.code is not available
  if (e.key) {
    const key = e.key;

    // Handle special key names with OS-specific formatting
    const keyMap: Record<string, string> = {
      Control: osType === "macos" ? "ctrl" : "ctrl",
      Alt: osType === "macos" ? "option" : "alt",
      Shift: "shift",
      Meta:
        osType === "macos" ? "command" : osType === "windows" ? "win" : "super",
      OS:
        osType === "macos" ? "command" : osType === "windows" ? "win" : "super",
      CapsLock: "capslock",
      ArrowUp: "up",
      ArrowDown: "down",
      ArrowLeft: "left",
      ArrowRight: "right",
      Escape: "esc",
      " ": "space",
    };

    if (keyMap[key]) {
      return keyMap[key];
    }

    return key.toLowerCase();
  }

  // Last resort fallback
  return `unknown-${e.keyCode || e.which || 0}`;
};

/**
 * Capitalize a key name for display (e.g. "space" -> "Space", "f1" -> "F1")
 */
const capitalizeKey = (key: string): string => {
  // fn key: keep lowercase
  if (key === "fn") return "fn";
  // Function keys: f1 -> F1
  if (/^f\d+$/.test(key)) return key.toUpperCase();
  // Single char: a -> A
  if (key.length === 1) return key.toUpperCase();
  if (COMPOUND_KEY_DISPLAY[key]) return COMPOUND_KEY_DISPLAY[key];
  // Multi-word: capitalize first letter of each word
  return key.replace(/\b\w/g, (c) => c.toUpperCase());
};

/**
 * Normalize modifier keys to handle left/right variants
 */
export const normalizeKey = (key: string): string => {
  // Handle left/right variants of modifier keys
  if (key.startsWith("left ") || key.startsWith("right ")) {
    const parts = key.split(" ");
    if (parts.length === 2) {
      // Return just the modifier name without left/right prefix
      return parts[1];
    }
  }
  return key;
};

/** Keys that only modify another: a binding needs a key besides these. */
export const MODIFIERS = [
  "ctrl",
  "control",
  "shift",
  "alt",
  "option",
  "meta",
  "command",
  "cmd",
  "super",
  "win",
  "windows",
  "fn",
];

/** The keys in a binding, or in one still being captured ("option+space"). */
export const bindingKeys = (binding: string | null | undefined): string[] =>
  binding ? binding.split("+").filter(Boolean) : [];

/** Only modifiers are held so far: the binding still needs a key. */
export const isOnlyModifiers = (keys: string[]): boolean =>
  keys.length > 0 &&
  keys.every((k) =>
    MODIFIERS.includes(k.toLowerCase().replace(/_(left|right)$/, "")),
  );

/** A key event handy-keys sends while recording (`handy-keys-event`). */
export interface HandyKeysEvent {
  modifiers: string[];
  key: string | null;
  is_key_down: boolean;
  hotkey_string: string;
}

/**
 * A shortcut being recorded through handy-keys. A combination commits on its
 * key's release, and a modifier-only one once every modifier is up: committing
 * on the first release saved just the modifier whenever the key event never
 * arrived, as under macOS Secure Input (issue #1578).
 */
export interface HandyKeysCapture {
  /** Keys pressed since recording began. */
  down: string[];
  keyed: string;
  modifierOnly: string;
}

export const EMPTY_CAPTURE: HandyKeysCapture = {
  down: [],
  keyed: "",
  modifierOnly: "",
};

/** Folds one event into the capture; `commit` is the binding to save, if any. */
export const captureStep = (
  capture: HandyKeysCapture,
  event: HandyKeysEvent,
): { capture: HandyKeysCapture; commit?: string } => {
  const { hotkey_string, is_key_down, key, modifiers } = event;
  if (is_key_down && hotkey_string) {
    if (!key) return { capture: { ...capture, modifierOnly: hotkey_string } };
    const down = capture.down.includes(key)
      ? capture.down
      : [...capture.down, key];
    return { capture: { ...capture, keyed: hotkey_string, down } };
  }
  if (!is_key_down && key) {
    // A key already down when recording began, such as the Return that
    // started it, is not part of the shortcut.
    if (!capture.down.includes(key)) return { capture };
    return { capture, commit: capture.keyed };
  }
  if (
    !is_key_down &&
    !key &&
    modifiers.length === 0 &&
    !capture.keyed &&
    capture.modifierOnly
  )
    return { capture, commit: capture.modifierOnly };
  return { capture };
};

// Labels as printed on the keys.
const MAC_KEYCAPS: Record<string, string> = {
  option: "⌥",
  alt: "⌥",
  command: "⌘",
  cmd: "⌘",
  meta: "⌘",
  super: "⌘",
  ctrl: "⌃",
  control: "⌃",
  shift: "⇧",
};
const PC_KEYCAPS: Record<string, string> = {
  alt: "Alt",
  option: "Alt",
  ctrl: "Ctrl",
  control: "Ctrl",
  shift: "Shift",
  meta: "⊞",
  super: "⊞",
  command: "⊞",
};
// A word on every platform: Mac's ⎋ glyph is too little known.
const WORD_KEYCAPS: Record<string, string> = {
  escape: "Esc",
  esc: "Esc",
};
// Names a screen reader says for the glyphs.
const MAC_KEY_NAMES: Record<string, string> = {
  option: "Option",
  alt: "Option",
  command: "Command",
  cmd: "Command",
  meta: "Command",
  super: "Command",
  ctrl: "Control",
  control: "Control",
  shift: "Shift",
};
const pcKeyNames = (osType: OSType): Record<string, string> => {
  const logo = osType === "windows" ? "Windows" : "Super";
  return { ...PC_KEYCAPS, meta: logo, super: logo, command: logo };
};

const bindingParts = (binding: string) =>
  binding
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);

// handy-keys tells a key's sides apart (option_left), so a side is shown.
const keyText = (part: string, names: Record<string, string>): string => {
  const side = part.match(/_(left|right)$/)?.[1];
  const key = side ? part.slice(0, -side.length - 1) : part;
  const text = WORD_KEYCAPS[key] ?? names[key] ?? capitalizeKey(key);
  if (!side) return text;
  return `${side === "left" ? "Left" : "Right"} ${text}`;
};

/** "option+space" → ["⌥", "Space"] on macOS. */
export const keycapLabels = (binding: string, osType: OSType): string[] =>
  bindingParts(binding).map((part) =>
    keyText(part, osType === "macos" ? MAC_KEYCAPS : PC_KEYCAPS),
  );

/** "Option Space" on macOS, "Alt + Space" elsewhere: the keys in words. */
export const keycapLabel = (binding: string, osType: OSType): string =>
  bindingParts(binding)
    .map((part) =>
      keyText(part, osType === "macos" ? MAC_KEY_NAMES : pcKeyNames(osType)),
    )
    .join(osType === "macos" ? " " : " + ");
