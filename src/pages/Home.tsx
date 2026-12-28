import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "../shared/i18n";
import { Bookmark, Check, Pencil, Play, Square, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import {
  commands,
  type Entry,
  type LiloTimer,
  type MemoryEvent,
} from "../shared/bindings";
import { dateKey, EventRow } from "./Memory";
import {
  learnedPair,
  useChanges,
  useKeyNames,
  useSettings,
  type Pair,
  type PageProps,
} from "../shared/store";

/** The newest history entries, kept up to date. */
const useHistory = (limit: number) => {
  const [entries, setEntries] = useState<Entry[] | null>(null);
  const reload = useCallback(() => {
    commands.historyList(limit).then(setEntries);
  }, [limit]);
  useChanges(["history"], reload);

  return entries;
};

/** One recording at a time; pressing the same button again stops it. */
const usePlayer = () => {
  const [playing, setPlaying] = useState<number | null>(null);
  const [missing, setMissing] = useState<number[]>([]);
  const audio = useRef<HTMLAudioElement | null>(null);
  const wanted = useRef<number | null>(null);

  const stop = useCallback(() => {
    audio.current?.pause();
    audio.current = null;
    wanted.current = null;
    setPlaying(null);
  }, []);

  useEffect(() => stop, [stop]);

  const toggle = async (entry: Entry) => {
    const same = wanted.current === entry.id;
    stop();
    if (same) return;
    wanted.current = entry.id;
    setPlaying(entry.id);
    const fail = () => {
      if (wanted.current !== entry.id) return;
      stop();
      setMissing((ids) => [...ids, entry.id]);
    };
    const file = await commands.recording(entry.id).catch(() => null);
    // Another button may have been pressed while the file was loading.
    if (wanted.current !== entry.id) return;
    if (!file) return fail();
    const url = URL.createObjectURL(new Blob([file], { type: "audio/wav" }));
    const next = new Audio(url);
    const free = () => URL.revokeObjectURL(url);
    next.onended = () => {
      free();
      stop();
    };
    next.onerror = () => {
      free();
      fail();
    };
    audio.current = next;
    next.play().catch(fail);
  };

  return { playing, missing, toggle };
};

const Row: React.FC<{
  entry: Entry;
  playing: boolean;
  missing: boolean;
  onPlay: () => void;
  onCorrect: (text: string) => Promise<boolean>;
}> = ({ entry, playing, missing, onPlay, onCorrect }) => {
  const { t, i18n } = useTranslation();
  const [draft, setDraft] = useState<string | null>(null);
  const original = entry.text;
  const playLabel = missing
    ? t("lilo.history.noRecording")
    : playing
      ? t("lilo.history.stop")
      : t("lilo.history.play");
  const savedLabel = entry.saved
    ? t("lilo.history.saved")
    : t("lilo.history.save");

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const text = draft?.trim();
    if (!text || text === original || (await onCorrect(text))) setDraft(null);
  };

  return (
    <div className="lline lentry">
      <div className="ltime">
        {new Date(entry.id).toLocaleTimeString(i18n.language, {
          hour: "2-digit",
          minute: "2-digit",
        })}
      </div>
      {draft === null ? (
        <div className="lsaid">
          {original}
          {entry.reply && (
            // Without the signs of markdown; the island shows it in full.
            <div className="lreply">{entry.reply.replace(/[*_`#]+/g, "")}</div>
          )}
        </div>
      ) : (
        <form className="ledit" onSubmit={submit}>
          <input
            className="linput"
            autoFocus
            value={draft}
            aria-label={t("lilo.history.transcript")}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setDraft(null)}
          />
          <button
            type="submit"
            className="lghost"
            aria-label={t("lilo.history.save")}
            title={t("lilo.history.save")}
          >
            <Check size={18} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="lghost"
            aria-label={t("lilo.cancel")}
            title={t("lilo.cancel")}
            onClick={() => setDraft(null)}
          >
            <X size={18} aria-hidden="true" />
          </button>
        </form>
      )}
      <div className="lactions">
        {entry.seconds > 0 && (
          <button
            type="button"
            className="lghost"
            aria-label={playLabel}
            title={playLabel}
            disabled={missing}
            onClick={onPlay}
          >
            {playing ? (
              <Square size={16} aria-hidden="true" />
            ) : (
              <Play size={18} aria-hidden="true" />
            )}
          </button>
        )}
        <button
          type="button"
          className="lghost"
          aria-label={t("lilo.history.edit")}
          title={t("lilo.history.edit")}
          onClick={() => setDraft(original)}
        >
          <Pencil size={16} aria-hidden="true" />
        </button>
        <button
          type="button"
          className="lghost"
          aria-label={savedLabel}
          aria-pressed={entry.saved}
          title={savedLabel}
          onClick={() => commands.historySave(entry.id)}
        >
          <Bookmark
            size={18}
            aria-hidden="true"
            fill={entry.saved ? "currentColor" : "none"}
          />
        </button>
      </div>
    </div>
  );
};

/** A request for when talking isn't possible. */
const Ask: React.FC = () => {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  return (
    <form
      className="lask"
      onSubmit={(e) => {
        e.preventDefault();
        if (text.trim()) commands.ask(text.trim());
        setText("");
      }}
    >
      <input
        className="linput"
        value={text}
        maxLength={1000}
        aria-label={t("lilo.home.ask")}
        placeholder={t("lilo.home.ask")}
        onChange={(e) => setText(e.target.value)}
      />
      <button type="submit" className="lprimary" disabled={!text.trim()}>
        {t("lilo.home.send")}
      </button>
    </form>
  );
};

/** What is planned for today and the timers that run, if there are any. */
const Today: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [events, setEvents] = useState<MemoryEvent[]>([]);
  const [timers, setTimers] = useState<LiloTimer[]>([]);
  const reload = useCallback(() => {
    const today = dateKey(new Date());
    commands
      .memoryShow()
      .then((memory) =>
        setEvents(memory.events.filter(({ date }) => date === today)),
      );
  }, []);
  useChanges(["memory", "history"], reload);
  useEffect(() => {
    commands.timers().then(setTimers);
    const unlisten = listen<LiloTimer[]>("timers", ({ payload }) =>
      setTimers(payload),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);
  if (!events.length && !timers.length) return null;
  return (
    <section className="lsection">
      <h2>{t("lilo.home.today")}</h2>
      <div className="lcard llist">
        {timers.map((timer) => (
          <div key={timer.id} className="lline lremember">
            <div className="lsaid">
              {timer.label}
              <div className="lsub">
                {new Date(timer.due * 1000).toLocaleTimeString(i18n.language, {
                  hour: "2-digit",
                  minute: "2-digit",
                })}
              </div>
            </div>
          </div>
        ))}
        {events.map((event) => (
          <EventRow key={event.key} event={event} day="" />
        ))}
      </div>
    </section>
  );
};

const byDay = (entries: Entry[]) => {
  const groups = new Map<string, Entry[]>();
  for (const entry of entries) {
    const day = new Date(entry.id).toDateString();
    groups.set(day, [...(groups.get(day) ?? []), entry]);
  }
  return [...groups];
};

export const HomePage: React.FC<PageProps> = ({ data, write }) => {
  const { t, i18n } = useTranslation();
  const { settings } = useSettings();
  const keyName = useKeyNames();
  const [ready, setReady] = useState(true);
  const entries = useHistory(100);
  const { playing, missing, toggle } = usePlayer();
  const [savedOnly, setSavedOnly] = useState(false);
  const [learned, setLearned] = useState<Pair | null>(null);

  useEffect(() => {
    commands.engineState().then((engine) => setReady(engine.hears));
  }, []);

  const savedCount = entries?.filter((e) => e.saved).length ?? 0;
  const shown = (entries ?? []).filter((e) => !savedOnly || e.saved);

  const correct = async (entry: Entry, text: string) => {
    if (!(await commands.historyEdit(entry.id, text))) return false;
    const pair = learnedPair(entry.text, text);
    if (pair) {
      const others = data.dictionary.filter(
        ([heard]) => heard.toLowerCase() !== pair[0].toLowerCase(),
      );
      write("dictionary", [pair, ...others]);
      setLearned(pair);
    }
    // A corrected line is worth keeping.
    if (!entry.saved) await commands.historySave(entry.id);
    return true;
  };

  const dayName = (day: string) => {
    const date = new Date(day);
    const yesterday = new Date();
    yesterday.setDate(yesterday.getDate() - 1);
    if (day === new Date().toDateString()) return t("lilo.history.today");
    if (day === yesterday.toDateString()) return t("lilo.history.yesterday");
    return date.toLocaleDateString(i18n.language, {
      weekday: "long",
      day: "numeric",
      month: "long",
    });
  };

  return (
    <main className="lpage">
      <div className="ltitle">
        <div className="lhero">
          <h1>{t("lilo.home.title")}</h1>
          <div>
            {t("lilo.home.hold")}
            <kbd>{keyName(settings?.talk_key)}</kbd>
            {t("lilo.home.andTalk")}
          </div>
        </div>
      </div>
      <Ask />
      {!ready && (
        <div className="lwarn" role="status">
          {t("lilo.home.noModel")}
        </div>
      )}
      {learned && (
        <div className="lnote" role="status">
          {t("lilo.history.learned", {
            heard: learned[0],
            correct: learned[1],
          })}
        </div>
      )}
      <Today />
      {entries?.length === 0 && (
        <section className="lgrid">
          {(["apps", "ask", "study"] as const).map((idea) => (
            <div key={idea} className="lcard lidea">
              <div className="lsub">{t(`lilo.home.ideas.${idea}.kind`)}</div>
              <div className="lname">{t(`lilo.home.ideas.${idea}.say`)}</div>
            </div>
          ))}
        </section>
      )}
      {!!entries?.length && (
        <div className="ltabs">
          {[false, true].map((only) => (
            <button
              key={String(only)}
              type="button"
              aria-pressed={savedOnly === only}
              onClick={() => setSavedOnly(only)}
            >
              {only
                ? t("lilo.history.savedCount", { count: savedCount })
                : t("lilo.history.all")}
            </button>
          ))}
        </div>
      )}
      {!!entries?.length && shown.length === 0 && (
        <div className="lempty">{t("lilo.history.empty")}</div>
      )}
      {byDay(shown).map(([day, list]) => (
        <section key={day} className="lsection">
          <h2>{dayName(day)}</h2>
          <div className="lcard llist">
            {list.map((entry) => (
              <Row
                key={entry.id}
                entry={entry}
                playing={playing === entry.id}
                missing={missing.includes(entry.id)}
                onPlay={() => toggle(entry)}
                onCorrect={(text) => correct(entry, text)}
              />
            ))}
          </div>
        </section>
      ))}
      {shown.length > 0 && <p className="lhint">{t("lilo.history.hint")}</p>}
    </main>
  );
};
