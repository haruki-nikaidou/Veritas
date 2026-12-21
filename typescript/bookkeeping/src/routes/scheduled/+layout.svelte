<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Tab, Tabs, Text } from 'carbon-components-svelte';
	import Page from '#lib/components/page.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	/** What is scheduled, a tab each with its own path. */
	const tabs = $derived([
		{ href: '/scheduled/bills', label: m.scheduled_bills() },
		{ href: '/scheduled/subscriptions', label: m.scheduled_subscriptions() },
		{ href: '/scheduled/investments', label: m.scheduled_investments() }
	] as const);
</script>

<Page>
	<Text tag="h1" type="heading-05">{m.nav_scheduled()}</Text>
	<Tabs navigation selected={tabs.findIndex((tab) => page.route.id === tab.href)}>
		{#each tabs as tab (tab.href)}
			<Tab href={resolve(tab.href)} label={tab.label} />
		{/each}
	</Tabs>
	{@render children()}
</Page>
