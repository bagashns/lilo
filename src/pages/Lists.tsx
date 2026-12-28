/** Commands, Dictionary and Snippets: the lists the user fills in. */
import React, { useCallback, useEffect, useState } from "react";
import { Pencil, Plus, Trash2, X } from "lucide-react";
import { commands, type LiloCommand } from "../shared/bindings";
import { useTranslation } from "../shared/i18n";
import { Pill } from "../shared/Pill";
import { type PageProps } from "../shared/store";

const KINDS = ["shortcuts", "folders", "playlists"] as const;
type Kind = (typeof KINDS)[number];

/** Adds a command, or changes `editing`, which keeps its kind. */
const CommandForm: React.FC<{
  editing?: LiloCommand;
  onSaved: (name: string) => void;
  onClose: () => void;
}> = ({ editing, onSaved, onClose }) => {
  const { t } = useTranslation();
  const [kind, setKind] = useState<Kind>(
    (editing?.kind as Kind) ?? "shortcuts",
  );
  const [name, setName] = useState(editing?.name ?? "");
  const [target, setTarget] = useState(editing?.target ?? "");
  const [error, setError] = useState("");

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await commands.commandSave(kind, editing?.name ?? null, name, target);
      // The lists keep names in lower case.
      onSaved(name.trim().toLowerCase());
    } catch (code) {
      setError(String(code));
    }
  };

  return (
    <form
      className="lcard lnew"
      onSubmit={submit}
      onKeyDown={(e) => e.key === "Escape" && onClose()}
    >
      {!editing && (
        <div className="lbuttons">
          {KINDS.map((id) => (
            <Pill
              key={id}
              on={kind === id}
              onClick={() => {
                setKind(id);
                setError("");
              }}
            >
              {t(`lilo.commands.${id}`)}
            </Pill>
          ))}
        </div>
      )}
      <div className="lform">
        <input
          className="linput"
          autoFocus
          value={name}
          onChange={(e) => setName(e.target.value)}
          aria-label={t("lilo.commands.name")}
          placeholder={t("lilo.commands.name")}
        />
        <input
          className="linput"
          value={target}
          onChange={(e) => setTarget(e.target.value)}
          aria-label={t(`lilo.commands.target.${kind}`)}
          placeholder={t(`lilo.commands.target.${kind}`)}
        />
      </div>
      {error && (
        <div className="lwarn" role="alert">
          {t(`lilo.commands.error.${error}`)}
        </div>
      )}
      <div className="lbuttons">
        <button type="submit" className="lprimary">
          {editing ? t("lilo.commands.save") : t("lilo.add")}
        </button>
        <button type="button" className="lplain" onClick={onClose}>
          {t("lilo.cancel")}
        </button>
      </div>
    </form>
  );
};

export const CommandsPage: React.FC<PageProps> = ({ data, write }) => {
  const { t } = useTranslation();
  const [list, setList] = useState<LiloCommand[]>([]);
  const [adding, setAdding] = useState(false);
  const reload = useCallback(() => {
    commands.commandList().then(setList);
  }, []);

  useEffect(reload, [reload]);

  const [editing, setEditing] = useState("");
  // A renamed command stays switched off if it was.
  const saved = (id: string, renamed: string) => {
    if (data.disabled.includes(id)) {
      write(
        "disabled",
        data.disabled.map((x) => (x === id ? renamed : x)),
      );
    }
    setEditing("");
    reload();
  };

  // Deleting takes a second click on the same card.
  const [confirming, setConfirming] = useState("");
  const [failed, setFailed] = useState("");
  const remove = async (kind: Kind, name: string) => {
    setConfirming("");
    setFailed("");
    try {
      await commands.commandRemove(kind, name);
    } catch (code) {
      return setFailed(String(code));
    }
    write(
      "disabled",
      data.disabled.filter((x) => x !== `${kind}:${name}`),
    );
    reload();
  };

  return (
    <main className="lpage">
      <div className="ltitle">
        <h1>{t("lilo.tabs.commands")}</h1>
        {!adding && (
          <button
            type="button"
            className="lround"
            aria-label={t("lilo.commands.new")}
            title={t("lilo.commands.new")}
            onClick={() => setAdding(true)}
          >
            <Plus size={20} aria-hidden="true" />
          </button>
        )}
      </div>
      <p className="lhint">{t("lilo.commands.hint")}</p>
      {failed && (
        <div className="lwarn" role="alert">
          {t(`lilo.commands.error.${failed}`)}
        </div>
      )}
      {adding && (
        <CommandForm
          onClose={() => setAdding(false)}
          onSaved={() => {
            setAdding(false);
            reload();
          }}
        />
      )}
      {list.length === 0 && (
        <div className="lempty">{t("lilo.commands.empty")}</div>
      )}
      {KINDS.map((kind) => {
        const items = list.filter((c) => c.kind === kind);
        if (!items.length) return null;
        return (
          <section key={kind} className="lsection">
            <h2>{t(`lilo.commands.${kind}`)}</h2>
            <div className="lgrid">
              {items.map((item) => {
                const { name } = item;
                const id = `${kind}:${name}`;
                const on = !data.disabled.includes(id);
                if (editing === id) {
                  return (
                    <CommandForm
                      key={id}
                      editing={item}
                      onClose={() => setEditing("")}
                      onSaved={(renamed) => saved(id, `${kind}:${renamed}`)}
                    />
                  );
                }
                return (
                  <div
                    key={id}
                    className={`lcard lrow ${confirming === id ? "asking" : ""}`}
                    onKeyDown={(e) => e.key === "Escape" && setConfirming("")}
                  >
                    <div>
                      <div className="lname">{name}</div>
                      <div className="lsub">
                        {confirming === id
                          ? t("lilo.commands.ask")
                          : t("lilo.commands.say", { name })}
                      </div>
                    </div>
                    {confirming === id ? (
                      <div className="lactions">
                        <button
                          type="button"
                          className="licon"
                          autoFocus
                          aria-label={t("lilo.cancel")}
                          title={t("lilo.cancel")}
                          onClick={() => setConfirming("")}
                        >
                          <X size={18} aria-hidden="true" />
                        </button>
                        <button
                          type="button"
                          className="licon solid"
                          aria-label={`${t("lilo.commands.confirm")} ${name}`}
                          title={t("lilo.commands.confirm")}
                          onClick={() => remove(kind, name)}
                        >
                          <Trash2 size={18} aria-hidden="true" />
                        </button>
                      </div>
                    ) : (
                      <div className="lbuttons">
                        <button
                          type="button"
                          role="switch"
                          className="lswitch"
                          aria-checked={on}
                          aria-label={name}
                          title={on ? t("lilo.on") : t("lilo.off")}
                          onClick={() =>
                            write(
                              "disabled",
                              on
                                ? [...data.disabled, id]
                                : data.disabled.filter((x) => x !== id),
                            )
                          }
                        />
                        <button
                          type="button"
                          className="licon"
                          aria-label={`${t("lilo.commands.edit")} ${name}`}
                          title={t("lilo.commands.edit")}
                          onClick={() => {
                            setAdding(false);
                            setEditing(id);
                          }}
                        >
                          <Pencil size={18} aria-hidden="true" />
                        </button>
                        <button
                          type="button"
                          className="licon"
                          aria-label={`${t("lilo.remove")} ${name}`}
                          title={t("lilo.remove")}
                          onClick={() => setConfirming(id)}
                        >
                          <Trash2 size={18} aria-hidden="true" />
                        </button>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </section>
        );
      })}
    </main>
  );
};

export const PairsPage: React.FC<
  PageProps & { kind: "dictionary" | "snippets" }
> = ({ kind, data, write }) => {
  const { t } = useTranslation();
  const [a, setA] = useState("");
  const [b, setB] = useState("");
  const rows = data[kind];

  const add = (e: React.FormEvent) => {
    e.preventDefault();
    if (!a.trim() || !b.trim()) return;
    write(kind, [
      [a.trim(), b.trim()],
      ...rows.filter(([x]) => x.toLowerCase() !== a.trim().toLowerCase()),
    ]);
    setA("");
    setB("");
  };

  return (
    <main className="lpage">
      <h1>{t(`lilo.tabs.${kind}`)}</h1>
      <p className="lhint">{t(`lilo.${kind}.hint`)}</p>
      <form className="lform" onSubmit={add}>
        <input
          className="linput"
          value={a}
          onChange={(e) => setA(e.target.value)}
          aria-label={t(`lilo.${kind}.from`)}
          placeholder={t(`lilo.${kind}.from`)}
        />
        <input
          className="linput"
          value={b}
          onChange={(e) => setB(e.target.value)}
          aria-label={t(`lilo.${kind}.to`)}
          placeholder={t(`lilo.${kind}.to`)}
        />
        <button type="submit" className="lprimary">
          {t("lilo.add")}
        </button>
      </form>
      {rows.length > 0 && (
        <div className="lcard llist">
          {rows.map(([from, to]) => (
            <div key={from} className="lline">
              <div className="lfrom">{from}</div>
              <div className="lto">{to}</div>
              <button
                type="button"
                className="lplain"
                onClick={() =>
                  write(
                    kind,
                    rows.filter(([x]) => x !== from),
                  )
                }
              >
                {t("lilo.remove")}
              </button>
            </div>
          ))}
        </div>
      )}
    </main>
  );
};
