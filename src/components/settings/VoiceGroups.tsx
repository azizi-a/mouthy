import React from "react";
import { useTranslation } from "react-i18next";
import { groupHeading, type VoiceGroup } from "@/lib/utils/voiceName";

interface VoiceGroupsProps {
  groups: VoiceGroup[];
  /** A keyed row for one voice. */
  row: (id: string) => React.ReactNode;
}

/**
 * Voices under one heading per language and gender, as the Speech picker and
 * the Models page both list them. Headings and rows are siblings, so the
 * parent's `divide-y` draws every line.
 */
export const VoiceGroups: React.FC<VoiceGroupsProps> = ({ groups, row }) => {
  const { t } = useTranslation();
  return (
    <>
      {groups.flatMap((group) => [
        <h4
          key={`${group.language}:${group.gender}`}
          className="px-4 pt-3 pb-1.5 text-xs font-medium text-ink-2 uppercase tracking-wide"
        >
          {groupHeading(group, t)}
        </h4>,
        ...group.ids.map(row),
      ])}
    </>
  );
};
