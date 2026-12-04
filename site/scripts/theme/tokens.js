// Design tokens are CSS custom properties; scripts read the resolved value.
export const cssVar = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
