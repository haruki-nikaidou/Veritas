import { MODE_KEY, THEMES, type Mode } from './theme.js';

const MODES: readonly Mode[] = ['light', 'dark', 'system'];
const DARK = '(prefers-color-scheme: dark)';

function stored(): Mode {
	const value = localStorage.getItem(MODE_KEY);
	return MODES.find((mode) => mode === value) ?? 'system';
}

/** Show `mode` as its Carbon theme on `<html>`. */
function apply(mode: Mode) {
	const dark = mode === 'dark' || (mode === 'system' && matchMedia(DARK).matches);
	document.documentElement.setAttribute('theme', dark ? THEMES.dark : THEMES.light);
}

/**
 * The member's colour mode, kept in the browser. Setting `current` saves and
 * shows it; under `system`, the page follows the system's scheme as it
 * changes. On the server it is always `system`.
 */
class ColourMode {
	#current = $state<Mode>(typeof window === 'undefined' ? 'system' : stored());

	constructor() {
		if (typeof window === 'undefined') return;
		matchMedia(DARK).addEventListener('change', () => {
			if (this.#current === 'system') apply('system');
		});
	}

	get current(): Mode {
		return this.#current;
	}

	set current(mode: Mode) {
		this.#current = mode;
		localStorage.setItem(MODE_KEY, mode);
		apply(mode);
	}
}

export const mode = new ColourMode();
export type { Mode };
