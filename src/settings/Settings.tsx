import React, { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { getVersion } from "@tauri-apps/api/app";
import { commands, type VoiceModel } from "../shared/bindings";
import { useTranslation } from "../shared/i18n";
import {
  AboutIcon,
  DataIcon,
  GeneralIcon,
  IslandIcon,
  ModelIcon,
  SoundIcon,
  SystemIcon,
} from "../shared/icons";
import { languageName } from "../shared/languages";
import { InstructionsRow, Model } from "./Models";
import { Pill } from "../shared/Pill";
import { ThemePage } from "./IslandTheme";
import { Choice, Group, Row, type Shared, Switch } from "./Rows";
import { type PageProps, useKeyNames, useSettings } from "../shared/store";
import { readSpeak, saveSpeak } from "../shared/theme";

const SECTIONS = [
  { id: "general", Icon: GeneralIcon },
  { id: "sound", Icon: SoundIcon },
  { id: "model", Icon: ModelIcon },
  { id: "system", Icon: SystemIcon },
  { id: "island", Icon: IslandIcon },
  { id: "data", Icon: DataIcon },
  { id: "about", Icon: AboutIcon },
] as const;
type Section = (typeof SECTIONS)[number]["id"];

const KeyRow: React.FC<
  Shared & { id: "talk_key" | "ask_key"; title: string; hint: string }
> = ({ id, title, hint, settings, change }) => {
  const { t } = useTranslation();
  const keyName = useKeyNames();
  const [capturing, setCapturing] = useState(false);
  const capture = async () => {
    setCapturing(true);
    const key = await commands.captureKey();
    setCapturing(false);
    if (key) change({ [id]: key });
  };

  return (
    <Row title={title} hint={hint}>
      <button
        type="button"
        className="lkey"
        data-capturing={capturing || undefined}
        disabled={capturing}
        onClick={capture}
      >
        {capturing ? t("lilo.settings.pressKey") : keyName(settings[id])}
      </button>
    </Row>
  );
};

const General: React.FC<Shared> = (shared) => {
  const { t } = useTranslation();
  const { settings, change } = shared;
  const [models, setModels] = useState<VoiceModel[]>([]);
  useEffect(() => {
    commands.engineState().then((engine) => setModels(engine.models));
  }, []);
  // A service knows more languages than most models, so then all are offered.
  const local = models.filter(
    ({ id }) => settings.ears !== "local" || id === settings.voice_model,
  );
  const codes = local.flatMap((model) => model.languages);
  const languages = [...new Set([...codes, settings.language])]
    .filter(Boolean)
    .map((code): [string, string] => [code, languageName(code)])
    .sort((a, b) => a[1].localeCompare(b[1]));
  const unknown =
    !!settings.language &&
    codes.length > 0 &&
    !codes.includes(settings.language);
  return (
    <>
      <Group title={t("lilo.settings.appearance")}>
        <Row title={t("lilo.settings.theme")}>
          <div className="lbuttons">
            {(["system", "light", "dark"] as const).map((theme) => (
              <Pill
                key={theme}
                on={settings.theme === theme}
                onClick={() => change({ theme })}
              >
                {t(`lilo.settings.themes.${theme}`)}
              </Pill>
            ))}
          </div>
        </Row>
      </Group>
      <Group title={t("lilo.settings.keys")}>
        <KeyRow
          {...shared}
          id="talk_key"
          title={t("lilo.settings.talkKey")}
          hint={t("lilo.settings.talkHint")}
        />
        <KeyRow
          {...shared}
          id="ask_key"
          title={t("lilo.settings.liloKey")}
          hint={t("lilo.settings.liloHint")}
        />
      </Group>
      <Group title={t("lilo.settings.dictation")}>
        <Choice
          title={t("lilo.settings.language")}
          hint={t(`lilo.settings.${unknown ? "languageUnknown" : "languageHint"}`)}
          value={settings.language}
          options={[
            ["", t("lilo.settings.languageAuto")],
            ...languages,
          ]}
          onChange={(language) => change({ language })}
        />
        <Switch
          title={t("lilo.settings.tidy")}
          hint={t("lilo.settings.tidyHint")}
          on={settings.tidy}
          onChange={(tidy) => change({ tidy })}
        />
      </Group>
      <Group title={t("lilo.settings.style")}>
        <InstructionsRow {...shared} />
      </Group>
    </>
  );
};

const Sound: React.FC<Shared> = ({ settings, change }) => {
  const { t } = useTranslation();
  const [names, setNames] = useState<string[]>([]);
  const [speak, setSpeak] = useState(readSpeak);
  useEffect(() => {
    commands.microphones().then(setNames);
  }, []);
  // A microphone that is unplugged stays chosen.
  const listed = [...new Set([...names, settings.microphone])].filter(Boolean);

  return (
    <>
      <Group title={t("lilo.settings.sections.sound")}>
        <Choice
          title={t("lilo.settings.microphone")}
          value={settings.microphone}
          options={[
            ["", t("lilo.settings.defaultMic")],
            ...listed.map((name): [string, string] => [name, name]),
          ]}
          onChange={(microphone) => change({ microphone })}
        />
      </Group>
      <Group title={t("lilo.settings.feedback")}>
        <Switch
          title={t("lilo.settings.speak")}
          hint={t("lilo.settings.speakHint")}
          on={speak}
          onChange={(on) => {
            setSpeak(on);
            saveSpeak(on);
          }}
        />
      </Group>
    </>
  );
};

const System: React.FC<Shared & PageProps> = ({
  settings,
  change,
  data,
  write,
}) => {
  const { t } = useTranslation();
  const [autostart, setAutostart] = useState(false);
  useEffect(() => {
    commands.autostart().then(setAutostart);
  }, []);

  return (
    <Group title={t("lilo.settings.startup")}>
      <Switch
        title={t("lilo.settings.autostart")}
        hint={t("lilo.settings.autostartHint")}
        on={autostart}
        onChange={(on) => commands.autostartSave(on).then(setAutostart)}
      />
      <Switch
        title={t("lilo.settings.hidden")}
        hint={t("lilo.settings.hiddenHint")}
        on={settings.start_hidden}
        onChange={(start_hidden) => change({ start_hidden })}
      />
      <Switch
        title={t("lilo.settings.idle")}
        hint={t("lilo.settings.idleHint")}
        on={data.idle}
        onChange={(on) => write("idle", on)}
      />
    </Group>
  );
};

const Data: React.FC = () => {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  return (
    <Group title={t("lilo.settings.sections.data")}>
      <Row
        title={t("lilo.settings.folder")}
        hint={t("lilo.settings.folderHint")}
      >
        <button
          type="button"
          className="lplain"
          onClick={() => commands.openData()}
        >
          {t("lilo.settings.open")}
        </button>
      </Row>
      <Row
        title={t("lilo.settings.deleteHistory")}
        hint={t("lilo.settings.deleteHint")}
      >
        <button
          type="button"
          className={`lpill ${asking ? "danger" : ""}`}
          onBlur={() => setAsking(false)}
          onClick={() => {
            if (asking) commands.historyClear();
            setAsking(!asking);
          }}
        >
          {t(`lilo.settings.${asking ? "deleteSure" : "delete"}`)}
        </button>
      </Row>
    </Group>
  );
};

const About: React.FC = () => {
  const { t } = useTranslation();
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion);
  }, []);
  return (
    <Group title={t("lilo.settings.sections.about")}>
      <Row
        title={t("lilo.settings.version")}
        hint={t("lilo.settings.versionHint")}
      >
        <span className="sstate">v{version}</span>
      </Row>
      <Row
        title={t("lilo.settings.source")}
        hint={t("lilo.settings.sourceHint")}
      >
        <button
          type="button"
          className="lplain"
          onClick={() => commands.openLink("https://github.com/bagashns/lilo")}
        >
          {t("lilo.settings.open")}
        </button>
      </Row>
    </Group>
  );
};

/** Every setting, in a pop-up over whichever page is open. */
const SettingsDialog: React.FC<PageProps & { onClose: () => void }> = ({
  data,
  write,
  onClose,
}) => {
  const { t } = useTranslation();
  const { settings, change } = useSettings();
  const [section, setSection] = useState<Section>("general");
  const dialog = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);

  useEffect(() => {
    dialog.current?.focus();
  }, []);
  useEffect(() => {
    body.current?.scrollTo({ top: 0 });
  }, [section]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Escape also ends choosing a key or a model; that keeps the pop-up.
      if (
        e.key === "Escape" &&
        !dialog.current?.querySelector("[data-capturing], [data-open]")
      ) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const shared = settings && { settings, change };
  return (
    <div
      className="lshade"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        ref={dialog}
        className="lset"
        role="dialog"
        aria-modal="true"
        aria-label={t("lilo.tabs.settings")}
        tabIndex={-1}
      >
        <div className="lsetnav">
          <div className="lsethead">{t("lilo.tabs.settings")}</div>
          {SECTIONS.map(({ id, Icon }) => (
            <button
              key={id}
              type="button"
              aria-pressed={section === id}
              onClick={() => setSection(id)}
            >
              <Icon size={20} />
              {t(`lilo.settings.sections.${id}`)}
            </button>
          ))}
        </div>
        <div className="lsetmain">
          <button
            type="button"
            className="lghost lsetclose"
            aria-label={t("lilo.window.close")}
            onClick={onClose}
          >
            <X size={18} aria-hidden="true" />
          </button>
          <h2 className="lsettitle">
            {t(`lilo.settings.sections.${section}`)}
          </h2>
          <div ref={body} className="lsetbody">
            {shared && section === "general" && <General {...shared} />}
            {shared && section === "sound" && <Sound {...shared} />}
            {shared && section === "model" && <Model {...shared} />}
            {shared && section === "system" && (
              <System {...shared} data={data} write={write} />
            )}
            {section === "island" && <ThemePage />}
            {section === "data" && <Data />}
            {section === "about" && <About />}
          </div>
        </div>
      </div>
    </div>
  );
};

export default SettingsDialog;
