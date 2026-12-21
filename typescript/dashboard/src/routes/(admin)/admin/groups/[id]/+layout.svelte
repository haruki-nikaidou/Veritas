<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Breadcrumb, BreadcrumbItem, Heading, Stack, Tab, Tabs } from 'carbon-components-svelte';
	import { groupDetails } from '#lib/groups.remote.js';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { params, children }: LayoutProps = $props();

	const details = $derived(await groupDetails(params.id));

	const tabs = $derived([
		{ href: resolve('/(admin)/admin/groups/[id]', { id: details.group.id }), label: m.group_tab_overview() },
		{ href: resolve('/(admin)/admin/groups/[id]/members', { id: details.group.id }), label: m.group_tab_members() },
		{ href: resolve('/(admin)/admin/groups/[id]/roles', { id: details.group.id }), label: m.group_tab_roles() }
	]);

	/** The tab whose page this is (-1 for none). */
	const current = $derived(tabs.findIndex((tab) => page.url.pathname === linkPath(tab.href)));
</script>

<Stack gap={6}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/groups')}>{m.admin_groups()}</BreadcrumbItem>
		{#each details.ancestors as ancestor (ancestor.id)}
			<BreadcrumbItem href={resolve('/(admin)/admin/groups/[id]', { id: ancestor.id })}>
				{ancestor.name}
			</BreadcrumbItem>
		{/each}
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props}>{details.group.name}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<Stack gap={2}>
		<Heading type="heading-04">{details.group.name}</Heading>
		<p class="slug">{details.group.slug}</p>
	</Stack>

	<!-- Each tab is a page of its own: a link, marked current on its page. -->
	<Tabs navigation selected={current} aria-label={details.group.name}>
		{#each tabs as tab (tab.href)}
			<Tab href={tab.href} label={tab.label} />
		{/each}
	</Tabs>

	{@render children()}
</Stack>

<style>
	.slug {
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
		line-height: var(--cds-body-compact-01-line-height);
	}
</style>
