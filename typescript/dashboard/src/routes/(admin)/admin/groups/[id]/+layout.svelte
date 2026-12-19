<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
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
</script>

<div class="flex flex-col gap-6">
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/(admin)/admin/groups')}>{m.admin_groups()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#each details.ancestors as ancestor (ancestor.id)}
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Link href={resolve('/(admin)/admin/groups/[id]', { id: ancestor.id })}>
						{ancestor.name}
					</Breadcrumb.Link>
				</Breadcrumb.Item>
			{/each}
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{details.group.name}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>

	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">{details.group.name}</h1>
		<p class="text-sm text-muted-foreground">{details.group.slug}</p>
	</div>

	<nav class="flex gap-1 border-b pb-2">
		{#each tabs as tab (tab.href)}
			{@const active = page.url.pathname === linkPath(tab.href)}
			<Button
				href={tab.href}
				variant={active ? 'secondary' : 'ghost'}
				size="sm"
				aria-current={active ? 'page' : undefined}
			>
				{tab.label}
			</Button>
		{/each}
	</nav>

	{@render children()}
</div>
