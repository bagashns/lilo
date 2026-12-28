import React, { useCallback, useState } from "react";
import { useTranslation } from "./shared/i18n";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./shared/colors.css";
import "./shared/base.css";
import "./App.css";
import { ActivityPage } from "./pages/Activity";
import { HomePage } from "./pages/Home";
import SettingsDialog from "./settings/Settings";
import "./settings/Settings.css";
import "./shared/motion.css";
import { TeachPage } from "./pages/Teach";
import { MemoryPage } from "./pages/Memory";
import {
  ActivityIcon,
  HomeIcon,
  MemoryIcon,
  SettingsIcon,
  TeachIcon,
} from "./shared/icons";
import { useLiloData } from "./shared/store";

const TABS = [
  { id: "home", Icon: HomeIcon },
  { id: "memory", Icon: MemoryIcon },
  { id: "teach", Icon: TeachIcon },
  { id: "activity", Icon: ActivityIcon },
] as const;
type Tab = (typeof TABS)[number]["id"];

/** Lilo's own window. */
const App: React.FC<{ collapsed: boolean }> = ({ collapsed }) => {
  const { t } = useTranslation();
  const [tab, setTab] = useState<Tab>("home");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const closeSettings = useCallback(() => setSettingsOpen(false), []);
  const { data, write } = useLiloData();
  const props = { data, write };

  return (
    <div className={`lilo ${collapsed ? "collapsed" : ""}`}>
      <aside className="lside">
        <nav>
          {TABS.map(({ id, Icon }) => (
            <button
              key={id}
              type="button"
              aria-pressed={tab === id}
              title={collapsed ? t(`lilo.tabs.${id}`) : undefined}
              onClick={() => setTab(id)}
            >
              <Icon size={20} />
              <span className="llabel">{t(`lilo.tabs.${id}`)}</span>
            </button>
          ))}
          <button
            type="button"
            title={collapsed ? t("lilo.tabs.settings") : undefined}
            onClick={() => setSettingsOpen(true)}
          >
            <SettingsIcon size={20} />
            <span className="llabel">{t("lilo.tabs.settings")}</span>
          </button>
        </nav>
      </aside>
      <div className="lmain">
        {tab === "home" && <HomePage {...props} />}
        {tab === "memory" && <MemoryPage />}
        {tab === "activity" && <ActivityPage />}
        {tab === "teach" && <TeachPage {...props} />}
      </div>
      {settingsOpen && (
        <SettingsDialog {...props} onClose={closeSettings} />
      )}
    </div>
  );
};

export default App;
