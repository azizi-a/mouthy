import assert from "node:assert/strict";
import {
  bindingKeys,
  getKeyName,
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
// A key's side is not printed; fn and function keys keep their case.
assert.deepEqual(keycapLabels("option_left+command_right+f5", "macos"), [
  "⌥",
  "⌘",
  "F5",
]);
assert.deepEqual(keycapLabels("fn", "macos"), ["fn"]);
assert.deepEqual(keycapLabels("super+space", "linux"), ["⊞", "Space"]);

assert.equal(keycapLabel("option+shift+escape", "macos"), "⌥ ⇧ Esc");
assert.equal(keycapLabel("alt+shift+escape", "linux"), "Alt + Shift + Esc");

console.log("keyboard: all assertions passed");
