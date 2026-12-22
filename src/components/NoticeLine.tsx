import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { CircleAlert } from "lucide-react";
import { commands, type OverlayView } from "@/bindings";

interface NoticeLineProps {
  /** Opens the Models page; left out where it is already open. */
  onOpenModels?: () => void;
}

/**
 * The last read that failed. The overlay shows it for a few seconds, or not
 * at all with Overlay set to None, so it stays here until it is dismissed or
 * a read plays audio.
 */
const NoticeLine: React.FC<NoticeLineProps> = ({ onOpenModels }) => {
  const { t } = useTranslation();
  const [notice, setNotice] = useState<OverlayView | null>(null);

  useEffect(() => {
    // An event can overtake the fetch, which is then out of date.
    let heard = false;
    const unlisten = listen<OverlayView | null>(
      "notice-changed",
      ({ payload }) => {
        heard = true;
        setNotice(payload);
      },
    );
    commands
      .getNotice()
      .then((current) => {
        if (!heard) setNotice(current);
      })
      .catch((e) => console.warn("Failed to fetch the notice:", e));
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  const title =
    notice?.kind === "model-missing"
      ? t("notices.modelMissing")
      : t("notices.speechFailed");
  const message = notice?.kind === "error" ? notice.message : null;

  return (
    <>
      {/* In place before any notice, so screen readers announce a new one. */}
      <p className="sr-only" aria-live="polite">
        {notice && (message ? `${title}: ${message}` : title)}
      </p>
      {notice && (
        <div className="w-full rounded-lg border border-error/40 bg-error-wash px-3 py-2.5">
          <div className="flex items-center gap-3">
            <div className="flex min-w-0 flex-1 items-start gap-3">
              <CircleAlert className="h-5 w-5 shrink-0 text-error" />
              <div className="min-w-0 flex-1 text-sm leading-5">
                <p className="font-medium">{title}</p>
                {message && (
                  <p
                    className="line-clamp-3 break-words select-text"
                    title={message}
                  >
                    {message}
                  </p>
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
                onClick={() => commands.dismissNotice(notice)}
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
