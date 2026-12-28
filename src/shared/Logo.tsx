import React from "react";

/** Lilo's logo without its tile, in the colour of the text around it. The same
 * drawing as src-tauri/icons/icon-small.svg. */
export const Logo: React.FC<{ height: number }> = ({ height }) => (
  <svg
    className="llogo"
    viewBox="4 9 94 73"
    height={height}
    width={(height * 94) / 73}
    aria-hidden="true"
  >
    <path
      d="M10 72C27 67 42 42 40 25C38 11 25 13 24 31C22 56 30 80 42 76C59 71 68 42 66 25C64 11 51 13 50 31C48 56 56 80 68 76C74 74 78 70 81 64"
      fill="none"
      stroke="currentColor"
      strokeWidth={9}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <circle cx="90" cy="45" r="7" fill="currentColor" />
  </svg>
);
