import { type VoiceModel } from "./bindings";

/** Percent of words wrong, up to which a grade is given. */
const GRADES: [number, string][] = [
  [4, "A+"],
  [6, "A"],
  [8, "A-"],
  [11, "B+"],
  [15, "B"],
  [20, "B-"],
  [30, "C"],
];

/** Seconds for a sentence, up to which a model is called this. */
const SPEEDS: [number, string][] = [
  [1, "fastest"],
  [2.5, "fast"],
  [5, "medium"],
  [9, "slow"],
];

export const speedOf = ({ seconds }: VoiceModel) =>
  SPEEDS.find(([most]) => seconds <= most)?.[1] ?? "slowest";

/** The same languages under two names. */
const TWINS: Record<string, string> = { fil: "tl", tl: "fil" };

export const errorRate = (model: VoiceModel, code: string) =>
  model.errors[code] ?? model.errors[TWINS[code] ?? ""];

/** How well a model hears a language: a grade, "?" when nobody measured it, or
 * nothing when it doesn't know the language. */
export const gradeOf = (model: VoiceModel, code: string) => {
  const wrong = errorRate(model, code);
  if (wrong !== undefined) {
    return GRADES.find(([most]) => wrong <= most)?.[1] ?? "D";
  }
  const known = [code, TWINS[code]].some((one) =>
    model.languages.includes(one),
  );
  return known ? "?" : "–";
};
