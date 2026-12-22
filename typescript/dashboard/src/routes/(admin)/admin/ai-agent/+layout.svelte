<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Heading, Stack, Tab, Tabs } from 'carbon-components-svelte';
	import Debug from 'carbon-icons-svelte/lib/Debug.svelte';
	import Money from 'carbon-icons-svelte/lib/Money.svelte';
	import ServerDns from 'carbon-icons-svelte/lib/ServerDns.svelte';
	import SettingsAdjust from 'carbon-icons-svelte/lib/SettingsAdjust.svelte';
	import { can } from '#lib/abilities.js';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	/** Spend takes `ai_agent.spend_control`, Bug Report `ai_agent.use`; the other pages take `ai_agent.manage`. */
	const tabs: { href: string; label: string; icon: typeof Money }[] = $derived([
		...(can(data.abilities, 'ai_agent.spend_control')
			? [{ href: resolve('/(admin)/admin/ai-agent/spend'), label: m.ai_nav_spend(), icon: Money }]
			: []),
		...(can(data.abilities, 'ai_agent.manage')
			? [
					{ href: resolve('/(admin)/admin/ai-agent/providers'), label: m.ai_nav_providers(), icon: ServerDns },
					{ href: resolve('/(admin)/admin/ai-agent/system'), label: m.ai_nav_system(), icon: SettingsAdjust }
				]
			: []),
		...(can(data.abilities, 'ai_agent.use')
			? [{ href: resolve('/(admin)/admin/ai-agent/bug-reports'), label: m.ai_nav_bug_reports(), icon: Debug }]
			: [])
	]);

	/** The tab of the current page: the one whose path it is or lies under (-1 for none). */
	const current = $derived.by(() => {
		const path = page.url.pathname;
		return tabs.findIndex((tab) => {
			const target = linkPath(tab.href);
			return path === target || path.startsWith(`${target}/`);
		});
	});
</script>

<Stack gap={6}>
	<Heading type="heading-04">{m.admin_ai_agent()}</Heading>

	<!-- Each tab is a page of its own: a link, marked current on its page. -->
	<Tabs navigation selected={current} aria-label={m.admin_ai_agent()}>
		{#each tabs as tab (tab.href)}
			<Tab href={tab.href} label={tab.label} icon={tab.icon} />
		{/each}
	</Tabs>

	{@render children()}
</Stack>
