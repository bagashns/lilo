import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createRoot } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import "@fontsource-variable/geist-mono";
import "../shared/base.css";
import "./island.css";
import Answer from "./Answer";
import { commands, type LiloTimer } from "../shared/bindings";
import { useTranslation } from "../shared/i18n";
import { useChanges } from "../shared/store";
import { applyIslandTheme, readSpeak, speak } from "../shared/theme";

interface Card {
  heard: string;
  text: string;
  done: boolean;
  /** Something to read, not just "done". */
  answer: boolean;
  /** Shown again because the pointer rested on the idle line. */
  peek?: boolean;
}

/** Longer results get the scrolling card instead of large centred text. */
const SHORT_ANSWER = 90;
/** How long the pointer rests on the idle line before the last answer shows,
 * and how long that stays after the pointer leaves. */
const PEEK_DELAY = 200;
const PEEK_LINGER = 400;
/** The island grows and shrinks for this long (island.css). */
const MOVING = 330;
/** Room around the shape for its bounce. */
const ROOM = 12;
const MAX_DOTS = 5;
/** The dots are kept on both sides, so the island stays centred. */
const dotSpace = (count: number) =>
  count ? 2 * (3 + 14 * Math.min(count, MAX_DOTS)) : 0;

/** Shapes with a fixed size, where they end up after growing. */
const SIZES: Record<string, [number, number]> = {
  idle: [70, 12],
  listening: [104, 32],
  live: [104, 32],
  working: [64, 30],
  expanded: [520, 400],
  "timer-open": [280, 52],
  ring: [300, 56],
};

const clock = (seconds: number) => {
  const hours = Math.floor(seconds / 3600);
  const minutes = String(Math.floor(seconds / 60) % 60).padStart(2, "0");
  const rest = String(seconds % 60).padStart(2, "0");
  return hours ? `${hours}:${minutes}:${rest}` : `${minutes}:${rest}`;
};

const Cross = () => (
  <svg viewBox="0 0 16 16" aria-hidden="true">
    <path d="M4 4 L12 12 M12 4 L4 12" />
  </svg>
);

const TimerRow: React.FC<{ timer: LiloTimer; left: number }> = ({
  timer,
  left,
}) => {
  const { t } = useTranslation();
  const act = (action: string) => commands.timerPress(timer.id, action);
  if (timer.ringing) {
    return (
      <div className="itimer-row">
        <svg className="ibell" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M6 16v-5a6 6 0 0 1 12 0v5l2 2H4zM10 21h4" />
        </svg>
        <span className="itimer-label">{timer.label}</span>
        <button className="itimer-btn" onClick={() => act("snooze")}>
          {t("lilo.island.snooze")}
        </button>
        <button className="itimer-btn primary" onClick={() => act("cancel")}>
          {t("lilo.island.ok")}
        </button>
      </div>
    );
  }
  return (
    <div className="itimer-row">
      <span className="itimer-time">{clock(left)}</span>
      <span className="itimer-label">{timer.label}</span>
      <button className="itimer-btn" onClick={() => act("add")}>
        {t("lilo.island.addMinute")}
      </button>
      <button
        className="itimer-btn"
        aria-label={t("lilo.cancel")}
        onClick={() => act("cancel")}
      >
        <Cross />
      </button>
    </div>
  );
};

/** One black shape at the top of the screen that resizes between its states. */
const Island: React.FC = () => {
  const { t } = useTranslation();
  const [phase, setPhase] = useState("");
  /** Conversation mode: the microphone stays open. */
  const [live, setLive] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [thinking, setThinking] = useState(false);
  const [card, setCard] = useState<Card | null>(null);
  const last = useRef<Card | null>(null);
  const [levels, setLevels] = useState<number[]>(Array(11).fill(0));
  const [timers, setTimers] = useState<LiloTimer[]>([]);
  const [openTimer, setOpenTimer] = useState<number | null>(null);
  const [now, setNow] = useState(() => Date.now() / 1000);
  const [idle, setIdle] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const peek = useRef<ReturnType<typeof setTimeout>>();
  const island = useRef<HTMLDivElement>(null);

  useEffect(() => {
    applyIslandTheme();
    commands.timers().then(setTimers);
    commands.isLive().then(setLive);
    const listeners = [
      listen<string>("phase", ({ payload }) => setPhase(payload)),
      listen<boolean>("live", ({ payload }) => setLive(payload)),
      listen<boolean>("speaking", ({ payload }) => {
        setSpeaking(payload);
        if (!payload) return;
        // What the user says now matters more than the last answer.
        setCard((shown) => (shown?.done ? null : shown));
        setExpanded(false);
      }),
      listen<boolean>("thinking", ({ payload }) => setThinking(payload)),
      listen<number[]>("levels", ({ payload }) => setLevels(payload)),
      listen<LiloTimer[]>("timers", ({ payload }) => {
        setTimers(payload);
        setNow(Date.now() / 1000);
      }),
      listen<Card>("card", ({ payload }) => {
        // An empty one means there was nothing to say after all.
        if (payload.done && !payload.text) return setCard(null);
        if (payload.done) last.current = payload;
        else setExpanded(false);
        setCard(payload);
      }),
      listen("island-theme", applyIslandTheme),
    ];
    return () => {
      listeners.forEach((listener) => listener.then((stop) => stop()));
    };
  }, []);
  const reload = useCallback(() => {
    commands.lists().then((lists) => setIdle(lists.idle));
  }, []);
  useChanges(["lists"], reload);

  useEffect(() => {
    if (timers.length === 0) return;
    const id = setInterval(() => setNow(Date.now() / 1000), 500);
    return () => clearInterval(id);
  }, [timers.length]);

  // Read a finished answer aloud, and stop when the island moves on.
  useEffect(() => {
    if (card?.done && card.answer && !card.peek && readSpeak()) {
      speak(card.text);
    }
    return () => window.speechSynthesis?.cancel();
  }, [card]);

  const dots = [...timers].sort((a, b) => a.due - b.due).slice(0, MAX_DOTS);
  // The reminder that is ringing, or the one whose dot was pointed at.
  const timer =
    timers.find((one) => one.ringing) ??
    timers.find((one) => one.id === openTimer);
  const long =
    !!card &&
    (card.text.length > SHORT_ANSWER || card.text.split("\n").length > 3);
  const kind =
    phase === "recording"
      ? "listening"
      : phase === "working"
        ? "working"
        : live && (speaking || thinking)
          ? "live"
        : card
          ? !card.text
            ? live
              ? "live"
              : "working"
            : expanded
              ? "expanded"
              : long
                ? "long"
                : card.answer || card.peek
                  ? "short"
                  : "note"
          : timer
            ? timer.ringing
              ? "ring"
              : "timer-open"
            : live
              ? "live"
              : "idle";
  // One shape for all of conversation mode: only what is inside it changes.
  const busy = kind === "working" || (kind === "live" && !speaking && (thinking || !!card));
  const showDots = dots.length > 0 && !["expanded", "ring", "timer-open", "listening"].includes(kind);
  const hidden = kind === "idle" && !idle && !timers.length;

  // A card fits its text, which can still change size when the font arrives.
  const [drawnSize, setDrawnSize] = useState("");
  useEffect(() => {
    const drawn = island.current;
    if (!drawn || SIZES[kind]) return;
    const watch = new ResizeObserver(() =>
      setDrawnSize(`${drawn.offsetWidth}x${drawn.offsetHeight}`),
    );
    watch.observe(drawn);
    return () => watch.disconnect();
  }, [kind, hidden]);

  // The window is as large as the shape. While it changes it has to hold both
  // the old and the new one.
  const size = useRef<[number, number]>([0, 0]);
  useLayoutEffect(() => {
    const drawn = island.current;
    if (hidden || !drawn) {
      size.current = [0, 0];
      commands.islandFit(0, 0);
      return;
    }
    const [width, height] = SIZES[kind] ?? [
      drawn.offsetWidth,
      drawn.offsetHeight,
    ];
    const next: [number, number] = [
      Math.ceil(width) + ROOM + dotSpace(showDots ? dots.length : 0),
      Math.ceil(height) + ROOM,
    ];
    const [oldWidth, oldHeight] = size.current;
    if (next[0] === oldWidth && next[1] === oldHeight) return;
    // Remembered as it really is, so a quick second change doesn't cut it off.
    const wide = Math.max(next[0], oldWidth);
    const high = Math.max(next[1], oldHeight);
    size.current = [wide, high];
    if (wide !== oldWidth || high !== oldHeight) commands.islandFit(wide, high);
    if (wide === next[0] && high === next[1]) return;
    const id = setTimeout(() => {
      size.current = next;
      commands.islandFit(...next);
    }, MOVING);
    return () => clearTimeout(id);
  }, [kind, hidden, card?.text, card?.heard, showDots, dots.length, drawnSize]);

  // A finished answer leaves on its own, unless it is being read.
  useEffect(() => {
    if (!card?.done || hovered || expanded || phase) return;
    // In conversation mode it makes room for the next thing sooner.
    const reading = live
      ? Math.min(20_000, 1_800 + 45 * card.text.length)
      : Math.min(45_000, 8_000 + 60 * card.text.length);
    const id = setTimeout(
      () => setCard(null),
      card.peek ? PEEK_LINGER : card.answer ? reading : 2_500,
    );
    return () => clearTimeout(id);
  }, [card, hovered, expanded, phase, live]);

  if (hidden) return null;

  const dismiss = () => {
    // While Lilo is working this is also how to stop it.
    if (!card?.done) commands.islandDismiss();
    setCard(null);
  };

  return (
    <div className="ov-stage top">
      <div className="iwrap">
        <div
          ref={island}
          className={`island is-${kind}`}
          onMouseEnter={() => {
            setHovered(true);
            if (kind === "idle" && last.current) {
              peek.current = setTimeout(
                () => setCard({ ...last.current!, peek: true }),
                PEEK_DELAY,
              );
            }
          }}
          onMouseLeave={() => {
            setHovered(false);
            setOpenTimer(null);
            clearTimeout(peek.current);
          }}
        >
          {(kind === "listening" || (kind === "live" && !busy)) && (
            <div
              className={`iwave ${kind === "live" && !levels.some(Boolean) ? "arming" : ""}`}
              role="img"
              aria-label={t(`lilo.island.${kind}`)}
            >
              {levels.map((level, i) => (
                <i
                  key={i}
                  style={{
                    height: `${Math.max(4, Math.min(18, 4 + level ** 0.7 * 14))}px`,
                  }}
                />
              ))}
            </div>
          )}
          {(kind === "ring" || kind === "timer-open") && timer && (
            <TimerRow
              timer={timer}
              left={Math.max(0, Math.ceil(timer.due - now))}
            />
          )}
          {busy && (
            <div
              className="idots"
              role="img"
              aria-label={t("lilo.island.working")}
            >
              <i />
              <i />
              <i />
            </div>
          )}
          {kind === "note" && card && (
            <div className="inote">
              <Answer text={card.text} />
            </div>
          )}
          {kind === "short" && card && (
            <div className="ishort">
              <span className="icaption">{card.heard}</span>
              <div
                className={`ianswer ${card.text.length <= 12 ? "big" : ""}`}
              >
                <Answer text={card.text} />
              </div>
            </div>
          )}
          {(kind === "long" || kind === "expanded") && card && (
            <>
              <div className="ihead">{card.heard}</div>
              <div className="ibody">
                <Answer text={card.text} />
              </div>
            </>
          )}
          {kind === "long" && (
            <button
              className="ibtn iexpand"
              aria-label={t("lilo.island.expand")}
              onClick={() => setExpanded(true)}
            >
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7" />
              </svg>
            </button>
          )}
          {card && !phase && (
            <button
              className="ibtn iclose"
              aria-label={t("lilo.island.close")}
              onClick={() => (expanded ? setExpanded(false) : dismiss())}
            >
              <Cross />
            </button>
          )}
        </div>
        {showDots && (
          <div className="itimer-dots">
            {dots.map((one) => (
              <div
                key={one.id}
                className="itimer-dot"
                role="img"
                aria-label={`${one.label} ${clock(Math.max(0, Math.ceil(one.due - now)))}`}
                onMouseEnter={
                  kind === "idle" ? () => setOpenTimer(one.id) : undefined
                }
              >
                <i />
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};

// Ready before the first card, so it is measured with the right letters.
document.fonts.load('14px "Geist Mono Variable"');
createRoot(document.getElementById("root")!).render(<Island />);
