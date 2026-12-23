<script lang="ts">
	import ClosedCaption from 'carbon-icons-svelte/lib/ClosedCaption.svelte';
	import { resolve } from '$app/paths';
	import SiteList from '#lib/components/site-list.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { sites } from '#lib/sites.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const usable = $derived((await sites()).filter((site) => site.configured && site.offersSubtitles));
</script>

<SiteList
	title={m.nav_subtitles()}
	icon={ClosedCaption}
	sites={usable.map(({ id, name }) => ({ id, name, href: resolve('/subtitles/[site]', { site: id }) }))}
	none={m.subtitles_none_title()}
	manage={data.can.manage}
/>
