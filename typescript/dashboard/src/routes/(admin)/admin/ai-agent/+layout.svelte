<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconAdjustments, IconBook, IconCoin, IconServer2, type Icon } from '@tabler/icons-svelte';
	import { can } from '#lib/abilities.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	/** Spend takes `ai_agent.spend_control`; the other pages take `ai_agent.manage`. */
	const tabs: { href: string; label: string; icon: Icon }[] = $derived([
		...(can(data.abilities, 'ai_agent.spend_control')
			? [{ href: resolve('/(admin)/admin/ai-agent/spend'), label: m.ai_nav_spend(), icon: IconCoin }]
			: []),
		...(can(data.abilities, 'ai_agent.manage')
			? [
					{ href: resolve('/(admin)/admin/ai-agent/providers'), label: m.ai_nav_providers(), icon: IconServer2 },
					{ href: resolve('/(admin)/admin/ai-agent/skills'), label: m.ai_nav_skills(), icon: IconBook },
					{ href: resolve('/(admin)/admin/ai-agent/system'), label: m.ai_nav_system(), icon: IconAdjustments }
				]
			: [])
	]);

	/** The tab of the current page: the one whose path it is or lies under. */
	const current = $derived.by(() => {
		const path = page.url.pathname;
		return (
			tabs.find((tab) => {
				const target = linkPath(tab.href);
				return path === target || path.startsWith(`${target}/`);
			})?.href ?? ''
		);
	});

	/**
	 * Enter and Space follow the tab's link. The tabs would otherwise only
	 * select it, and preventing that keeps them from doing so.
	 */
	function follow(event: KeyboardEvent & { currentTarget: HTMLElement }) {
		if (event.key !== 'Enter' && event.key !== ' ') return;
		event.preventDefault();
		event.currentTarget.click();
	}
</script>

<div class="flex flex-col gap-6">
	<h1 class="text-2xl font-semibold">{m.admin_ai_agent()}</h1>

	<!-- Each tab is a page of its own: the current page selects the tab, and a tab is selected by following its link. -->
	<Tabs.Root bind:value={() => current, () => {}} activationMode="manual">
		<!-- Narrow screens show the tabs' icons only; the label stays for screen readers. -->
		<Tabs.List class="w-full">
			{#each tabs as tab (tab.href)}
				<Tabs.Trigger value={tab.href} title={tab.label} onkeydown={follow}>
					{#snippet child({ props })}
						<a {...props} href={tab.href} type={undefined}>
							<tab.icon />
							<span class="max-sm:sr-only">{tab.label}</span>
						</a>
					{/snippet}
				</Tabs.Trigger>
			{/each}
		</Tabs.List>
	</Tabs.Root>

	{@render children()}
</div>
