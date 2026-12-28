/** Everything the Rust side offers (src-tauri/src/commands.rs). */
import { invoke } from "@tauri-apps/api/core";

export type Pair = [string, string];

export interface Entry {
  /** Milliseconds since 1970. */
  id: number;
  text: string;
  kind: "dictation" | "lilo";
  reply: string;
  seconds: number;
  saved: boolean;
}

export interface LiloCommand {
  kind: string;
  name: string;
  target: string;
}

export interface LiloData {
  dictionary: Pair[];
  snippets: Pair[];
  /** Commands switched off, as "kind:name". */
  disabled: string[];
  /** Whether the island stays on screen between uses. */
  idle: boolean;
}

export interface DayStats {
  date: string;
  words: number;
  lilo_words: number;
}

/** Something Lilo was asked to do. */
export interface Task {
  /** Milliseconds since 1970. */
  id: number;
  text: string;
  end: "done" | "failed" | "stopped";
  seconds: number;
  /** Empty when no model was needed. */
  model: string;
  /** Tokens. */
  read: number;
  written: number;
}

export interface MemoryEvent {
  key: string;
  title: string;
  /** "2026-12-31" */
  date: string;
  time?: string;
  done: boolean;
  /** Written down by Lilo, not from the user's calendar. */
  own: boolean;
}

export interface Memory {
  facts: string[];
  events: MemoryEvent[];
  /** Name, and the episode opened last. */
  series: Pair[];
}

export interface Settings {
  talk_key: string;
  ask_key: string;
  language: string;
  microphone: string;
  theme: "system" | "light" | "dark";
  idle_island: boolean;
  start_hidden: boolean;
  tidy: boolean;
  unload_minutes: number;
  engine_folder: string;
  /** The model that listens on this laptop. */
  voice_model: string;
  /** "claude_code", a provider, or empty until chosen. */
  brain: string;
  models: Record<string, ModelChoice>;
  instructions: string;
  /** "local" or a provider. */
  ears: string;
  ears_model: string;
  /** A provider, or "brain" for the assistant's. */
  tidy_with: string;
  /** Empty for the usual one. */
  tidy_model: string;
}

export interface ModelChoice {
  url: string;
  fast: string;
  smart: string;
  sees: boolean;
}

export interface Provider {
  id: string;
  name: string;
  /** Page to get a key from; empty when none is needed. */
  keys: string;
  own_url: boolean;
  url: string;
  fast: string;
  smart: string;
  /** Its usual model for speech, if it has any. */
  ears: string;
  has_key: boolean;
}

export interface Providers {
  list: Provider[];
  claude_code: boolean;
}

export interface ModelCheck {
  tools: boolean;
  sees: boolean;
}

export interface VoiceModel {
  id: string;
  name: string;
  /** Bytes to download. */
  size: number;
  /** Codes such as "en". */
  languages: string[];
  /** Percent of words it gets wrong, by language. */
  errors: Record<string, number>;
  /** For a sentence. */
  seconds: number;
  /** Timed on this laptop, not a guess. */
  timed: boolean;
  ready: boolean;
  removable: boolean;
}

export interface EngineState {
  models: VoiceModel[];
  hears: boolean;
  loaded: boolean;
  /** The model being downloaded. */
  fetching: string | null;
}

export interface LiloTimer {
  id: number;
  label: string;
  due: number;
  total?: number;
  ringing?: boolean;
}

export const commands = {
  /** Like holding the Lilo key and saying it. */
  ask: (text: string) => invoke<void>("ask", { text }),
  historyList: (limit: number) => invoke<Entry[]>("history_list", { limit }),
  historyEdit: (id: number, text: string) =>
    invoke<boolean>("history_edit", { id, text }),
  historySave: (id: number) => invoke<void>("history_save", { id }),
  historyClear: () => invoke<void>("history_clear"),
  recording: (id: number) => invoke<ArrayBuffer>("recording", { id }),
  commandList: () => invoke<LiloCommand[]>("command_list"),
  /** Rejects with a short code, see `lilo.commands.error` in en.json. */
  commandSave: (kind: string, old: string | null, name: string, target: string) =>
    invoke<void>("command_save", { kind, old, name, target }),
  commandRemove: (kind: string, name: string) =>
    invoke<void>("command_remove", { kind, name }),
  lists: () => invoke<LiloData>("lists"),
  listsSave: (key: string, value: unknown) =>
    invoke<void>("lists_save", { key, value }),
  statsDays: () => invoke<DayStats[]>("stats_days"),
  activityList: () => invoke<Task[]>("activity_list"),
  memoryShow: () => invoke<Memory>("memory_show"),
  /** A plan when there is a day, otherwise a fact. */
  memoryAdd: (text: string, day: string) =>
    invoke<void>("memory_add", { text, day }),
  memoryRemove: (kind: "fact" | "event" | "series", key: string) =>
    invoke<void>("memory_remove", { kind, key }),
  memoryMark: (key: string, done: boolean) =>
    invoke<void>("memory_mark", { key, done }),
  settings: () => invoke<Settings>("settings"),
  settingsSave: (change: Partial<Settings>) =>
    invoke<Settings>("settings_save", { change }),
  keyNames: () => invoke<Pair[]>("key_names"),
  captureKey: () => invoke<string | null>("capture_key"),
  microphones: () => invoke<string[]>("microphones"),
  engineState: () => invoke<EngineState>("engine_state"),
  engineFetch: (id: string) => invoke<void>("engine_fetch", { id }),
  engineCancel: () => invoke<void>("engine_cancel"),
  engineRemove: (id: string) => invoke<void>("engine_remove", { id }),
  providers: () => invoke<Providers>("providers"),
  keySave: (provider: string, key: string) =>
    invoke<void>("key_save", { provider, key }),
  modelList: (provider: string) => invoke<string[]>("model_list", { provider }),
  modelCheck: (provider: string) =>
    invoke<ModelCheck>("model_check", { provider }),
  autostart: () => invoke<boolean>("autostart"),
  autostartSave: (on: boolean) => invoke<boolean>("autostart_save", { on }),
  openData: () => invoke<void>("open_data"),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  windowReady: () => invoke<void>("window_ready"),
  islandFit: (width: number, height: number) =>
    invoke<void>("island_fit", { width, height }),
  islandDismiss: () => invoke<void>("island_dismiss"),
  isLive: () => invoke<boolean>("is_live"),
  timers: () => invoke<LiloTimer[]>("timers"),
  timerPress: (id: number, action: string) =>
    invoke<void>("timer_press", { id, action }),
};
