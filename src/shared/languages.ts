const names = new Intl.DisplayNames(["en"], { type: "language" });

/** "id" → "Indonesian". */
export const languageName = (code: string) => {
  // An old code for Javanese, which the browser doesn't know.
  const known = code === "jw" ? "jv" : code;
  return names.of(known) ?? code;
};
