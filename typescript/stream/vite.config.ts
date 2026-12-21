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
					'script-src': ['self'],
					'style-src': ['self'],
					// Style attributes: app.html's wrapper and shadcn-svelte components
					// render them. They cannot run script.
					'style-src-attr': ['unsafe-inline'],
					// Member avatars are `https` URLs on other origins.
					'img-src': ['self', 'https:'],
					// video.js's icon font is a `data:` URL in its stylesheet.
					'font-src': ['self', 'data:'],
					// The player feeds the video element from a MediaSource (`blob:`),
					// and VHS runs its transmuxer in a `blob:` worker.
					'media-src': ['self', 'blob:'],
					'worker-src': ['self', 'blob:'],
					// The player fetches the HLS files from the platform bucket, whose
					// origin is a setting: any `https` one, or a local one in development.
					'connect-src': ['self', 'https:', 'http://localhost:*', 'http://127.0.0.1:*'],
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
	// The dashboard has 5173 and the other apps the ports after it;
	// `app_origins` in `@base/site_metadata` names this origin, so the port
	// never moves.
	server: { port: 5177, strictPort: true },
	devtools: { apply: 'serve', clientAuth: true }
});
