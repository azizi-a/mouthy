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
import {
  groupVoices,
  languageOf,
  voiceName,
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
  const shareOf = (id: string) => {
    const part = parts.find((p) => p.id === id);
    return blended && part ? Math.round(part.share * 100) : undefined;
  };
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
  // The filter keeps a whole language when its heading matches, else the
  // voices whose name or id does.
  const needle = query.trim().toLocaleLowerCase();
  const matches = (text: string) => text.toLocaleLowerCase().includes(needle);
  const shown = needle
    ? listed
        .map((group) =>
          matches(heading(group.key))
            ? group
            : {
                ...group,
                genders: group.genders
                  .map(({ gender, ids }) => ({
                    gender,
                    ids: ids.filter(
                      (id) => matches(voiceName(id)) || matches(id),
                    ),
                  }))
                  .filter(({ ids }) => ids.length > 0),
              },
        )
        .filter((group) => group.genders.length > 0)
    : listed;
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
        </div>
      )}
      {shown.length > 0 ? (
        <div className="max-h-[400px] overflow-y-auto">
          {shown.map((group) => (
            <div key={group.key}>
              <div className="sticky top-0 z-10 px-4 py-1.5 bg-background border-b border-line">
                <h4 className="text-xs font-medium text-ink-2 uppercase tracking-wide">
                  {heading(group.key)}
                </h4>
              </div>
              {group.genders.map(({ gender, ids }) => (
                <div key={gender ?? "none"}>
                  {gender && (
                    <h5 className="px-4 pt-2 pb-1 text-xs text-ink-2">
                      {t(`settings.models.voices.${gender}`)}
                    </h5>
                  )}
                  <div className="divide-y divide-line">
                    {ids.map((id) => row(id, id, true))}
                  </div>
                </div>
              ))}
            </div>
          ))}
        </div>
      ) : (
        !serverError && (
          <p className="px-4 py-3 text-xs text-ink-2">
            {needle && listed.length > 0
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
