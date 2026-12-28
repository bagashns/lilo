/** Settings, Model: which AI hears, thinks and tidies, and with whose key. */
import React, { useCallback, useEffect, useId, useRef, useState } from "react";
import {
  commands,
  type ModelChoice,
  type Provider,
  type Providers,
} from "../shared/bindings";
import { useTranslation } from "../shared/i18n";
import { Choice, Group, Row, type Shared, Switch } from "./Rows";
import { useChanges } from "../shared/store";
import { VoiceModels } from "./VoiceModels";

const NOTHING: ModelChoice = { url: "", fast: "", smart: "", sees: true };
const SPEECH = /whisper|transcri|speech|asr/i;
const NOT_CHAT = /whisper|transcri|embed|tts|moderation|dall|image|sora|veo|imagen|realtime|guard|rerank/i;

/** Keeps what is typed to itself until the field is left, Enter is pressed or
 * the pop-up closes. */
const useDraft = (value: string, save: (value: string) => void) => {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const done = () => {
    if (draft.trim() !== value) save(draft.trim());
  };
  // A field that disappears is never left, so it is saved here.
  const latest = useRef(done);
  latest.current = done;
  useEffect(() => () => latest.current(), []);
  return { draft, setDraft, done };
};

const TextRow: React.FC<{
  title: string;
  hint?: string;
  value: string;
  placeholder?: string;
  options?: string[];
  onSave: (value: string) => void;
}> = ({ title, hint, value, placeholder, options, onSave }) => {
  const { draft, setDraft, done } = useDraft(value, onSave);
  const list = useId();
  return (
    <Row title={title} hint={hint}>
      <input
        className="linput"
        aria-label={title}
        value={draft}
        placeholder={placeholder}
        spellCheck={false}
        autoComplete="off"
        list={options?.length ? list : undefined}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={done}
        onKeyDown={(e) => e.key === "Enter" && done()}
      />
      {!!options?.length && (
        <datalist id={list}>
          {options.map((name) => (
            <option key={name} value={name} />
          ))}
        </datalist>
      )}
    </Row>
  );
};

export const InstructionsRow: React.FC<Shared> = ({ settings, change }) => {
  const { t } = useTranslation();
  const { draft, setDraft, done } = useDraft(
    settings.instructions,
    (instructions) => change({ instructions }),
  );
  const title = t("lilo.settings.instructions");
  return (
    <div className="srow stall">
      <div>
        <strong>{title}</strong>
        <p>{t("lilo.settings.instructionsHint")}</p>
      </div>
      <textarea
        className="linput"
        aria-label={title}
        value={draft}
        maxLength={2000}
        placeholder={t("lilo.settings.instructionsExample")}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={done}
      />
    </div>
  );
};

const KeyRow: React.FC<{ provider: Provider }> = ({ provider }) => {
  const { t } = useTranslation();
  const [key, setKey] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    setKey("");
    setError("");
  }, [provider.id]);

  const save = async (value: string) => {
    setError("");
    try {
      await commands.keySave(provider.id, value);
      setKey("");
    } catch (e) {
      setError(String(e));
    }
  };
  const hint = provider.has_key
    ? "keySaved"
    : provider.keys
      ? "keyHint"
      : "keyOptional";

  return (
    <Row title={t("lilo.settings.key")} hint={error || t(`lilo.settings.${hint}`)}>
      {provider.has_key ? (
        <button type="button" className="lpill" onClick={() => save("")}>
          {t("lilo.settings.remove")}
        </button>
      ) : (
        <form
          className="skey"
          onSubmit={(e) => {
            e.preventDefault();
            if (key.trim()) save(key);
          }}
        >
          <input
            type="password"
            className="linput"
            aria-label={t("lilo.settings.key")}
            value={key}
            placeholder={t("lilo.settings.keyPaste")}
            autoComplete="off"
            onChange={(e) => setKey(e.target.value)}
          />
          {key.trim() || !provider.keys ? (
            <button type="submit" className="lpill" disabled={!key.trim()}>
              {t("lilo.settings.save")}
            </button>
          ) : (
            <button
              type="button"
              className="lpill"
              onClick={() => commands.openLink(provider.keys)}
            >
              {t("lilo.settings.keyGet")}
            </button>
          )}
        </form>
      )}
    </Row>
  );
};

/** The names a provider has, once it can be asked for them. */
const useModelNames = (provider: Provider | undefined, url: string) => {
  const [names, setNames] = useState<string[]>([]);
  const id = provider?.id;
  const ready = provider && (provider.keys ? provider.has_key : url || provider.url);
  useEffect(() => {
    setNames([]);
    if (!id || !ready) return;
    let here = true;
    commands.modelList(id).then(
      (list) => here && setNames(list),
      () => {}, // the name can still be typed
    );
    return () => {
      here = false;
    };
  }, [id, ready]);
  return names;
};

const AddressRow: React.FC<
  Shared & { provider: Provider }
> = ({ provider, settings, change }) => {
  const { t } = useTranslation();
  const mine = settings.models[provider.id] ?? NOTHING;
  return (
    <TextRow
      title={t("lilo.settings.address")}
      hint={t("lilo.settings.addressHint")}
      value={mine.url}
      placeholder={provider.url || "https://"}
      onSave={(url) =>
        change({
          models: { ...settings.models, [provider.id]: { ...mine, url } },
        })
      }
    />
  );
};

const Brain: React.FC<Shared & { providers: Providers }> = ({
  providers,
  settings,
  change,
}) => {
  const { t } = useTranslation();
  const chosen =
    settings.brain || (providers.claude_code ? "claude_code" : "");
  const provider = providers.list.find(({ id }) => id === chosen);
  const mine = settings.models[chosen] ?? NOTHING;
  const names = useModelNames(provider, mine.url).filter(
    (name) => !NOT_CHAT.test(name),
  );
  const [state, setState] = useState({ busy: false, text: "", bad: false });
  useEffect(() => {
    setState({ busy: false, text: "", bad: false });
  }, [chosen, mine.fast, mine.smart, mine.url]);

  const set = (next: Partial<ModelChoice>) =>
    change({
      models: { ...settings.models, [chosen]: { ...mine, ...next } },
    });
  const check = async () => {
    setState({ busy: true, text: "", bad: false });
    try {
      const found = await commands.modelCheck(chosen);
      const text = !found.tools
        ? "checkNoTools"
        : found.sees
          ? "checkGood"
          : "checkBlind";
      setState({
        busy: false,
        text: t(`lilo.settings.${text}`),
        bad: !found.tools,
      });
    } catch (e) {
      setState({ busy: false, text: String(e), bad: true });
    }
  };

  const hint = !chosen
    ? undefined
    : !provider
      ? t("lilo.settings.claudeCodeHint")
      : provider.own_url
        ? t(`lilo.settings.${provider.id}Hint`)
        : t("lilo.settings.providerHint", { name: provider.name });

  return (
    <Group title={t("lilo.settings.brain")}>
      <Choice
        title={t("lilo.settings.brainFrom")}
        hint={hint}
        value={chosen}
        options={[
          ...(chosen
            ? []
            : [["", t("lilo.settings.brainPick")] as [string, string]]),
          ...providers.list.map(({ id, name }): [string, string] => [id, name]),
          [
            "claude_code",
            t(
              `lilo.settings.${providers.claude_code ? "claudeCode" : "claudeCodeMissing"}`,
            ),
          ],
        ]}
        onChange={(brain) => change({ brain })}
      />
      {provider && (
        <>
          {provider.own_url && (
            <AddressRow
              provider={provider}
              settings={settings}
              change={change}
            />
          )}
          {provider.id !== "ollama" && <KeyRow provider={provider} />}
          <TextRow
            title={t("lilo.settings.fastModel")}
            hint={t("lilo.settings.fastHint")}
            value={mine.fast}
            placeholder={provider.fast || t("lilo.settings.modelPick")}
            options={names}
            onSave={(fast) => set({ fast })}
          />
          <TextRow
            title={t("lilo.settings.smartModel")}
            hint={t(`lilo.settings.${provider.smart ? "smartUsual" : "smartHint"}`)}
            value={mine.smart}
            placeholder={provider.smart || t("lilo.settings.modelPick")}
            options={names}
            onSave={(smart) => set({ smart })}
          />
          <Switch
            title={t("lilo.settings.sees")}
            hint={t("lilo.settings.seesHint")}
            on={mine.sees}
            onChange={(sees) => set({ sees })}
          />
          <Row
            title={t("lilo.settings.check")}
            hint={state.text || t("lilo.settings.checkHint")}
          >
            <button
              type="button"
              className="lpill"
              disabled={state.busy}
              onClick={check}
            >
              {t(`lilo.settings.${state.busy ? "checking" : "check"}`)}
            </button>
          </Row>
        </>
      )}
    </Group>
  );
};

const Ears: React.FC<Shared & { providers: Providers }> = ({
  providers,
  settings,
  change,
}) => {
  const { t } = useTranslation();
  const able = providers.list.filter(({ ears }) => ears);
  const provider = able.find(({ id }) => id === settings.ears);
  const url = settings.models[settings.ears]?.url ?? "";
  const names = useModelNames(provider, url).filter((name) =>
    SPEECH.test(name),
  );
  return (
    <Group title={t("lilo.settings.voiceModel")}>
      <Choice
        title={t("lilo.settings.earsFrom")}
        hint={
          provider
            ? t("lilo.settings.earsCloud", { name: provider.name })
            : t("lilo.settings.earsLocalHint")
        }
        value={provider?.id ?? "local"}
        options={[
          ["local", t("lilo.settings.earsLocal")],
          ...able.map(({ id, name }): [string, string] => [id, name]),
        ]}
        onChange={(ears) => change({ ears, ears_model: "" })}
      />
      {provider ? (
        <>
          {provider.own_url && (
            <AddressRow
              provider={provider}
              settings={settings}
              change={change}
            />
          )}
          <KeyRow provider={provider} />
          <TextRow
            title={t("lilo.settings.earsModel")}
            hint={t("lilo.settings.earsModelHint", { name: provider.ears })}
            value={settings.ears_model}
            placeholder={provider.ears}
            options={names}
            onSave={(ears_model) => change({ ears_model })}
          />
        </>
      ) : (
        <VoiceModels settings={settings} change={change} />
      )}
    </Group>
  );
};

const Tidy: React.FC<Shared & { providers: Providers }> = ({
  providers,
  settings,
  change,
}) => {
  const { t } = useTranslation();
  const provider = providers.list.find(({ id }) => id === settings.tidy_with);
  const mine = settings.models[settings.tidy_with] ?? NOTHING;
  const names = useModelNames(provider, mine.url).filter(
    (name) => !NOT_CHAT.test(name),
  );
  // Its key and address may already be asked for above.
  const asked =
    !!provider && [settings.brain, settings.ears].includes(provider.id);
  const usual =
    provider?.id === "groq"
      ? "openai/gpt-oss-120b"
      : mine.fast || provider?.fast || "";
  const hint = !provider
    ? t("lilo.settings.tidyBrainHint")
    : provider.id === "ollama"
      ? t("lilo.settings.tidyOllamaHint")
      : t("lilo.settings.tidyProviderHint", { name: provider.name });
  return (
    <Group title={t("lilo.settings.tidyGroup")}>
      <Choice
        title={t("lilo.settings.tidyWith")}
        hint={hint}
        value={provider?.id ?? "brain"}
        options={[
          ["brain", t("lilo.settings.tidyBrain")],
          ...providers.list.map(({ id, name }): [string, string] => [id, name]),
        ]}
        onChange={(tidy_with) => change({ tidy_with, tidy_model: "" })}
      />
      {provider && (
        <>
          {provider.own_url && !asked && (
            <AddressRow
              provider={provider}
              settings={settings}
              change={change}
            />
          )}
          {provider.id !== "ollama" && !asked && <KeyRow provider={provider} />}
          <TextRow
            title={t("lilo.settings.tidyModel")}
            hint={t(
              `lilo.settings.${usual ? "earsModelHint" : "tidyModelHint"}`,
              { name: usual },
            )}
            value={settings.tidy_model}
            placeholder={usual || t("lilo.settings.modelPick")}
            options={names}
            onSave={(tidy_model) => change({ tidy_model })}
          />
        </>
      )}
    </Group>
  );
};

export const Model: React.FC<Shared> = (shared) => {
  const [providers, setProviders] = useState<Providers | null>(null);
  const reload = useCallback(() => {
    commands.providers().then(setProviders);
  }, []);
  useChanges(["settings"], reload);
  if (!providers) return null;
  return (
    <>
      <Brain {...shared} providers={providers} />
      <Ears {...shared} providers={providers} />
      {shared.settings.tidy && <Tidy {...shared} providers={providers} />}
    </>
  );
};
