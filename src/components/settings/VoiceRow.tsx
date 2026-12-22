import React from "react";
import { useTranslation } from "react-i18next";
import type { ModelFile } from "@/bindings";
import { genderOf, languageOf, voiceName } from "@/lib/utils/voiceName";
import { useSettings } from "../../hooks/useSettings";
import { useVoicePreview } from "../../hooks/useVoicePreview";
import { Button } from "../ui/Button";
import { FileRow, useMegabytes } from "./FileRow";

/** Preview, or Stop while `voice` is the one previewing. */
export const PreviewButton: React.FC<{ voice: string; disabled?: boolean }> = ({
  voice,
  disabled = false,
}) => {
  const { t } = useTranslation();
  const { active, preview, stop } = useVoicePreview();
  return active === voice ? (
    <Button variant="secondary" size="sm" onClick={stop}>
      {t("settings.speech.voice.stop")}
    </Button>
  ) : (
    <Button
      variant="secondary"
      size="sm"
      disabled={disabled}
      onClick={() => preview(voice)}
    >
      {t("settings.speech.voice.preview")}
    </Button>
  );
};

/** What `voice`'s preview is waiting for, or why it failed. */
export const PreviewNotice: React.FC<{ voice: string }> = ({ voice }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const { active, waiting, problem } = useVoicePreview();
  if (problem?.voice === voice) {
    return (
      <p className="text-xs text-error">
        {problem.problem.kind === "serverSlow"
          ? t("settings.speech.voice.serverSlow")
          : t("settings.speech.voice.previewFailed", {
              error: problem.problem.message,
            })}
      </p>
    );
  }
  if (active === voice && waiting && getSetting("tts_backend") === "http") {
    return (
      <p className="text-xs text-ink-2">
        {t("settings.speech.voice.waitingForServer")}
      </p>
    );
  }
  return null;
};

interface VoiceRowProps {
  id: string;
  /** The catalog file; unset for a server voice or a file outside the catalog. */
  file?: ModelFile;
  active: boolean;
  /** Percent of the selected blend this voice makes up; unset for one voice. */
  share?: number;
  downloaded?: number;
  /** Off where the row's voice is not what the engine in use would read. */
  previewable?: boolean;
  /** Under its language and gender headings, which the row then leaves out. */
  underHeading?: boolean;
  onUse?: () => void;
  onDownload?: () => void;
  onCancel?: () => void;
  onDelete?: () => void;
}

/** One voice, as the Speech picker and the Models page both show it. */
export const VoiceRow: React.FC<VoiceRowProps> = ({
  id,
  file,
  previewable = true,
  underHeading = false,
  ...props
}) => {
  const { t } = useTranslation();
  const megabytes = useMegabytes();
  const { active } = useVoicePreview();
  const language = !underHeading && (file?.language ?? languageOf(id));
  const gender = !underHeading && genderOf(id);
  let state: string | null = null;
  if (file) {
    state = file.installed
      ? t("settings.models.voices.installed")
      : t("settings.models.voices.notInstalled", {
          size: megabytes(file.size),
        });
  }
  const description = [
    language && t(`settings.models.voices.language.${language}`),
    gender && t(`settings.models.voices.${gender}`),
    state,
  ]
    .filter(Boolean)
    .join(" · ");
  // A voice file must be here; the preview command reports a missing model.
  const canPreview = previewable && (file?.installed ?? true);

  return (
    <FileRow
      name={voiceName(id)}
      detail={voiceName(id) === id ? undefined : id}
      file={file}
      description={description}
      highlighted={active === id}
      actions={canPreview && <PreviewButton voice={id} />}
      notice={<PreviewNotice voice={id} />}
      {...props}
    />
  );
};
