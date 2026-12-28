/** Settings, Island: its colours, with a preview. */
import React, { useState } from "react";
import { emit } from "@tauri-apps/api/event";
import { useTranslation } from "../shared/i18n";
import {
  type IslandTheme,
  presetOf,
  PRESETS,
  readCustom,
  readTheme,
  saveCustom,
  saveTheme,
} from "../shared/theme";

const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

const WAVES = [8, 14, 18, 12, 16, 10, 18, 14, 8, 12, 6];

export const ThemePage: React.FC = () => {
  const { t } = useTranslation();
  const [theme, setTheme] = useState<IslandTheme>(readTheme);
  /** The user's own colours, instead of a preset. */
  const [custom, setCustom] = useState(() => !presetOf(readTheme()));
  const { bg, text, accent } = theme;
  const [dark, light] = [luminance(bg), luminance(text)].sort((x, y) => x - y);
  const lowContrast = (light + 0.05) / (dark + 0.05) < 4.5;

  const show = (next: IslandTheme) => {
    setTheme(next);
    saveTheme(next);
    emit("island-theme");
  };
  const pick = (preset: IslandTheme) => {
    setCustom(false);
    show(preset);
  };
  const customise = (next: IslandTheme) => {
    setCustom(true);
    saveCustom(next);
    show(next);
  };

  return (
    <main className="lpage">
      <h1>{t("lilo.tabs.theme")}</h1>
      <div className="lpreview">
        <div className="lpreview-wave" style={{ background: bg }}>
          {WAVES.map((height, i) => (
            <span key={i} style={{ height, background: accent }} />
          ))}
        </div>
        <div
          className="lpreview-answer"
          style={{ background: bg, color: text }}
        >
          <span>{t("lilo.theme.sample")}</span>
          <strong>350</strong>
        </div>
      </div>
      <div className="lbuttons">
        {PRESETS.map((preset) => {
          const on = !custom && presetOf(theme) === preset;
          return (
            <button
              key={preset.id}
              type="button"
              aria-pressed={on}
              className={`lpreset ${on ? "on" : ""}`}
              onClick={() => pick(preset)}
            >
              <span
                style={{ background: preset.bg, borderColor: preset.accent }}
              />
              {t(`lilo.theme.${preset.id}`)}
            </button>
          );
        })}
        <button
          type="button"
          aria-pressed={custom}
          className={`lpreset ${custom ? "on" : ""}`}
          // Starts from the colours in use the first time.
          onClick={() => customise(readCustom() ?? theme)}
        >
          <span
            style={{
              background: (readCustom() ?? theme).bg,
              borderColor: (readCustom() ?? theme).accent,
            }}
          />
          {t("lilo.theme.custom")}
        </button>
      </div>
      {custom && (
        <div className="lcard llist">
          {(["bg", "text", "accent"] as const).map((key) => (
            <label key={key} className="lline lcolor">
              {t(`lilo.theme.${key}`)}
              <input
                type="color"
                value={theme[key]}
                onChange={(e) => customise({ ...theme, [key]: e.target.value })}
              />
            </label>
          ))}
        </div>
      )}
      {lowContrast && (
        <div className="lwarn" role="status">
          {t("lilo.theme.lowContrast")}
        </div>
      )}
    </main>
  );
};
