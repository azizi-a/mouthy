import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { CircleAlert } from "lucide-react";
import i18n from "@/i18n";
import { commands, type OverlayView } from "@/bindings";

interface NoticeLineProps {
  /** Opens the Models page; left out where it is already open. */
  onOpenModels?: () => void;
  /** Takes keyboard focus before the line goes. */
  onDismiss: () => void;
}

const describe = (notice: OverlayView, t: (key: string) => string) => ({
  title:
    notice.kind === "model-missing"
      ? t("notices.modelMissing")
      : t("notices.cannotRead"),
  message: notice.kind === "error" ? notice.message : null,
});

/**
 * Why Mouthy can't read: the last read failed, or the voice chosen cannot
 * read. The overlay shows it for a few seconds, or not at all with Overlay
 * set to None, so it stays here until it is dismissed, a read plays audio or,
 * for the voice, a change makes it read.
 */
const NoticeLine: React.FC<NoticeLineProps> = ({ onOpenModels, onDismiss }) => {
  const { t } = useTranslation();
  const [notice, setNotice] = useState<OverlayView | null>(null);
  // Written when a notice arrives, not on render, so a change of app
  // language does not read it out again.
  const [spoken, setSpoken] = useState("");

  useEffect(() => {
    const show = (next: OverlayView | null) => {
      setNotice(next);
      const words = next && describe(next, i18n.t);
      setSpoken(
        words ? [words.title, words.message].filter(Boolean).join(": ") : "",
      );
    };
    // An event can overtake the fetch, which is then out of date.
    let heard = false;
    const unlisten = listen<OverlayView | null>(
      "notice-changed",
      ({ payload }) => {
        heard = true;
        show(payload);
      },
    );
    commands
      .getNotice()
      .then((current) => {
        if (!heard) show(current);
      })
      .catch((e) => console.warn("Failed to fetch the notice:", e));
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  const words = notice && describe(notice, t);

  return (
    <>
      {/* In place before any notice, so screen readers announce a new one;
          the visible words below are hidden from them so it is read once. */}
      <p className="sr-only" aria-live="polite">
        {spoken}
      </p>
      {notice && words && (
        <div className="w-full rounded-lg border border-error/40 bg-error-wash px-3 py-2.5">
          <div className="flex items-center gap-3">
            <div
              className="flex min-w-0 flex-1 items-start gap-3"
              aria-hidden="true"
            >
              <CircleAlert className="h-5 w-5 shrink-0 text-error" />
              <div className="min-w-0 flex-1 text-sm leading-5">
                <p className="font-medium">{words.title}</p>
                {words.message && (
                  <p className="break-words select-text">{words.message}</p>
                )}
              </div>
            </div>
            <div className="flex shrink-0 items-center gap-1">
              {notice.kind === "model-missing" && onOpenModels && (
                <button
                  type="button"
                  tabIndex={0}
                  onClick={onOpenModels}
                  className="cursor-pointer whitespace-nowrap rounded-lg border border-line bg-wash px-3 py-1 text-sm font-medium hover:border-error focus:outline-none focus-visible:ring-1 focus-visible:ring-error"
                >
                  {t("notices.openModels")}
                </button>
              )}
              <button
                type="button"
                tabIndex={0}
                onClick={() => {
                  onDismiss();
                  commands.dismissNotice(notice);
                }}
                className="cursor-pointer whitespace-nowrap rounded-lg px-2.5 py-1 text-sm font-medium hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-error"
              >
                {t("notices.dismiss")}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
};

export default NoticeLine;
