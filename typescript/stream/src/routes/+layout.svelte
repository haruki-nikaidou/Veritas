<script lang="ts">
	import './layout.css';
	import { asset } from '$app/paths';
	import { ModeWatcher } from 'mode-watcher';
	import { Toaster } from 'ui-shadcn/sonner';
	import * as Tooltip from 'ui-shadcn/tooltip';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	/**
	 * What every page has. The bars around them are the layouts' below: the
	 * header of `(app)`, the sidebar of `admin`; the player has none.
	 */
	let { data, children }: LayoutProps = $props();
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<Tooltip.Provider>
	{@render children()}
</Tooltip.Provider>

<!-- app.html sets the mode before the first paint: its script carries the CSP nonce. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster />
