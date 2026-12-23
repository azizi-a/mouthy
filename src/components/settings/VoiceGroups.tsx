import React from "react";
import { useTranslation } from "react-i18next";
import { groupHeading, type VoiceGroup } from "@/lib/utils/voiceName";

interface VoiceGroupsProps {
  groups: VoiceGroup[];
  /** One voice's row. */
  row: (id: string) => React.ReactNode;
  /** Headings stay in view inside a scroll box, as rows carry no language. */
  sticky?: boolean;
}

/**
 * Voices under one heading per language and gender, as the Speech picker and
 * the Models page both list them. Rows are indented one step so the headings
 * stand out; headings and rows are siblings, so the parent's `divide-y` draws
 * every line full width.
 */
export const VoiceGroups: React.FC<VoiceGroupsProps> = ({
  groups,
  row,
  sticky = false,
}) => {
  const { t } = useTranslation();
  return (
    <>
      {groups.flatMap((group) => [
        <h4
          key={`${group.language}:${group.gender}`}
          className={`px-4 pt-3 pb-1.5 text-xs font-medium text-ink-2 ${sticky ? "sticky top-0 z-10 bg-background" : ""}`}
        >
          {groupHeading(group, t)}
        </h4>,
        ...group.ids.map((id) => (
          <div key={id} className="pl-4">
            {row(id)}
          </div>
        )),
      ])}
    </>
  );
};
