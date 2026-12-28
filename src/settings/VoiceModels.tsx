/** The voice models for this laptop: a list to choose from, graded for the
 * language the user speaks, and what can be done with the one chosen. */
import React, { useCallback, useEffect, useState } from "react";
import { ChevronDown } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import {
  commands,
  type EngineState,
  type VoiceModel,
} from "../shared/bindings";
import { errorRate, gradeOf, speedOf } from "../shared/grades";
import { useTranslation } from "../shared/i18n";
import { languageName } from "../shared/languages";
import { useChanges } from "../shared/store";
import { Choice, type Shared } from "./Rows";

const COMMON = ["en", "zh", "es", "ja", "id"];

const sizeOf = ({ size }: VoiceModel) =>
  size >= 1e9
    ? `${(size / 1e9).toFixed(1)} GB`
    : `${Math.round(size / 1e6)} MB`;

const Grade: React.FC<{ model: VoiceModel; code: string }> = ({
  model,
  code,
}) => {
  const { t } = useTranslation();
  const grade = gradeOf(model, code);
  const label = t(
    `lilo.settings.${grade === "?" ? "gradeUnknown" : grade === "–" ? "gradeNone" : "gradeLabel"}`,
    { language: languageName(code), grade },
  );
  return (
    <span className="lgrade" data-grade={grade[0]} title={label}>
      <span aria-hidden="true">{grade}</span>
      <span className="lhidden">{label}</span>
    </span>
  );
};

export const VoiceModels: React.FC<Shared> = ({ settings, change }) => {
  const { t } = useTranslation();
  const [engine, setEngine] = useState<EngineState | null>(null);
  const [open, setOpen] = useState(false);
  /** Looked at, though it may not be downloaded yet. */
  const [viewed, setViewed] = useState(settings.voice_model);
  const [part, setPart] = useState(0);
  const [started, setStarted] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState("");

  const reload = useCallback(() => {
    commands.engineState().then(setEngine);
  }, []);
  useChanges(["settings"], reload);
  useEffect(() => setViewed(settings.voice_model), [settings.voice_model]);
  useEffect(() => {
    const unlisten = listen<number>("engine", ({ payload }) =>
      setPart(payload),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  if (!engine) return null;
  const spoken = settings.language || "en";
  // The best for the user's language first.
  const models = [...engine.models].sort(
    (a, b) => (errorRate(a, spoken) ?? 999) - (errorRate(b, spoken) ?? 999),
  );
  const model = models.find(({ id }) => id === viewed) ?? models[0];
  const fetching = started ?? engine.fetching;
  const chosen = settings.voice_model === model.id;

  const run = async (work: Promise<void>) => {
    setError("");
    await work.catch((e) => setError(String(e)));
    reload();
  };
  const fetch = async () => {
    // Shown at once; Rust only knows of it a moment later.
    setStarted(model.id);
    setPart(0);
    await run(commands.engineFetch(model.id));
    setStarted(null);
  };
  const pick = (next: VoiceModel) => {
    setOpen(false);
    setAsking(false);
    setError("");
    setViewed(next.id);
    if (next.ready) change({ voice_model: next.id });
  };
  const status = ({ id, ready }: VoiceModel) =>
    fetching === id
      ? t("lilo.settings.downloading", { percent: Math.floor(part * 100) })
      : settings.voice_model === id && ready
        ? t("lilo.settings.inUse")
        : ready
          ? t("lilo.settings.downloaded")
          : "";

  const codes = [...new Set([spoken, ...COMMON])].slice(0, 5);
  const minutes = [2, 10, 30, 60, 120];

  return (
    <>
      <div
        className="srow stall"
        data-open={open || undefined}
        onKeyDown={(e) => e.key === "Escape" && setOpen(false)}
      >
        <div>
          <strong>{t("lilo.settings.voiceModelPick")}</strong>
          <p>
            {t(`lilo.settings.${settings.language ? "gradedFor" : "gradedEnglish"}`, {
              language: languageName(spoken),
            })}
          </p>
        </div>
        <button
          type="button"
          className="lpick"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          <Grade model={model} code={spoken} />
          <span className="lpickname">{model.name}</span>
          <span className="sstate">{status(model) || sizeOf(model)}</span>
          <ChevronDown size={18} aria-hidden="true" />
        </button>
        {open && (
          <ul className="lpicks">
            {models.map((one) => (
              <li key={one.id}>
                <button
                  type="button"
                  className="lpick"
                  aria-current={one.id === model.id || undefined}
                  onClick={() => pick(one)}
                >
                  <Grade model={one} code={spoken} />
                  <span className="lpickname">{one.name}</span>
                  <span className="sstate lspeed">
                    {t(`lilo.settings.speeds.${speedOf(one)}`)}
                  </span>
                  <span className="sstate lsize">
                    {status(one) || sizeOf(one)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
        <div className="lmodel">
          <p>
            {t(`lilo.settings.voiceModels.${model.id.replace(/\./g, "-")}`)}
          </p>
          <div className="lgrades">
            {codes.map((code) => (
              <span key={code}>
                {languageName(code)} <Grade model={model} code={code} />
              </span>
            ))}
          </div>
          <p>
            {t(`lilo.settings.${model.timed ? "speedTimed" : "speedGuess"}`, {
              speed: t(`lilo.settings.speeds.${speedOf(model)}`),
              seconds: model.seconds.toLocaleString("en-US", {
                maximumFractionDigits: model.seconds < 5 ? 1 : 0,
              }),
            })}
          </p>
          <div className="lmodelfoot">
            <span className="sstate" role="status">
              {error || [status(model), sizeOf(model)].filter(Boolean).join(" · ")}
            </span>
            {fetching === model.id ? (
              <button
                type="button"
                className="lpill"
                onClick={() => commands.engineCancel()}
              >
                {t("lilo.cancel")}
              </button>
            ) : !model.ready ? (
              <button
                type="button"
                className="lprimary"
                disabled={!!fetching}
                onClick={fetch}
              >
                {t("lilo.settings.download")}
              </button>
            ) : (
              <>
                {model.removable && (
                  <button
                    type="button"
                    className={`lpill ${asking ? "danger" : ""}`}
                    onBlur={() => setAsking(false)}
                    onClick={() => {
                      if (asking) run(commands.engineRemove(model.id));
                      setAsking(!asking);
                    }}
                  >
                    {t(`lilo.settings.${asking ? "removeSure" : "remove"}`)}
                  </button>
                )}
                {!chosen && (
                  <button
                    type="button"
                    className="lpill"
                    onClick={() => change({ voice_model: model.id })}
                  >
                    {t("lilo.settings.use")}
                  </button>
                )}
              </>
            )}
          </div>
        </div>
      </div>
      <Choice
        title={t("lilo.settings.unload")}
        hint={t("lilo.settings.unloadHint")}
        value={String(settings.unload_minutes)}
        options={minutes.map((m) => [
          String(m),
          m < 60
            ? t("lilo.settings.minutes", { count: m })
            : t("lilo.settings.hours", { count: m / 60 }),
        ])}
        onChange={(m) => change({ unload_minutes: Number(m) })}
      />
    </>
  );
};
