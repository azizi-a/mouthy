import assert from "node:assert/strict";
import {
  bindingKeys,
  captureStep,
  EMPTY_CAPTURE,
  getKeyName,
  type HandyKeysEvent,
  isComposingKeyEvent,
  isOnlyModifiers,
  keycapLabel,
  keycapLabels,
} from "./keyboard";

const keyboardEvent = (value: { code?: string; key?: string }): KeyboardEvent =>
  value as KeyboardEvent;

const compoundKeys = [
  ["ScrollLock", "scrolllock", "Scroll Lock"],
  ["CapsLock", "capslock", "Caps Lock"],
  ["NumLock", "numlock", "Num Lock"],
  ["PageUp", "pageup", "Page Up"],
  ["PageDown", "pagedown", "Page Down"],
  ["PrintScreen", "printscreen", "Print Screen"],
] as const;

for (const [code, stored, displayed] of compoundKeys) {
  assert.equal(getKeyName(keyboardEvent({ code })), stored);
  assert.deepEqual(keycapLabels(stored, "linux"), [displayed]);
}

assert.equal(getKeyName(keyboardEvent({ key: "CapsLock" })), "capslock");
assert.equal(
  getKeyName(keyboardEvent({ code: "AudioVolumeUp" })),
  "audiovolumeup",
);

// An input method's own Escape or Enter must not close a menu.
assert.equal(isComposingKeyEvent({ isComposing: true, keyCode: 27 }), true);
assert.equal(isComposingKeyEvent({ isComposing: false, keyCode: 229 }), true);
assert.equal(isComposingKeyEvent({ isComposing: false, keyCode: 27 }), false);

assert.deepEqual(bindingKeys("option+shift+escape"), [
  "option",
  "shift",
  "escape",
]);
assert.deepEqual(bindingKeys("option+"), ["option"]);
assert.deepEqual(bindingKeys(""), []);
assert.deepEqual(bindingKeys(null), []);

assert.equal(isOnlyModifiers(["option", "shift"]), true);
assert.equal(isOnlyModifiers(["fn"]), true);
assert.equal(isOnlyModifiers(["Command"]), true);
assert.equal(isOnlyModifiers(["option", "escape"]), false);
assert.equal(isOnlyModifiers([]), false);
// handy-keys, the Mac default, names a modifier's side.
assert.equal(isOnlyModifiers(["option_left"]), true);
assert.equal(isOnlyModifiers(["option_left", "shift_right"]), true);
assert.equal(isOnlyModifiers(["option_left", "escape"]), false);

// Recording through handy-keys.
const ev = (
  is_key_down: boolean,
  key: string | null,
  hotkey_string: string,
  modifiers: string[] = [],
): HandyKeysEvent => ({ is_key_down, key, hotkey_string, modifiers });
const run = (events: HandyKeysEvent[]): string | undefined => {
  let capture = EMPTY_CAPTURE;
  for (const event of events) {
    const step = captureStep(capture, event);
    if (step.commit) return step.commit;
    capture = step.capture;
  }
  return undefined;
};
// The Return that started recording comes up first: never saved.
assert.equal(run([ev(false, "return", "return")]), undefined);
assert.equal(
  run([
    ev(true, null, "option_left", ["option_left"]),
    ev(false, "return", "option_left+return", ["option_left"]),
  ]),
  undefined,
);
// A combination commits on its key's release.
assert.equal(
  run([
    ev(true, null, "option_left", ["option_left"]),
    ev(true, "escape", "option_left+escape", ["option_left"]),
    ev(false, "escape", "option_left+escape", ["option_left"]),
  ]),
  "option_left+escape",
);
// Modifiers alone commit once all are up, never on the first release.
assert.equal(
  run([
    ev(true, null, "option_left", ["option_left"]),
    ev(true, null, "option_left+shift_left", ["option_left", "shift_left"]),
    ev(false, null, "option_left", ["option_left"]),
  ]),
  undefined,
);
assert.equal(
  run([ev(true, null, "fn", ["fn"]), ev(false, null, "", [])]),
  "fn",
);
// A release whose press was never seen saves nothing.
assert.equal(
  run([
    ev(true, null, "option_left", ["option_left"]),
    ev(false, "escape", "option_left+escape", ["option_left"]),
  ]),
  undefined,
);

// Mouthy's defaults, and Escape as a word on every platform.
assert.deepEqual(keycapLabels("option+escape", "macos"), ["⌥", "Esc"]);
assert.deepEqual(keycapLabels("option+shift+escape", "macos"), [
  "⌥",
  "⇧",
  "Esc",
]);
assert.deepEqual(keycapLabels("alt+shift+escape", "linux"), [
  "Alt",
  "Shift",
  "Esc",
]);
assert.deepEqual(keycapLabels("ctrl+esc", "windows"), ["Ctrl", "Esc"]);
// handy-keys records a side, which is shown; fn and function keys keep their case.
assert.deepEqual(keycapLabels("option_left+command_right+f5", "macos"), [
  "Left ⌥",
  "Right ⌘",
  "F5",
]);
assert.deepEqual(keycapLabels("option_right+escape", "macos"), [
  "Right ⌥",
  "Esc",
]);
assert.deepEqual(keycapLabels("shift_left+a", "linux"), ["Left Shift", "A"]);
assert.deepEqual(keycapLabels("fn", "macos"), ["fn"]);
assert.deepEqual(keycapLabels("super+space", "linux"), ["⊞", "Space"]);

assert.equal(keycapLabel("option+shift+escape", "macos"), "Option Shift Esc");
assert.equal(keycapLabel("option_right+escape", "macos"), "Right Option Esc");
assert.equal(keycapLabel("alt+shift+escape", "linux"), "Alt + Shift + Esc");
assert.equal(keycapLabel("super+space", "linux"), "Super + Space");
assert.equal(keycapLabel("meta+space", "windows"), "Windows + Space");

console.log("keyboard: all assertions passed");
