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
  groupLanguage,
  groupVoices,
  languageOf,
  voiceName,
  type VoiceGroup,
} from "@/lib/utils/voiceName";
import { OtherVoice } from "./OtherVoice";
import { VoiceBlend } from "./VoiceBlend";
import { VoiceGroups } from "./VoiceGroups";
import { VoiceRow } from "./VoiceRow";

type VoiceIds =
  | { status: "loading" }
  | { status: "ok"; ids: string[] }
  | { status: "error"; error: string };

// One line per placeholder, as tall as a voice row.
const Skeleton: React.FC = () => (
  <div className="divide-y divide-line animate-pulse">
    {[0, 1, 2].map((row) => (
      <div
        key={row}
        className="px-4 p-2 min-h-12 flex items-center justify-between gap-4"
      >
        <div className="flex items-center gap-2">
          <div className="h-3.5 w-20 rounded bg-line" />
          <div className="h-3 w-16 rounded bg-wash" />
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

  const row = (id: string, key: string) => {
    const file = fileOf(id);
    return (
      <VoiceRow
        key={key}
        id={id}
        file={file}
        active={inUse(id)}
        labelInstalled={showUninstalled}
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
  // Every word typed must match the voice's language, the start of its
  // gender ("male" is not in "female"), its name or its id.
  const words = fold(query).split(/\s+/).filter(Boolean);
  const keeps = ({ language, gender }: VoiceGroup, id: string) =>
    words.every(
      (word) =>
        fold(groupLanguage(language, t)).includes(word) ||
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
            ids: group.ids.filter((id) => keeps(group, id)),
          }))
          .filter(({ ids }) => ids.length > 0)
      : listed;
  const shownCount = shown.reduce((sum, { ids }) => sum + ids.length, 0);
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
        // Room above a focused row for the sticky heading.
        <div className="max-h-[400px] overflow-y-auto scroll-pt-9 divide-y divide-line">
          <VoiceGroups groups={shown} row={(id) => row(id, id)} sticky />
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
