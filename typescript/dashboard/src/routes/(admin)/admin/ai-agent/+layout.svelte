<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { can } from '#lib/abilities.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	/** Providers and skills take `ai_agent.manage`; spend takes `ai_agent.spend_control`. */
	const tabs = $derived([
		...(can(data.abilities, 'ai_agent.manage')
			? [
					{ href: resolve('/(admin)/admin/ai-agent'), label: m.ai_nav_providers() },
					{ href: resolve('/(admin)/admin/ai-agent/skills'), label: m.ai_nav_skills() }
				]
			: []),
		...(can(data.abilities, 'ai_agent.spend_control')
			? [{ href: resolve('/(admin)/admin/ai-agent/spend'), label: m.ai_nav_spend() }]
			: [])
	]);
</script>

<div class="flex flex-col gap-6">
	<h1 class="text-2xl font-semibold">{m.admin_ai_agent()}</h1>

	<nav class="flex gap-1 border-b pb-2">
		{#each tabs as tab (tab.href)}
			<Button
				href={tab.href}
				variant={page.url.pathname === tab.href ? 'secondary' : 'ghost'}
				size="sm"
				aria-current={page.url.pathname === tab.href ? 'page' : undefined}
			>
				{tab.label}
			</Button>
		{/each}
	</nav>

	{@render children()}
</div>
