<script lang="ts">
	import Locked from 'carbon-icons-svelte/lib/Locked.svelte';
	import { resolve } from '$app/paths';
	import PageTitle from '#lib/components/page-title.svelte';
	import SiteList from '#lib/components/site-list.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { sites } from '#lib/sites.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const usable = $derived((await sites()).filter((site) => site.configured));
</script>

<PageTitle parts={[m.nav_pt()]} />

<SiteList
	title={m.nav_pt()}
	icon={Locked}
	sites={usable.map(({ id, name }) => ({ id, name, href: resolve('/pt/[site]', { site: id }) }))}
	none={m.pt_none_title()}
	manage={data.can.manage}
/>
