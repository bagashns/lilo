import React, { useEffect, useState } from "react";
import { Moon, Sun } from "lucide-react";
import { useTranslation } from "./shared/i18n";
import { applyTheme, useSettings } from "./shared/store";

/** Flips between light and dark. "System" counts as whatever Windows shows. */
export const ThemeToggle: React.FC = () => {
  const { t } = useTranslation();
  const { settings, change } = useSettings();
  const [systemDark, setSystemDark] = useState(
    () => window.matchMedia("(prefers-color-scheme: dark)").matches,
  );

  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const sync = () => setSystemDark(query.matches);
    query.addEventListener("change", sync);
    return () => query.removeEventListener("change", sync);
  }, []);

  const theme = settings?.theme ?? "system";
  const dark = theme === "system" ? systemDark : theme === "dark";
  const label = dark ? t("lilo.window.light") : t("lilo.window.dark");

  return (
    <button
      type="button"
      className="tround ttheme"
      aria-label={label}
      title={label}
      onClick={() => {
        const next = dark ? "light" : "dark";
        applyTheme(next);
        change({ theme: next });
      }}
    >
      {dark ? (
        <Sun key="sun" size={16} aria-hidden="true" />
      ) : (
        <Moon key="moon" size={16} aria-hidden="true" />
      )}
    </button>
  );
};
