import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { svelteDevtools } from '@sveltejs/vite-devtools-svelte';
import { carbon } from 'ui-carbon/vite';
import adapter from '@sveltejs/adapter-bun';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [
		svelteDevtools(),
		carbon(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) => filename.split(/[/\\]/).includes('node_modules') ? undefined : true,
				experimental: { async: true }
			},
			// A private site is asked at most once in 10 seconds, so an answer may
			// take a minute; Bun closes a connection silent for 10 seconds.
			adapter: adapter({ serverOptions: { idleTimeout: 120 } }),
			// SvelteKit adds a per-response nonce for its own bootstrap script, so
			// no inline script runs without one. In dev it also allows inline
			// <style>, which Vite injects.
			csp: {
				mode: 'auto',
				directives: {
					'default-src': ['self'],
					'script-src': ['self'],
					'style-src': ['self'],
					// Style attributes: app.html's wrapper and Carbon components render
					// them. They cannot run script.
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
	// The dashboard has 5173; `app_origins` in `@base/site_metadata` names
	// this origin, so the port never moves.
	server: { port: 5174, strictPort: true },
	devtools: { apply: 'serve', clientAuth: true }
});
