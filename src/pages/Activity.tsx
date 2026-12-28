/** What Lilo did, whether it worked, and how much of the model it used. */
import React, { useCallback, useState } from "react";
import { commands, type DayStats, type Task } from "../shared/bindings";
import { useTranslation } from "../shared/i18n";
import { Pill } from "../shared/Pill";
import { useChanges } from "../shared/store";

const DAY = 86_400_000;
const PERIODS = [1, 7, 30] as const;
const SHOWN = 50;

/** Midnight at the start of a period that ends today. */
const startOf = (days: number) => {
  const date = new Date();
  date.setHours(0, 0, 0, 0);
  return date.getTime() - (days - 1) * DAY;
};

const Stat: React.FC<{ title: string; value: string; note?: string }> = ({
  title,
  value,
  note,
}) => (
  <section className="lcard lstat">
    <h2>{title}</h2>
    <strong>{value}</strong>
    {note && <div className="lsub">{note}</div>}
  </section>
);

export const ActivityPage: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [tasks, setTasks] = useState<Task[] | null>(null);
  const [days, setDays] = useState<DayStats[]>([]);
  const [period, setPeriod] = useState<(typeof PERIODS)[number]>(7);
  const reload = useCallback(() => {
    commands.activityList().then(setTasks);
    commands.statsDays().then(setDays);
  }, []);
  useChanges(["history"], reload);
  if (!tasks) return null;

  const from = startOf(period);
  const recent = tasks.filter(({ id }) => id >= from).reverse();
  const number = (value: number, digits = 0) =>
    value.toLocaleString(i18n.language, { maximumFractionDigits: digits });
  const short = (value: number) =>
    value.toLocaleString(i18n.language, {
      notation: "compact",
      maximumFractionDigits: 1,
    });
  const total = (pick: (task: Task) => number) =>
    recent.reduce((sum, task) => sum + pick(task), 0);

  const done = recent.filter(({ end }) => end === "done").length;
  const failed = recent.filter(({ end }) => end === "failed").length;
  const read = total((task) => task.read);
  const written = total((task) => task.written);
  const direct = recent.filter(({ model }) => !model).length;
  const words = days
    .filter(({ date }) => new Date(`${date}T12:00:00`).getTime() >= from)
    .reduce((sum, day) => sum + day.words - day.lilo_words, 0);

  return (
    <main className="lpage">
      <div className="ltitle">
        <div>
          <h1>{t("lilo.tabs.activity")}</h1>
          <p className="lhint">
            {t("lilo.activity.dictated", { count: number(words) })}
          </p>
        </div>
        <div className="lbuttons">
          {PERIODS.map((one) => (
            <Pill key={one} on={period === one} onClick={() => setPeriod(one)}>
              {t(`lilo.activity.periods.${one}`)}
            </Pill>
          ))}
        </div>
      </div>
      <div className="lstats">
        <Stat
          title={t("lilo.activity.tasks")}
          value={number(recent.length)}
          note={t("lilo.activity.direct", { count: number(direct) })}
        />
        <Stat
          title={t("lilo.activity.worked")}
          value={
            done + failed ? `${Math.round((done / (done + failed)) * 100)}%` : "–"
          }
          note={t("lilo.activity.failedCount", { count: number(failed) })}
        />
        <Stat
          title={t("lilo.activity.time")}
          value={
            recent.length
              ? t("lilo.activity.seconds", {
                  count: number(total((task) => task.seconds) / recent.length, 1),
                })
              : "–"
          }
          note={t("lilo.activity.perTask")}
        />
        <Stat
          title={t("lilo.activity.tokens")}
          value={short(read + written)}
          note={t("lilo.activity.tokenParts", {
            read: short(read),
            written: short(written),
          })}
        />
      </div>
      {recent.length === 0 ? (
        <div className="lempty">{t("lilo.activity.empty")}</div>
      ) : (
        <div className="lcard llist">
          {recent.slice(0, SHOWN).map((task) => (
            <div key={task.id} className="lline ltask">
              <span className="lend" data-end={task.end}>
                {t(`lilo.activity.ends.${task.end || "done"}`)}
              </span>
              <div className="lsaid">
                {task.text}
                <div className="lsub">
                  {[
                    new Date(task.id).toLocaleString(i18n.language, {
                      day: "numeric",
                      month: "short",
                      hour: "2-digit",
                      minute: "2-digit",
                    }),
                    t("lilo.activity.seconds", {
                      count: number(task.seconds, 1),
                    }),
                    task.model || t("lilo.activity.noModel"),
                    task.read + task.written > 0 &&
                      t("lilo.activity.tokenCount", {
                        count: short(task.read + task.written),
                      }),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </div>
              </div>
            </div>
          ))}
        </div>
      )}
      <p className="lhint">{t("lilo.activity.hint")}</p>
    </main>
  );
};
