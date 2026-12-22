import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fold } from "./search";
import {
  blendLabel,
  blendPercents,
  genderOf,
  groupVoices,
  languageOf,
  sharedNames,
  voiceLabel,
  voiceName,
} from "./voiceName";

// Every voice the catalog downloads, read from the catalog itself.
const catalog = readFileSync(
  new URL("../../../src-tauri/src/tts/catalog.rs", import.meta.url),
  "utf8",
);
const voicesBlock = catalog.slice(
  catalog.indexOf("const VOICES"),
  catalog.indexOf("];", catalog.indexOf("const VOICES")),
);
const ids = [...voicesBlock.matchAll(/\("([a-z][fm]_[a-z0-9]+)",/g)].map(
  (m) => m[1],
);
assert.equal(ids.length, 54);

for (const id of ids) {
  const name = voiceName(id);
  assert.equal(name, id[3].toUpperCase() + id.slice(4), id);
  assert.notEqual(languageOf(id), null, id);
  assert.equal(genderOf(id), id[1] === "f" ? "female" : "male", id);
}
assert.equal(voiceName("bf_emma"), "Emma");
assert.equal(voiceName("zf_xiaoxiao"), "Xiaoxiao");
assert.equal(languageOf("pf_dora"), "brazilianPortuguese");

// The names the catalog repeats across languages, never within one.
assert.deepEqual([...sharedNames(ids)].sort(), [
  "am_santa",
  "ef_dora",
  "em_alex",
  "em_santa",
  "hf_alpha",
  "jf_alpha",
  "pf_dora",
  "pm_alex",
  "pm_santa",
]);
const shared = sharedNames(ids);
const english = (l: string) =>
  ({
    spanish: "Spanish",
    brazilianPortuguese: "Brazilian Portuguese",
    britishEnglish: "British English",
  })[l] ?? l;
assert.equal(voiceLabel("ef_dora", shared, english), "Dora (Spanish)");
assert.equal(voiceLabel("bm_lewis", shared, english), "Lewis");

// Ids that are not Kokoro-style are shown as they are and name no language.
for (const id of ["BF_EMMA", "af-heart", "en-us-amy"]) {
  assert.equal(voiceName(id), id);
  assert.equal(languageOf(id), null);
  assert.equal(genderOf(id), null);
}
// A blend spec typed as a voice is shown as typed; it reads in its first
// voice's language, as the engine does.
assert.equal(
  voiceName("bm_lewis(70)+bm_george(30)"),
  "bm_lewis(70)+bm_george(30)",
);
assert.equal(languageOf("bm_lewis(70)+bm_george(30)"), "britishEnglish");

// Blends: whole percentages that sum to 100, as the rows show them.
const name = (id: string) => voiceLabel(id, shared, english);
const lewisGeorge = [
  { id: "bm_lewis", share: 0.7 },
  { id: "bm_george", share: 0.3 },
];
assert.equal(
  blendLabel(blendPercents(lewisGeorge), name),
  "Lewis 70% + George 30%",
);
assert.deepEqual(
  blendPercents([
    { id: "bm_lewis", share: 0.75 },
    { id: "bm_george", share: 0.25 },
  ]),
  [
    { id: "bm_lewis", percent: 75 },
    { id: "bm_george", percent: 25 },
  ],
);
assert.deepEqual(
  blendPercents([
    { id: "bm_lewis", share: 1 / 3 },
    { id: "bm_george", share: 2 / 3 },
  ]).map((p) => p.percent),
  [33, 67],
);
assert.deepEqual(
  blendPercents([
    { id: "bm_lewis", share: 1 / 3 },
    { id: "bm_george", share: 1 / 3 },
    { id: "bf_emma", share: 1 / 3 },
  ]).map((p) => p.percent),
  [34, 33, 33],
);
// The same voice twice is one voice with both shares.
assert.deepEqual(
  blendPercents([
    { id: "bm_lewis", share: 0.5 },
    { id: "bm_lewis", share: 0.5 },
  ]),
  [{ id: "bm_lewis", percent: 100 }],
);
assert.equal(
  blendLabel(
    blendPercents([
      { id: "ef_dora", share: 0.5 },
      { id: "pf_dora", share: 0.5 },
    ]),
    name,
  ),
  "Dora (Spanish) 50% + Dora (Brazilian Portuguese) 50%",
);

assert.equal(fold("Español"), "espanol");
assert.equal(fold("FRANÇAIS"), "francais");

// Grouping: installed languages first, English leading each part; Female then
// Male; names A–Z; ids naming no language last.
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
    key: "britishEnglish",
    genders: [
      { gender: "female", ids: ["bf_alice", "bf_emma"] },
      { gender: "male", ids: ["bm_lewis"] },
    ],
  },
  {
    key: "spanish",
    genders: [
      { gender: "female", ids: ["ef_dora"] },
      { gender: "male", ids: ["em_alex"] },
    ],
  },
  { key: "americanEnglish", genders: [{ gender: "female", ids: ["af_sky"] }] },
  { key: "other", genders: [{ gender: null, ids: ["af-heart"] }] },
]);

console.log("voiceName: all assertions passed");
