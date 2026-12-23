<script lang="ts">
	import PageHeader from '#lib/components/page-header.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PreferencesCard from '#lib/components/preferences-card.svelte';
	import SearchBackendCard from '#lib/components/search-backend-card.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	/** The member's preferences, and, for a member who may manage the agent, its web search. */
	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.nav_settings()]} />

<PageHeader>
	<h1 class="truncate text-sm font-medium">{m.nav_settings()}</h1>
</PageHeader>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h2 class="text-xl font-semibold">{m.nav_settings()}</h2>
		<PreferencesCard />
		{#if data.can.manage}
			<SearchBackendCard />
		{/if}
	</div>
</div>
