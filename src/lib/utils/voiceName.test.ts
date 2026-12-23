import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fold } from "./search";
import {
  blendLabel,
  blendPercents,
  genderOf,
  groupHeading,
  groupVoices,
  languageOf,
  sharedNames,
  voiceLabel,
  voiceName,
} from "./voiceName";

// Every voice the catalog downloads, read from the catalog itself.
const source = (path: string) =>
  readFileSync(
    new URL(`../../../src-tauri/src/${path}`, import.meta.url),
    "utf8",
  );
const catalog = source("tts/catalog.rs");
const voicesBlock = catalog.slice(
  catalog.indexOf("const VOICES"),
  catalog.indexOf("];", catalog.indexOf("const VOICES")),
);
const ids = [...voicesBlock.matchAll(/\("([a-z][fm]_[a-z0-9]+)",/g)].map(
  (m) => m[1],
);
assert.equal(ids.length, 54);

// Shared with catalog.rs's tests, so the tray names voices as Settings does.
const rows = (path: string) =>
  source(path)
    .split("\n")
    .filter((line) => line && !line.startsWith("#"))
    .map((line) => line.split("\t"));
const names = rows("tts/fixtures/voice-names.tsv");
assert.deepEqual(
  names.filter(([, , , note]) => note.startsWith("catalog")).map(([id]) => id),
  ids,
);
for (const [id, name, language] of names) {
  assert.equal(voiceName(id), name, id);
  assert.equal(languageOf(id) ?? "-", language, id);
}
assert.deepEqual(
  [...sharedNames(ids)].sort(),
  names
    .filter(([, , , note]) => note.includes("shared"))
    .map(([id]) => id)
    .sort(),
);
for (const id of ids) {
  assert.equal(genderOf(id), id[1] === "f" ? "female" : "male", id);
}
for (const id of ["BF_EMMA", "af-heart", "en-us-amy"]) {
  assert.equal(genderOf(id), null);
}

const shared = sharedNames(ids);
const english = JSON.parse(
  readFileSync(
    new URL("../../i18n/locales/en/translation.json", import.meta.url),
    "utf8",
  ),
);
const languages = english.settings.models.voices.language as Record<
  string,
  string
>;
const name = (id: string) =>
  voiceLabel(id, shared, (language) => languages[language]);
assert.equal(name("ef_dora"), "Dora (Spanish)");
assert.equal(name("bm_lewis"), "Lewis");

// Blends: whole percentages that sum to 100, from the shares the backend
// sends, worded as the tray words them.
for (const [spec, shares, voices] of rows("tts/fixtures/blend-labels.tsv")) {
  const parts = shares.split(", ").map((part) => {
    const [id, share] = part.split(" ");
    return { id, share: Number(share) };
  });
  assert.equal(blendLabel(blendPercents(parts), name), voices, spec);
}

assert.equal(fold("Español"), "espanol");
assert.equal(fold("FRANÇAIS"), "francais");

// Grouping: one group per language and gender; installed languages first,
// English leading each part; Female then Male; names A–Z; ids naming no
// language last.
const installed = new Set(["ef_dora", "bm_lewis"]);
const groups = groupVoices(
  [
    "em_alex",
    "af_sky",
    "bm_lewis",
    "ef_dora",
    "bf_emma",
    "bf_alice",
    "af-heart",
  ],
  languageOf,
  (id) => installed.has(id),
);
assert.deepEqual(groups, [
  {
    language: "britishEnglish",
    gender: "female",
    ids: ["bf_alice", "bf_emma"],
  },
  { language: "britishEnglish", gender: "male", ids: ["bm_lewis"] },
  { language: "spanish", gender: "female", ids: ["ef_dora"] },
  { language: "spanish", gender: "male", ids: ["em_alex"] },
  { language: "americanEnglish", gender: "female", ids: ["af_sky"] },
  { language: "other", gender: null, ids: ["af-heart"] },
]);

// Headings in English, through the strings Settings shows.
const t = (key: string, values: Record<string, string> = {}) => {
  const text = key
    .split(".")
    .reduce((node, part) => node?.[part], english) as unknown;
  assert.equal(typeof text, "string", key);
  return (text as string).replace(/{{(\w+)}}/g, (_, name) => values[name]);
};
assert.deepEqual(
  groups.map((group) => groupHeading(group, t)),
  [
    "British English Female",
    "British English Male",
    "Spanish Female",
    "Spanish Male",
    "American English Female",
    "Other",
  ],
);
// A language the backend gives for an id with no gender: the language alone.
assert.equal(
  groupHeading({ language: "japanese", gender: null, ids: ["JF_ALPHA"] }, t),
  "Japanese",
);

console.log("voiceName: all assertions passed");
