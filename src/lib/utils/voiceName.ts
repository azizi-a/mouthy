/**
 * How a voice is shown. Display only: the id (`bf_emma`) stays what is
 * stored, typed after `--voice` and logged.
 */
import type { VoiceLanguage } from "@/bindings";

// Catalog-style ids only: stricter than `VoiceLanguage::of` in catalog.rs,
// which takes any id's first letter in either case.
const LANGUAGES: Record<string, VoiceLanguage> = {
  a: "americanEnglish",
  b: "britishEnglish",
  j: "japanese",
  z: "mandarin",
  e: "spanish",
  f: "french",
  h: "hindi",
  i: "italian",
  p: "brazilianPortuguese",
};

const CATALOG_ID = /^([a-z])([fm])_([a-z0-9]+)$/;

/** The language a Kokoro-style id (`bf_emma`) names, if it is one. */
export const languageOf = (id: string): VoiceLanguage | null =>
  /^[a-z][fm]_/.test(id) ? (LANGUAGES[id[0]] ?? null) : null;

/** The gender a Kokoro-style id's second letter gives, if it is one. */
export const genderOf = (id: string): "female" | "male" | null => {
  if (!languageOf(id)) return null;
  return id[1] === "f" ? "female" : "male";
};

/** `bf_emma` → "Emma"; any other id is shown as it is. Names are not translated. */
export const voiceName = (id: string): string => {
  const name = CATALOG_ID.exec(id)?.[3];
  return name ? name[0].toUpperCase() + name.slice(1) : id;
};

/** Ids among `known` whose name another of them shares ("Dora": `ef_dora`, `pf_dora`). */
export const sharedNames = (known: string[]): Set<string> => {
  const byName = new Map<string, Set<string>>();
  for (const id of known) {
    const name = voiceName(id);
    byName.set(name, (byName.get(name) ?? new Set()).add(id));
  }
  return new Set(
    [...byName.values()]
      .filter((ids) => ids.size > 1)
      .flatMap((ids) => [...ids]),
  );
};

/**
 * A voice outside a language heading: its name, with its language where
 * another known voice shares the name.
 */
export const voiceLabel = (
  id: string,
  shared: Set<string>,
  languageName: (language: VoiceLanguage) => string,
): string => {
  const language = languageOf(id);
  return shared.has(id) && language
    ? `${voiceName(id)} (${languageName(language)})`
    : voiceName(id);
};

/**
 * Each voice's whole-number share of a blend, one entry per voice in the
 * order first met. They sum to 100: the points rounding loses go to the
 * largest remainders, so a 1:1:1 blend reads 34 + 33 + 33.
 */
export const blendPercents = (
  parts: { id: string; share: number }[],
): { id: string; percent: number }[] => {
  const shares = new Map<string, number>();
  for (const { id, share } of parts)
    shares.set(id, (shares.get(id) ?? 0) + share);
  const total = [...shares.values()].reduce((sum, share) => sum + share, 0);
  if (total <= 0) return [...shares.keys()].map((id) => ({ id, percent: 0 }));
  const exact = [...shares].map(([id, share]) => ({
    id,
    exact: (share / total) * 100,
  }));
  const percents = exact.map(({ exact }) => Math.floor(exact));
  let left = 100 - percents.reduce((sum, p) => sum + p, 0);
  [...exact.keys()]
    .sort(
      (a, b) =>
        exact[b].exact - percents[b] - (exact[a].exact - percents[a]) || a - b,
    )
    .forEach((i) => {
      if (left-- > 0) percents[i] += 1;
    });
  return exact.map(({ id }, i) => ({ id, percent: percents[i] }));
};

/** A blend's voices and shares: "Lewis 70% + George 30%". */
export const blendLabel = (
  parts: { id: string; percent: number }[],
  label: (id: string) => string,
): string =>
  parts.map((part) => `${label(part.id)} ${part.percent}%`).join(" + ");

export type Gender = "female" | "male";

export interface VoiceGroup {
  /** A language, or "other" for ids that name none. */
  language: VoiceLanguage | "other";
  gender: Gender | null;
  /** By name; never empty. */
  ids: string[];
}

const ENGLISH: VoiceLanguage[] = ["britishEnglish", "americanEnglish"];

const byName = (a: string, b: string) =>
  voiceName(a).localeCompare(voiceName(b)) || a.localeCompare(b);

/**
 * Voices under one heading per language and gender: English first, then
 * languages in the order met, with those that have an installed voice ahead
 * of the rest and "other" last; Female then Male, names A–Z.
 */
export const groupVoices = (
  ids: string[],
  language: (id: string) => VoiceLanguage | null,
  installed: (id: string) => boolean,
): VoiceGroup[] => {
  const groups = new Map<VoiceGroup["language"], string[]>(
    ENGLISH.map((key) => [key, []]),
  );
  for (const id of ids) {
    const key = language(id) ?? "other";
    groups.set(key, [...(groups.get(key) ?? []), id]);
  }
  const listed = [...groups].filter(([, voices]) => voices.length > 0);
  const languages = listed.filter(([key]) => key !== "other");
  const ordered = [
    ...languages.filter(([, voices]) => voices.some(installed)),
    ...languages.filter(([, voices]) => !voices.some(installed)),
    ...listed.filter(([key]) => key === "other"),
  ];
  return ordered.flatMap(([key, voices]) =>
    (["female", "male", null] as const)
      .map((gender) => ({
        language: key,
        gender,
        ids: voices.filter((id) => genderOf(id) === gender).sort(byName),
      }))
      .filter((group) => group.ids.length > 0),
  );
};

/** i18next's `t`, as far as headings need it. */
type Translate = (key: string, values?: Record<string, string>) => string;

/** The language's name, or "Other" for ids that name none. */
export const groupLanguage = (
  language: VoiceGroup["language"],
  t: Translate,
): string =>
  language === "other"
    ? t("settings.speech.voice.otherGroup")
    : t(`settings.models.voices.language.${language}`);

/** "British English Female"; the language alone where the id gives no gender. */
export const groupHeading = (group: VoiceGroup, t: Translate): string =>
  group.gender
    ? t("settings.models.voices.group", {
        language: groupLanguage(group.language, t),
        gender: t(`settings.models.voices.${group.gender}`),
      })
    : groupLanguage(group.language, t);
