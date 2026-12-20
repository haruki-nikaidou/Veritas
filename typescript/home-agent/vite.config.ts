import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { svelteDevtools } from '@sveltejs/vite-devtools-svelte';
import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-bun';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [
		svelteDevtools(),
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) => filename.split(/[/\\]/).includes('node_modules') ? undefined : true,
				experimental: { async: true }
			},
			adapter: adapter(),
			// SvelteKit adds a per-response nonce for its own bootstrap script, so
			// no inline script runs without one. In dev it also allows inline
			// <style>, which Vite injects.
			csp: {
				mode: 'auto',
				directives: {
					'default-src': ['self'],
					// WebAssembly, not `eval`: the Markdown editor and the code blocks
					// highlight with Shiki, whose regular expressions run on Oniguruma
					// compiled to it.
					'script-src': ['self', 'wasm-unsafe-eval'],
					'style-src': ['self'],
					// Style attributes: app.html's wrapper and shadcn-svelte components
					// render them. They cannot run script.
					'style-src-attr': ['unsafe-inline'],
					// Member avatars are `https` URLs on other origins.
					'img-src': ['self', 'https:'],
					'object-src': ['none'],
					'base-uri': ['self'],
					'frame-ancestors': ['none']
					// No `form-action`: browsers apply it to the redirect after a
					// submission, and signing out redirects to the dashboard's origin.
				}
			},
			experimental: { remoteFunctions: true }
		}),

		paraglideVitePlugin({
			project: './project.inlang',
			outdir: './src/lib/paraglide',
			emitTsDeclarations: true
		})
	],
	// The Markdown editor highlights in the browser only: keep Shiki out of the server bundle.
	define: { __ENABLE_CARTA_SSR_HIGHLIGHTER__: false },
	// The dashboard has 5173, the torrent manager 5174 and bookkeeping 5175;
	// `app_origins` in `@base/site_metadata` names this origin, so the port never moves.
	server: { port: 5176, strictPort: true },
	devtools: { apply: 'serve', clientAuth: true }
});
