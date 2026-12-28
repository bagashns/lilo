/** Island colours and read-aloud. The overlay is a second webview of the same
 * origin, so localStorage is shared with it. */
import { commands } from "./bindings";

export interface IslandTheme {
  bg: string;
  text: string;
  accent: string;
}

export const PRESETS: (IslandTheme & { id: string })[] = [
  { id: "black", bg: "#0a0a0a", text: "#ffffff", accent: "#ffffff" },
  { id: "gray", bg: "#3a3a3c", text: "#ffffff", accent: "#ffffff" },
  { id: "ice", bg: "#0a0a0a", text: "#ffffff", accent: "#b5cbdc" },
  { id: "white", bg: "#ffffff", text: "#1a1a19", accent: "#1a1a19" },
];

const THEME_KEY = "lilo-theme";
/** The user's own colours, kept while a preset is in use. */
const CUSTOM_KEY = "lilo-theme-custom";
const SPEAK_KEY = "lilo-speak";

const readColours = (key: string): IslandTheme | null => {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "null");
    if (saved?.bg && saved.text && saved.accent) return saved;
  } catch {
    // A damaged value counts as none.
  }
  return null;
};

export const presetOf = ({ bg, text, accent }: IslandTheme) =>
  PRESETS.find((p) => p.bg === bg && p.text === text && p.accent === accent);

export const readTheme = () => readColours(THEME_KEY) ?? PRESETS[0];

export const readCustom = () => {
  const now = readTheme();
  return readColours(CUSTOM_KEY) ?? (presetOf(now) ? null : now);
};

const write = (key: string, { bg, text, accent }: IslandTheme) =>
  localStorage.setItem(key, JSON.stringify({ bg, text, accent }));

export const saveTheme = (theme: IslandTheme) => write(THEME_KEY, theme);

export const saveCustom = (theme: IslandTheme) => write(CUSTOM_KEY, theme);

export const applyIslandTheme = () => {
  const { bg, text, accent } = readTheme();
  const style = document.documentElement.style;
  style.setProperty("--ibg", bg);
  style.setProperty("--itext", text);
  style.setProperty("--iaccent", accent);
};

export const readSpeak = () => localStorage.getItem(SPEAK_KEY) === "1";

export const saveSpeak = (on: boolean) =>
  localStorage.setItem(SPEAK_KEY, on ? "1" : "0");

/** Reads an answer out with a Windows voice for the language the user speaks,
 * without its markdown signs. */
export const speak = async (markdown: string) => {
  const { language } = await commands.settings();
  const plain = markdown
    .replace(/^\s*\|?[\s:|-]+\|?\s*$/gm, "")
    .replace(/[*_`#>|]/g, " ");
  window.speechSynthesis.cancel();
  const utterance = new SpeechSynthesisUtterance(plain);
  utterance.lang = language || navigator.language;
  window.speechSynthesis.speak(utterance);
};
