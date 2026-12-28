/** What the user teaches Lilo: phrases, places and words. */
import React, { useState } from "react";
import { useTranslation } from "../shared/i18n";
import { type PageProps } from "../shared/store";
import { CommandsPage, PairsPage } from "./Lists";

// Routines were called snippets once, and their file still is.
const PARTS = ["snippets", "commands", "dictionary"] as const;

export const TeachPage: React.FC<PageProps> = (props) => {
  const { t } = useTranslation();
  const [part, setPart] = useState<(typeof PARTS)[number]>("snippets");
  return (
    <main className="lpage">
      <h1>{t("lilo.tabs.teach")}</h1>
      <div className="ltabs">
        {PARTS.map((id) => (
          <button
            key={id}
            type="button"
            aria-pressed={part === id}
            onClick={() => setPart(id)}
          >
            {t(`lilo.tabs.${id}`)}
          </button>
        ))}
      </div>
      {part === "commands" ? (
        <CommandsPage {...props} />
      ) : (
        <PairsPage key={part} kind={part} {...props} />
      )}
    </main>
  );
};
