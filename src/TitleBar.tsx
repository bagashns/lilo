import React, { useEffect, useState } from "react";
import { useTranslation } from "./shared/i18n";
import { Copy, Minus, Moon, PanelLeft, Square, Sun, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { applyTheme, useSettings } from "./shared/store";
import "./shared/colors.css";
import "./TitleBar.css";

/** Flips between light and dark. "System" counts as whatever Windows shows. */
const ThemeToggle: React.FC = () => {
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
      className="ttheme"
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

/** Lilo's own title bar. */
const TitleBar: React.FC<{ onToggleSidebar: () => void }> = ({
  onToggleSidebar,
}) => {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    // Full-height screens subtract this.
    const style = document.documentElement.style;
    style.setProperty("--titlebar", "40px");
    const window = getCurrentWindow();
    const sync = () =>
      window.isMaximized().then((value) => setMaximized(Boolean(value)));
    sync();
    const unlisten = window.onResized(sync);
    return () => {
      style.removeProperty("--titlebar");
      unlisten.then((stop) => stop());
    };
  }, []);

  const maximizeLabel = maximized
    ? t("lilo.window.restore")
    : t("lilo.window.maximize");

  return (
    <div
      className="titlebar"
      data-tauri-drag-region
    >
      <button
        type="button"
        className="tside"
        aria-label={t("lilo.window.sidebar")}
        title={t("lilo.window.sidebar")}
        onClick={onToggleSidebar}
      >
        <PanelLeft size={18} aria-hidden="true" />
      </button>
      <div className="tdrag" data-tauri-drag-region />
      <ThemeToggle />
      <button
        type="button"
        aria-label={t("lilo.window.minimize")}
        onClick={() => getCurrentWindow().minimize()}
      >
        <Minus size={16} aria-hidden="true" />
      </button>
      <button
        type="button"
        aria-label={maximizeLabel}
        onClick={() => getCurrentWindow().toggleMaximize()}
      >
        {maximized ? (
          <Copy size={14} aria-hidden="true" />
        ) : (
          <Square size={13} aria-hidden="true" />
        )}
      </button>
      <button
        type="button"
        className="tclose"
        aria-label={t("lilo.window.close")}
        // Goes through the normal close request, so Lilo stays in the tray.
        onClick={() => getCurrentWindow().close()}
      >
        <X size={17} aria-hidden="true" />
      </button>
    </div>
  );
};

export default TitleBar;
