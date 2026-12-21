<script lang="ts">
	import 'ui-carbon/styles';
	import { asset } from '$app/paths';
	import { onMount } from 'svelte';
	import Toaster from 'ui-carbon/toaster.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	// Dialogs, pickers and passkey buttons work once the page is hydrated; a
	// browser test waits for this.
	onMount(() => {
		document.documentElement.dataset.hydrated = 'true';
	});
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{data.site.name}</title>
	<meta name="description" content={data.site.description} />
</svelte:head>

{@render children()}

<Toaster labelText={m.toast_label()} closeButtonDescription={m.toast_close()} />
