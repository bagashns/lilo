import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  commands,
  type LiloData,
  type Pair,
  type Settings,
} from "./bindings";

export type { LiloData, Pair } from "./bindings";

/** Runs `reload` now and whenever Rust says one of `kinds` changed. */
export const useChanges = (kinds: string[], reload: () => void) => {
  const key = kinds.join();
  useEffect(() => {
    reload();
    const unlisten = listen<string>("changed", ({ payload }) => {
      if (key.split(",").includes(payload)) reload();
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [key, reload]);
};

/** What every page gets. */
export interface PageProps {
  data: LiloData;
  write: <K extends keyof LiloData>(key: K, value: LiloData[K]) => void;
}

const EMPTY: LiloData = {
  dictionary: [],
  snippets: [],
  disabled: [],
  idle: true,
};

export const useLiloData = () => {
  const [data, setData] = useState<LiloData>(EMPTY);
  const reload = useCallback(() => {
    commands.lists().then(setData);
  }, []);
  useChanges(["lists"], reload);

  const write = useCallback(
    async <K extends keyof LiloData>(key: K, value: LiloData[K]) => {
      setData((current) => ({ ...current, [key]: value }));
      await commands.listsSave(key, value);
    },
    [],
  );

  return { data, write };
};

export const useSettings = () => {
  const [settings, setSettings] = useState<Settings | null>(null);
  const reload = useCallback(() => {
    commands.settings().then(setSettings);
  }, []);
  useChanges(["settings"], reload);

  const change = useCallback((next: Partial<Settings>) => {
    setSettings((current) => current && { ...current, ...next });
    commands.settingsSave(next).then(setSettings);
  }, []);

  return { settings, change };
};

/** Key names like "right_shift" → "Right Shift". */
export const useKeyNames = () => {
  const [names, setNames] = useState<Map<string, string>>(new Map());
  useEffect(() => {
    commands.keyNames().then((pairs) => setNames(new Map(pairs)));
  }, []);
  return (key = "") => names.get(key) ?? key;
};

/** "System" follows Windows by leaving the attribute off. */
export const applyTheme = (theme: Settings["theme"]) => {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
};

const bare = (word: string) =>
  word.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "");

/** The one stretch of words a correction changed, as a Dictionary entry. */
export const learnedPair = (before: string, after: string): Pair | null => {
  const a = before.trim().split(/\s+/);
  const b = after.trim().split(/\s+/);
  const same = (x: string, y: string) =>
    bare(x).toLowerCase() === bare(y).toLowerCase();

  let start = 0;
  while (start < a.length && start < b.length && same(a[start], b[start])) {
    start++;
  }
  let end = 0;
  while (
    end < a.length - start &&
    end < b.length - start &&
    same(a[a.length - 1 - end], b[b.length - 1 - end])
  ) {
    end++;
  }
  const heard = a.slice(start, a.length - end);
  const correct = b.slice(start, b.length - end);
  if (!heard.length || !correct.length) return null;
  if (heard.length > 4 || correct.length > 4) return null;
  const pair: Pair = [bare(heard.join(" ")), bare(correct.join(" "))];
  return pair[0] && pair[1] ? pair : null;
};
