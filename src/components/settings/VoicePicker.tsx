import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { emitTo } from "@tauri-apps/api/event";
import { commands, type ModelFile, type VoicePart } from "@/bindings";
import { useModelFiles } from "../../hooks/useModelFiles";
import { useSettings } from "../../hooks/useSettings";
import { Button } from "../ui/Button";
import { ResetButton } from "../ui/ResetButton";
import { SettingContainer } from "../ui/SettingContainer";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { Input } from "../ui/Input";
import { isComposingKeyEvent } from "@/lib/utils/keyboard";
import { fold } from "@/lib/utils/search";
import {
  blendPercents,
  groupVoices,
  languageOf,
  voiceName,
  type Gender,
  type VoiceGroup,
} from "@/lib/utils/voiceName";
import { OtherVoice } from "./OtherVoice";
import { VoiceBlend } from "./VoiceBlend";
import { VoiceRow } from "./VoiceRow";

type VoiceIds =
  | { status: "loading" }
  | { status: "ok"; ids: string[] }
  | { status: "error"; error: string };

const Skeleton: React.FC = () => (
  <div className="px-4 py-3 space-y-3 animate-pulse">
    {[0, 1, 2].map((row) => (
      <div key={row} className="flex items-center justify-between gap-4">
        <div className="space-y-1.5">
          <div className="h-3.5 w-28 rounded bg-line" />
          <div className="h-3 w-44 rounded bg-wash" />
        </div>
        <div className="h-6 w-28 rounded-lg bg-wash" />
      </div>
    ))}
  </div>
);

interface VoicePickerProps {
  descriptionMode?: "inline" | "tooltip";
}

/** The Speech group's voice rows: in use, every voice by language, blend, other. */
export const VoicePicker: React.FC<VoicePickerProps> = ({
  descriptionMode = "tooltip",
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, resetSetting, isUpdating } = useSettings();
  const { list, downloaded, download, cancel } = useModelFiles();
  const usesServer = getSetting("tts_backend") === "http";
  const baseUrl = getSetting("tts_base_url");
  const voice = getSetting("tts_voice") ?? "";
  const [showUninstalled, setShowUninstalled] = useState(false);
  const [showOther, setShowOther] = useState(false);
  const [query, setQuery] = useState("");
  const [voiceIds, setVoiceIds] = useState<VoiceIds>({ status: "loading" });

  const catalog = list?.files.filter((file) => file.kind === "voice") ?? [];
  const installedKey = usesServer
    ? ""
    : catalog
        .filter((file) => file.installed)
        .map((file) => file.id)
        .join();

  // The server's voices, or every voice file here, catalog or not.
  useEffect(() => {
    let current = true;
    setVoiceIds({ status: "loading" });
    commands
      .fetchTtsVoices()
      .then((result) => {
        if (!current) return;
        setVoiceIds(
          result.status === "ok"
            ? { status: "ok", ids: result.data }
            : { status: "error", error: result.error },
        );
      })
      .catch((error) => {
        if (current) setVoiceIds({ status: "error", error: String(error) });
      });
    return () => {
      current = false;
    };
  }, [usesServer, baseUrl, installedKey]);

  const ids = voiceIds.status === "ok" ? voiceIds.ids : [];
  const serverError =
    usesServer && voiceIds.status === "error" ? voiceIds.error : undefined;
  const serverEmpty =
    usesServer && voiceIds.status === "ok" && ids.length === 0;

  // The backend parses the setting; a string it cannot parse is one opaque voice.
  const parts: VoicePart[] =
    list && list.voice_parts.length > 0
      ? list.voice_parts
      : voice
        ? [{ id: voice, share: 1 }]
        : [];
  const blended = parts.length > 1;
  const percents = new Map(
    blendPercents(parts).map(({ id, percent }) => [id, percent]),
  );
  const shareOf = (id: string) => (blended ? percents.get(id) : undefined);
  const inUse = (id: string) => parts.some((part) => part.id === id);

  const fileOf = (id: string): ModelFile | undefined =>
    usesServer ? undefined : catalog.find((file) => file.id === id);

  const row = (id: string, key: string, underHeading = false) => {
    const file = fileOf(id);
    return (
      <VoiceRow
        key={key}
        id={id}
        file={file}
        underHeading={underHeading}
        active={inUse(id)}
        share={shareOf(id)}
        downloaded={file ? downloaded(id) : undefined}
        onUse={() => updateSetting("tts_voice", id)}
        onDownload={() => download(id)}
        onCancel={() => cancel(id)}
      />
    );
  };

  const header = (
    <SettingContainer
      title={t("settings.speech.voice.title")}
      description={t("settings.speech.voice.description")}
      descriptionMode={descriptionMode}
      grouped={true}
    >
      <ResetButton
        onClick={() => resetSetting("tts_voice")}
        disabled={isUpdating("tts_voice")}
        ariaLabel={t("settings.speech.voice.reset")}
      />
    </SettingContainer>
  );

  const loading = !list || (usesServer && voiceIds.status === "loading");
  if (loading) {
    return (
      <>
        {header}
        <Skeleton />
      </>
    );
  }

  const noVoiceInstalled =
    !usesServer && !catalog.some((file) => file.installed);
  // With nothing installed, list every voice so there is something to download;
  // a running download stays listed so it can be followed and cancelled.
  const listUninstalled = showUninstalled || noVoiceInstalled;
  const listed = usesServer
    ? groupVoices(ids, languageOf, () => true)
    : groupVoices(
        catalog
          .filter(
            (file) => listUninstalled || file.installed || file.downloading,
          )
          .map((file) => file.id),
        (id) => fileOf(id)?.language ?? null,
        (id) => fileOf(id)?.installed ?? false,
      );
  const heading = (key: VoiceGroup["key"]) =>
    key === "other"
      ? t("settings.speech.voice.otherGroup")
      : t(`settings.models.voices.language.${key}`);
  // Every word typed must match the voice's language, the start of its
  // gender ("male" is not in "female"), its name or its id.
  const words = fold(query).split(/\s+/).filter(Boolean);
  const keeps = (key: VoiceGroup["key"], gender: Gender | null, id: string) =>
    words.every(
      (word) =>
        fold(heading(key)).includes(word) ||
        (gender !== null &&
          [fold(t(`settings.models.voices.${gender}`)), gender].some((g) =>
            g.startsWith(word),
          )) ||
        fold(voiceName(id)).includes(word) ||
        fold(id).includes(word),
    );
  const shown =
    words.length > 0
      ? listed
          .map((group) => ({
            ...group,
            genders: group.genders
              .map(({ gender, ids }) => ({
                gender,
                ids: ids.filter((id) => keeps(group.key, gender, id)),
              }))
              .filter(({ ids }) => ids.length > 0),
          }))
          .filter((group) => group.genders.length > 0)
      : listed;
  const shownCount = shown.reduce(
    (sum, group) =>
      sum + group.genders.reduce((n, { ids }) => n + ids.length, 0),
    0,
  );
  const otherOpen = showOther || serverError !== undefined || serverEmpty;

  return (
    <>
      {header}
      {parts.map((part) => row(part.id, `in-use-${part.id}`))}
      {!usesServer && (noVoiceInstalled || list.missing_model) && (
        <div className="px-4 p-2 flex items-center justify-between gap-4">
          <p className="text-xs text-ink-2">
            {list.missing_model
              ? t("settings.speech.voice.modelMissing")
              : t("settings.speech.voice.noneInstalled")}
          </p>
          <Button
            variant="primary-soft"
            size="sm"
            className="shrink-0"
            onClick={() => emitTo("main", "show-section", "models")}
          >
            {t("settings.speech.voice.openModels")}
          </Button>
        </div>
      )}
      {!usesServer && !noVoiceInstalled && (
        <ToggleSwitch
          checked={showUninstalled}
          onChange={setShowUninstalled}
          label={t("settings.speech.voice.showUninstalled.title")}
          description={t("settings.speech.voice.showUninstalled.description")}
          descriptionMode="tooltip"
          grouped={true}
        />
      )}
      {listed.length > 0 && (
        <div className="px-4 pt-1 pb-2">
          <Input
            type="text"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              // Escape clears the filter; with none it does nothing here.
              if (
                event.key !== "Escape" ||
                !query ||
                isComposingKeyEvent(event.nativeEvent)
              )
                return;
              event.preventDefault();
              event.stopPropagation();
              setQuery("");
            }}
            placeholder={t("settings.speech.voice.search")}
            aria-label={t("settings.speech.voice.search")}
            spellCheck={false}
            variant="compact"
            className="w-full"
          />
          <p className="sr-only" aria-live="polite">
            {words.length > 0 &&
              t("settings.speech.voice.shown", { count: shownCount })}
          </p>
        </div>
      )}
      {shown.length > 0 ? (
        <div className="max-h-[400px] overflow-y-auto">
          {shown.map((group) => (
            // A line between groups and between every subheading and row.
            <div
              key={group.key}
              className="border-t border-line first:border-t-0"
            >
              <div className="sticky top-0 z-10 px-4 py-1.5 bg-background border-b border-line">
                <h4 className="text-xs font-medium text-ink-2 uppercase tracking-wide">
                  {heading(group.key)}
                </h4>
              </div>
              <div className="divide-y divide-line">
                {group.genders.flatMap(({ gender, ids }) => [
                  gender && (
                    <h5
                      key={gender}
                      className="px-4 pt-2 pb-1 text-xs text-ink-2"
                    >
                      {t(`settings.models.voices.${gender}`)}
                    </h5>
                  ),
                  ...ids.map((id) => row(id, id, true)),
                ])}
              </div>
            </div>
          ))}
        </div>
      ) : (
        !serverError && (
          <p className="px-4 py-3 text-xs text-ink-2">
            {words.length > 0 && listed.length > 0
              ? t("settings.speech.voice.noMatch", { query: query.trim() })
              : serverEmpty
                ? t("settings.speech.voice.serverEmpty")
                : t("settings.speech.voice.noneListed")}
          </p>
        )
      )}
      {otherOpen ? (
        <OtherVoice voices={ids} error={serverError} />
      ) : (
        <div className="px-4 p-2">
          <Button variant="ghost" size="sm" onClick={() => setShowOther(true)}>
            {t("settings.speech.voice.other.show")}
          </Button>
        </div>
      )}
      <VoiceBlend
        parts={parts}
        candidates={ids}
        onEditOther={() => setShowOther(true)}
      />
    </>
  );
};
