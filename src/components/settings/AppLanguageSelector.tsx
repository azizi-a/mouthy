import React, { useEffect, useState } from "react";
import { locale } from "@tauri-apps/plugin-os";
import { useTranslation } from "react-i18next";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import {
  SUPPORTED_LANGUAGES,
  getSupportedLanguage,
  type SupportedLanguageCode,
} from "../../i18n";
import { useSettings } from "@/hooks/useSettings";

interface AppLanguageSelectorProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const AppLanguageSelector: React.FC<AppLanguageSelectorProps> =
  React.memo(({ descriptionMode = "tooltip", grouped = false }) => {
    const { t, i18n } = useTranslation();
    const { settings, updateSetting } = useSettings();

    const currentLanguage = (getSupportedLanguage(settings?.app_language) ||
      i18n.language) as SupportedLanguageCode;

    // The system's language first, then the usual order.
    const [systemLanguage, setSystemLanguage] = useState<string | null>(null);
    useEffect(() => {
      locale()
        .then((code) => setSystemLanguage(getSupportedLanguage(code)))
        .catch(() => setSystemLanguage(null));
    }, []);
    const languages = [
      ...SUPPORTED_LANGUAGES.filter((lang) => lang.code === systemLanguage),
      ...SUPPORTED_LANGUAGES.filter((lang) => lang.code !== systemLanguage),
    ];

    const languageOptions = languages.map((lang) => ({
      value: lang.code,
      label: `${lang.nativeName} (${lang.name})`,
    }));

    const handleLanguageChange = (langCode: string) => {
      i18n.changeLanguage(langCode);
      updateSetting("app_language", langCode);
    };

    return (
      <SettingContainer
        title={t("appLanguage.title")}
        description={t("appLanguage.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      >
        <Dropdown
          options={languageOptions}
          selectedValue={currentLanguage}
          onSelect={handleLanguageChange}
          searchPlaceholder={t("appLanguage.search")}
        />
      </SettingContainer>
    );
  });

AppLanguageSelector.displayName = "AppLanguageSelector";
