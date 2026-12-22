import React from "react";
import { useTranslation } from "react-i18next";
import { CapturedKeys, Keycaps } from "../shared/Keycaps";
import {
  bindingKeys,
  isOnlyModifiers,
  type OSType,
} from "../../lib/utils/keyboard";

const isActivationKey = (e: React.KeyboardEvent) =>
  e.key === "Enter" || e.key === " ";

/** A shortcut's keys; pressing them starts recording a new shortcut. */
export const ShortcutKeysButton: React.FC<{
  binding: string;
  osType: OSType;
  onRecord: () => void;
}> = ({ binding, osType, onRecord }) => {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      // WebKit focuses a clicked button only when it has a tabindex.
      tabIndex={0}
      className="group/keycaps cursor-pointer rounded-md p-1 focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      onClick={onRecord}
      // Enter and Space start recording on release: started on the press, the
      // recorder would see that key come up and could save it as the shortcut.
      onKeyDown={(e) => isActivationKey(e) && e.preventDefault()}
      onKeyUp={(e) => {
        if (!isActivationKey(e)) return;
        e.preventDefault();
        onRecord();
      }}
    >
      {binding ? (
        <Keycaps binding={binding} osType={osType} lift />
      ) : (
        <span className="text-sm text-ink-2">
          {t("settings.general.shortcut.unbound")}
        </span>
      )}
    </button>
  );
};

/** The keys held so far while recording, with a prompt while only modifiers are. */
export const ShortcutCapture = React.forwardRef<
  HTMLDivElement,
  { partial: string; osType: OSType }
>(({ partial, osType }, ref) => {
  const { t } = useTranslation();
  return (
    <div ref={ref} className="flex items-center gap-2 p-1">
      {isOnlyModifiers(bindingKeys(partial)) && (
        <span className="text-xs text-ink-2">
          {t("settings.general.shortcut.addKey")}
        </span>
      )}
      <CapturedKeys
        partial={partial}
        osType={osType}
        slotLabel={t("settings.general.shortcut.pressKeys")}
      />
    </div>
  );
});
ShortcutCapture.displayName = "ShortcutCapture";
