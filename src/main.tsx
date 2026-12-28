import { StrictMode, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { commands } from "./shared/bindings";
import App from "./App";
import { applyTheme, useSettings } from "./shared/store";
import TitleBar from "./TitleBar";

const Main = () => {
  const { settings } = useSettings();
  const shown = useRef(false);
  const [collapsed, setCollapsed] = useState(false);
  useEffect(() => {
    if (!settings) return;
    applyTheme(settings.theme);
    // Two frames later the first one is on screen.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (!shown.current) commands.windowReady();
        shown.current = true;
      }),
    );
  }, [settings]);

  return (
    <>
      <TitleBar
        collapsed={collapsed}
        onFold={() => setCollapsed(!collapsed)}
      />
      <App collapsed={collapsed} />
    </>
  );
};

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Main />
  </StrictMode>,
);
