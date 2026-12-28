/** Everything Lilo remembers about the user, to look at, add to and remove. */
import React, { useCallback, useEffect, useState } from "react";
import { Trash2 } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import {
  commands,
  type LiloTimer,
  type Memory,
  type MemoryEvent,
} from "../shared/bindings";
import { useTranslation } from "../shared/i18n";
import { useChanges } from "../shared/store";

/** "2026-12-31", in the time of this laptop. */
export const dateKey = (date: Date) =>
  [date.getFullYear(), date.getMonth() + 1, date.getDate()]
    .map((part) => String(part).padStart(2, "0"))
    .join("-");

const RemoveButton: React.FC<{ name: string; onClick: () => void }> = ({
  name,
  onClick,
}) => {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  const label = t("lilo.memory.remove", { name });
  return asking ? (
    <button
      type="button"
      className="lpill danger"
      autoFocus
      onBlur={() => setAsking(false)}
      onClick={onClick}
    >
      {t("lilo.memory.sure")}
    </button>
  ) : (
    <button
      type="button"
      className="lghost"
      aria-label={label}
      title={label}
      onClick={() => setAsking(true)}
    >
      <Trash2 size={17} aria-hidden="true" />
    </button>
  );
};

const Section: React.FC<
  React.PropsWithChildren<{ title: string; hint: string; empty?: string }>
> = ({ title, hint, empty, children }) => (
  <section className="lsection">
    <div>
      <h2>{title}</h2>
      <p className="lhint">{hint}</p>
    </div>
    {children}
    {empty && <div className="lempty">{empty}</div>}
  </section>
);

export const EventRow: React.FC<{ event: MemoryEvent; day: string }> = ({
  event,
  day,
}) => {
  const { t } = useTranslation();
  return (
    <div className="lline lremember">
      <label className="lcheck">
        <input
          type="checkbox"
          checked={event.done}
          onChange={(e) => commands.memoryMark(event.key, e.target.checked)}
        />
        <span>
          <span className={event.done ? "ldone" : ""}>{event.title}</span>
          <span className="lsub">
            {[day, event.time, !event.own && t("lilo.memory.calendar")]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </span>
      </label>
      {event.own && (
        <RemoveButton
          name={event.title}
          onClick={() => commands.memoryRemove("event", event.key)}
        />
      )}
    </div>
  );
};

export const MemoryPage: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [memory, setMemory] = useState<Memory | null>(null);
  const [timers, setTimers] = useState<LiloTimer[]>([]);
  const [fact, setFact] = useState("");
  const [plan, setPlan] = useState("");
  const [day, setDay] = useState("");

  const reload = useCallback(() => {
    commands.memoryShow().then(setMemory);
  }, []);
  // A task may have changed it too, and every task ends in the history.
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

  if (!memory) return null;
  const today = dateKey(new Date());
  const dayName = (date: string) =>
    date === today
      ? t("lilo.history.today")
      : new Date(`${date}T12:00:00`).toLocaleDateString(i18n.language, {
          weekday: "short",
          day: "numeric",
          month: "short",
        });
  // What is over and done only gets in the way.
  const events = memory.events.filter(
    ({ date, done }) => date >= today || !done,
  );

  return (
    <main className="lpage">
      <div>
        <h1>{t("lilo.tabs.memory")}</h1>
        <p className="lhint">{t("lilo.memory.hint")}</p>
      </div>

      <Section
        title={t("lilo.memory.facts")}
        hint={t("lilo.memory.factsHint")}
        empty={memory.facts.length ? undefined : t("lilo.memory.factsEmpty")}
      >
        <form
          className="lform"
          onSubmit={(e) => {
            e.preventDefault();
            if (fact.trim()) commands.memoryAdd(fact, "");
            setFact("");
          }}
        >
          <input
            className="linput"
            value={fact}
            maxLength={200}
            aria-label={t("lilo.memory.factNew")}
            placeholder={t("lilo.memory.factNew")}
            onChange={(e) => setFact(e.target.value)}
          />
          <button type="submit" className="lprimary" disabled={!fact.trim()}>
            {t("lilo.add")}
          </button>
        </form>
        {memory.facts.length > 0 && (
          <div className="lcard llist">
            {[...memory.facts].reverse().map((one) => (
              <div key={one} className="lline lremember">
                <div className="lsaid">{one}</div>
                <RemoveButton
                  name={one}
                  onClick={() => commands.memoryRemove("fact", one)}
                />
              </div>
            ))}
          </div>
        )}
      </Section>

      <Section
        title={t("lilo.memory.schedule")}
        hint={t("lilo.memory.scheduleHint")}
        empty={events.length ? undefined : t("lilo.memory.scheduleEmpty")}
      >
        <form
          className="lform"
          onSubmit={(e) => {
            e.preventDefault();
            if (!plan.trim() || !day) return;
            commands.memoryAdd(plan, day);
            setPlan("");
            setDay("");
          }}
        >
          <input
            className="linput"
            value={plan}
            maxLength={120}
            aria-label={t("lilo.memory.planNew")}
            placeholder={t("lilo.memory.planNew")}
            onChange={(e) => setPlan(e.target.value)}
          />
          <input
            className="linput ldate"
            type="date"
            value={day}
            aria-label={t("lilo.memory.planDay")}
            onChange={(e) => setDay(e.target.value)}
          />
          <button
            type="submit"
            className="lprimary"
            disabled={!plan.trim() || !day}
          >
            {t("lilo.add")}
          </button>
        </form>
        {events.length > 0 && (
          <div className="lcard llist">
            {events.map((event) => (
              <EventRow
                key={event.key}
                event={event}
                day={dayName(event.date)}
              />
            ))}
          </div>
        )}
      </Section>

      <Section
        title={t("lilo.memory.timers")}
        hint={t("lilo.memory.timersHint")}
        empty={timers.length ? undefined : t("lilo.memory.timersEmpty")}
      >
        {timers.length > 0 && (
          <div className="lcard llist">
            {timers.map((timer) => (
              <div key={timer.id} className="lline lremember">
                <div className="lsaid">
                  {timer.label}
                  <div className="lsub">
                    {new Date(timer.due * 1000).toLocaleString(i18n.language, {
                      weekday: "short",
                      hour: "2-digit",
                      minute: "2-digit",
                    })}
                  </div>
                </div>
                <RemoveButton
                  name={timer.label}
                  onClick={() => commands.timerPress(timer.id, "cancel")}
                />
              </div>
            ))}
          </div>
        )}
      </Section>

      {memory.series.length > 0 && (
        <Section
          title={t("lilo.memory.series")}
          hint={t("lilo.memory.seriesHint")}
        >
          <div className="lcard llist">
            {memory.series.map(([name, episode]) => (
              <div key={name} className="lline lremember">
                <div className="lsaid">
                  {name.replace(" dari ", " · ")}
                  <div className="lsub">{episode}</div>
                </div>
                <RemoveButton
                  name={name}
                  onClick={() => commands.memoryRemove("series", name)}
                />
              </div>
            ))}
          </div>
        </Section>
      )}
    </main>
  );
};
