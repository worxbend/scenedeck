/* ============================================================================
   The app recreations.
   ============================================================================
   Every interactive panel on the page is a rebuild of a real SceneDeck screen,
   not a screenshot: it themes with the site, stays sharp at any zoom, and can
   be operated with a keyboard. The data is representative, and the page says
   so wherever a number appears.
   ========================================================================== */

/* ---- Fixtures ------------------------------------------------------------ */
/* A believable mid-size collection: six primary scenes plus the utility scenes
   that motivate the whole role system. */

export const SCENES = [
  { name: "Main Cam", accent: "--acc-indigo" },
  { name: "Code + Cam", accent: "--acc-teal" },
  { name: "Full Screen Share", accent: "--acc-blue" },
  { name: "Game Capture", accent: "--acc-purple" },
  { name: "BRB", accent: "--acc-orange" },
  { name: "Starting Soon", accent: "--acc-green" },
];

export const CHANNELS = [
  { name: "Desktop Audio", level: 0.72, muted: false, locked: false },
  { name: "Mic/Aux", level: 0.84, muted: false, locked: true },
  { name: "Game", level: 0.61, muted: false, locked: false },
  { name: "Music", level: 0.38, muted: true, locked: false },
  { name: "Discord", level: 0.55, muted: false, locked: false },
];

export const ACCENTS = [
  { token: "--acc-indigo", label: "Indigo" },
  { token: "--acc-purple", label: "Purple" },
  { token: "--acc-blue", label: "Blue" },
  { token: "--acc-teal", label: "Teal" },
  { token: "--acc-green", label: "Green" },
  { token: "--acc-orange", label: "Orange" },
  { token: "--acc-red", label: "Red" },
];
