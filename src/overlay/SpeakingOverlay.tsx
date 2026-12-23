import { emitTo, listen } from "@tauri-apps/api/event";
import { CircleAlert, X } from "lucide-react";
import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import "./SpeakingOverlay.css";
import {
  commands,
  type OverlayView,
  type ShownOverlay,
  type SpeechProgress,
} from "@/bindings";
import { syncLanguageFromSettings } from "@/i18n";

/** How long the fade-out runs before the window hides (overlay.rs). */
const FADE_MS = 300;

const Bars: React.FC = () => (
  <span className="ov-bars" aria-hidden="true">
    <i />
    <i />
    <i />
    <i />
  </span>
);

const SpeakingOverlay: React.FC = () => {
  const { t } = useTranslation();
  const [shown, setShown] = useState<ShownOverlay | null>(null);
  const [visible, setVisible] = useState(false);
  // The piece being spoken (read-along): the user's text, so it is dropped
  // at every show and once the overlay has faded out.
  const [progress, setProgress] = useState<SpeechProgress | null>(null);

  useEffect(() => {
    // A show resolves asynchronously; drop it if a later show or hide
    // overtook it, and a fade-out's clear if a show came after it.
    let latest = 0;
    const show = listen<ShownOverlay>("show-overlay", async ({ payload }) => {
      const seq = ++latest;
      setProgress(null);
      // In the app's language from the first frame, as before read-along.
      await syncLanguageFromSettings();
      if (seq !== latest) return;
      setShown(payload);
      setVisible(true);
    });
    const hide = listen("hide-overlay", () => {
      const seq = ++latest;
      setVisible(false);
      setTimeout(() => {
        if (seq === latest) setProgress(null);
      }, FADE_MS);
    });
    const spoken = listen<SpeechProgress>("speech-progress", ({ payload }) =>
      setProgress(payload),
    );
    return () => {
      show.then((unlisten) => unlisten());
      hide.then((unlisten) => unlisten());
      spoken.then((unlisten) => unlisten());
    };
  }, []);

  if (!shown) return null;
  const { view, panel } = shown;

  const failed = view.kind === "error" || view.kind === "model-missing";
  const title =
    view.kind === "model-missing"
      ? t("notices.modelMissing")
      : t("notices.cannotRead");
  const message =
    view.kind === "error"
      ? `${t("notices.cannotRead")}: ${view.message}`
      : view.kind === "model-missing"
        ? t("notices.modelMissing")
        : view.kind === "clipboard-empty"
          ? t("overlay.clipboardEmpty")
          : view.kind === "clipboard-secret"
            ? t("overlay.clipboardSecret")
            : view.kind === "nothing-to-speak"
              ? t("overlay.nothingToSpeak")
              : t("overlay.nothingSelected");
  const dismiss = () => {
    commands.stopSpeaking();
    // Also the notice Settings and the tray show for the same failure.
    if (failed) commands.dismissNotice(view);
  };
  const openSettings = async () => {
    if (view.kind === "model-missing") {
      await emitTo("main", "show-section", "models");
    }
    await commands.showMainWindowCommand();
  };

  const openButton = failed && (
    <button className="ov-button" onClick={openSettings}>
      {t(
        view.kind === "model-missing"
          ? "notices.openModels"
          : "notices.openSettings",
      )}
    </button>
  );
  const closeButton = (
    <button
      className="ov-close"
      aria-label={t(view.kind === "speaking" ? "tray.stop" : "overlay.dismiss")}
      onClick={dismiss}
    >
      <X size={12} strokeWidth={2.5} />
    </button>
  );

  // Clamped text is keyed: WebKitGTK may keep painting a reused element's old words.
  if (panel) {
    return (
      <div className={`ov-stage${visible ? " visible" : ""}`}>
        {view.kind === "speaking" ? (
          // No live region: the text is being read aloud already.
          <div className="ov-panel">
            <div className="ov-head">
              <Bars />
              <span className="ov-fill" />
              {progress && progress.total > 1 && (
                <span className="ov-count">
                  {t("overlay.progress", {
                    index: progress.index,
                    total: progress.total,
                  })}
                </span>
              )}
              {closeButton}
            </div>
            {progress ? (
              <p key={progress.index} className="ov-read" dir="auto">
                {progress.text}
              </p>
            ) : (
              <p className="ov-read waiting">{t("overlay.speaking")}</p>
            )}
          </div>
        ) : (
          <div className="ov-panel failed" role="status">
            <div className="ov-head">
              <CircleAlert className="ov-icon" size={16} aria-hidden="true" />
              <span className="ov-title">{title}</span>
              <span className="ov-fill" />
              {closeButton}
            </div>
            {view.kind === "error" && (
              <p key={view.message} className="ov-why" dir="auto">
                {view.message}
              </p>
            )}
            <div className="ov-foot">{openButton}</div>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className={`ov-stage${visible ? " visible" : ""}`}>
      <div className={`ov-card ${view.kind}`} role="status">
        {view.kind === "speaking" ? (
          <>
            <Bars />
            <span className="ov-text">{t("overlay.speaking")}</span>
          </>
        ) : (
          <span key={message} className="ov-text">
            {message}
          </span>
        )}
        {openButton}
        {closeButton}
      </div>
    </div>
  );
};

export default SpeakingOverlay;
