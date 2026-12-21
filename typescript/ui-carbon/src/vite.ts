import { createTheme } from 'carbon-components-svelte/src/Theme/create-theme.js';
import type { Plugin } from 'vite';
import { BRAND, THEMES } from './theme.js';

const ALL_CSS = /\/carbon-components-svelte\/css\/all\.css(?:\?.*)?$/;
const FONT_FACE = /@font-face\s*\{[^}]*\}/g;
/** The contextual tokens `<Layer>` gives the second layer: `--cds-layer`, `--cds-field`, ... */
const LAYER_TWO = /\.bx--layer-two\{([^}]*)\}/;

/**
 * Carbon's `all.css` as the apps serve it:
 * - without its `@font-face` rules, which load IBM Plex from IBM's CDN and
 *   which the content security policy refuses (`ui-carbon/styles` brings the
 *   fonts from this origin);
 * - with the brand's tokens for each theme of {@link THEMES};
 * - with what is inside a `Tile` on the second layer, as Carbon's layering
 *   asks: a tile is drawn on the first layer, so its fields and tables take
 *   the second layer's colours instead of vanishing into the tile. It is
 *   what wrapping every tile's content in `<Layer>` would do, at no
 *   specificity, so a modal rendered inside a tile keeps its own layer.
 */
export function carbon(): Plugin {
	const tokens = Object.values(THEMES)
		.map((theme) => createTheme({ theme, brand: BRAND }).css())
		.join('\n');
	return {
		name: 'ui-carbon',
		enforce: 'pre',
		transform(code, id) {
			if (!ALL_CSS.test(id)) return;
			const layerTwo = LAYER_TWO.exec(code)?.[1];
			if (layerTwo === undefined) throw new Error('ui-carbon: all.css has no .bx--layer-two rule');
			const tiles = `:where(.bx--tile)>:where(*){${layerTwo}}`;
			return { code: `${code.replace(FONT_FACE, '')}\n${tokens}\n${tiles}`, map: null };
		}
	};
}
