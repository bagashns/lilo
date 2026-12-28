import React, { useEffect, useState } from "react";
import { useTranslation } from "./shared/i18n";
import { Copy, Minus, Square, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FoldIcon } from "./shared/icons";
import { Logo } from "./shared/Logo";
import { ThemeToggle } from "./ThemeToggle";
import "./shared/colors.css";
import "./TitleBar.css";

/** Lilo's own title bar. */
const TitleBar: React.FC<{ collapsed: boolean; onFold: () => void }> = ({
  collapsed,
  onFold,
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
        className="tround tfold"
        aria-label={t("lilo.window.sidebar")}
        aria-expanded={!collapsed}
        title={t("lilo.window.sidebar")}
        onClick={onFold}
      >
        <FoldIcon size={20} />
      </button>
      <div className="tbrand" data-tauri-drag-region>
        <Logo height={18} />
        lilo
      </div>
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
