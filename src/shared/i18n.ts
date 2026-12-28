/** Text labels, looked up by path, with {{names}} filled in. */
import labels from "./en.json";

type Values = Record<string, string | number>;

const find = (path: string) =>
  path
    .split(".")
    .reduce<unknown>(
      (node, key) => (node as Record<string, unknown> | undefined)?.[key],
      labels,
    );

const t = (path: string, values: Values = {}): string => {
  const text = find(path);
  if (typeof text !== "string") return path;
  return text.replace(/\{\{(\w+)\}\}/g, (_, name) => String(values[name] ?? ""));
};

const translation = { t, i18n: { language: "en-US" } };

export const useTranslation = () => translation;
