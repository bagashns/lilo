/** The menu icons: plain shapes, one thin line, nothing extra. On a grid of 24. */
import React from "react";

const draw = (lines: string) => {
  const Icon: React.FC<{ size: number }> = ({ size }) => (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={lines} />
    </svg>
  );
  return Icon;
};

export const HomeIcon = draw("M4.5 10.5 12 4.5l7.5 6V19.5h-15Z");
export const MemoryIcon = draw(
  "M5 4.5h14v15H5ZM8.5 9.5h7M8.5 14.5h4",
);
export const RoutinesIcon = draw(
  "M19.5 12a7.5 7.5 0 1 1-2.3-5.4M19.5 4v4h-4",
);
export const CommandsIcon = draw("M5 7l5 5-5 5M13 17h6");
export const DictionaryIcon = draw(
  "M12 7v12.5C10.5 18.2 8 17.5 4 17.5V5c4 0 6.5.7 8 2 1.5-1.3 4-2 8-2v12.5c-4 0-6.5.7-8 2",
);
export const ActivityIcon = draw(
  "M19.5 12a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM12 7.5V12l3 2",
);
export const SettingsIcon = draw(
  "M4 8h9M18 8h2M4 16h2M11 16h9M18 8a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0ZM11 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0Z",
);
export const GeneralIcon = draw(
  "M8.5 7h7a5 5 0 0 1 0 10h-7a5 5 0 0 1 0-10ZM11 12a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0Z",
);
export const SoundIcon = draw(
  "M5 10v4M9.7 6v12M14.3 8.5v7M19 10.5v3",
);
export const ModelIcon = draw("M4.5 4.5h15v15h-15ZM9 9h6v6H9Z");
export const SystemIcon = draw("M4 5h16v11H4ZM8.5 19.5h7");
export const IslandIcon = draw("M4 5h16v14H4ZM9.5 8.5h5");
export const DataIcon = draw("M4 18.5v-13h5.5l2 2.5H20v10.5Z");
export const AboutIcon = draw(
  "M19.5 12a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM12 11.5V16M12 8.2v0",
);
