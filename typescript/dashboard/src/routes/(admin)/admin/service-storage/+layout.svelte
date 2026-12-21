<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Heading, Stack, Tab, Tabs } from 'carbon-components-svelte';
	import Meter from 'carbon-icons-svelte/lib/Meter.svelte';
	import ServerDns from 'carbon-icons-svelte/lib/ServerDns.svelte';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	/** Both pages take `service_storage.manage`, which opening the section already needs. */
	const tabs: { href: string; label: string; icon: typeof Meter }[] = $derived([
		{ href: resolve('/(admin)/admin/service-storage/limits'), label: m.storage_nav_limits(), icon: Meter },
		{ href: resolve('/(admin)/admin/service-storage/connection'), label: m.storage_nav_connection(), icon: ServerDns }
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
	<Heading type="heading-04">{m.admin_service_storage()}</Heading>

	<!-- Each tab is a page of its own: a link, marked current on its page. -->
	<Tabs navigation selected={current} aria-label={m.admin_service_storage()}>
		{#each tabs as tab (tab.href)}
			<Tab href={tab.href} label={tab.label} icon={tab.icon} />
		{/each}
	</Tabs>

	{@render children()}
</Stack>
