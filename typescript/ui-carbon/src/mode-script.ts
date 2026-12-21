import { MODE_KEY, THEMES } from './theme.js';

/**
 * The script that sets `<html theme>` from the member's mode before the first
 * paint, as `mode` does after it. An app's `app.html` holds
 * `<script nonce="%sveltekit.nonce%">%ui-carbon.mode%</script>`, and its
 * server hook puts this in place of the placeholder.
 */
export const MODE_SCRIPT = `(() => {
	const mode = localStorage.getItem(${JSON.stringify(MODE_KEY)});
	const dark = mode === 'dark' || (mode !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
	document.documentElement.setAttribute('theme', dark ? ${JSON.stringify(THEMES.dark)} : ${JSON.stringify(THEMES.light)});
})();`;
