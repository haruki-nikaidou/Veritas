<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconGauge, IconServer2, type Icon } from '@tabler/icons-svelte';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	/** Both pages take `service_storage.manage`, which opening the section already needs. */
	const tabs: { href: string; label: string; icon: Icon }[] = $derived([
		{ href: resolve('/(admin)/admin/service-storage/limits'), label: m.storage_nav_limits(), icon: IconGauge },
		{ href: resolve('/(admin)/admin/service-storage/connection'), label: m.storage_nav_connection(), icon: IconServer2 }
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
	<h1 class="text-2xl font-semibold">{m.admin_service_storage()}</h1>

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
