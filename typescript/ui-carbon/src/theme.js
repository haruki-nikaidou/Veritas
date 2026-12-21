// JavaScript, not TypeScript: vite.ts imports it, and Node loads an app's
// Vite config without rewriting `./theme.js` to a `.ts` file.

/** The brand colour: the theme builder's Indigo preset. */
export const BRAND = '#4f46e5';

/**
 * The Carbon theme of each colour mode.
 * @satisfies {Record<string, import('carbon-components-svelte/src/Theme/Theme.svelte').CarbonTheme>}
 */
export const THEMES = /** @type {const} */ ({ light: 'g10', dark: 'g100' });

/** @typedef {keyof typeof THEMES | 'system'} Mode A member's colour mode: one of {@link THEMES}, or the system's. */

/** Where the browser keeps the member's {@link Mode}. */
export const MODE_KEY = 'theme-mode';
