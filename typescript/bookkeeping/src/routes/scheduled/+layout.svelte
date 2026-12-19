<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import * as NavigationMenu from '#lib/components/ui/navigation-menu/index.js';
	import { navigationMenuTriggerStyle } from '#lib/components/ui/navigation-menu/navigation-menu-trigger.svelte';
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

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{m.nav_scheduled()}</h1>
		<NavigationMenu.Root viewport={false} class="max-w-full flex-none justify-start">
			<NavigationMenu.List class="flex-wrap justify-start gap-1">
				{#each tabs as tab (tab.href)}
					<NavigationMenu.Item>
						<NavigationMenu.Link
							href={resolve(tab.href)}
							active={page.route.id === tab.href}
							class={navigationMenuTriggerStyle({ class: 'max-sm:px-3' })}
						>
							{tab.label}
						</NavigationMenu.Link>
					</NavigationMenu.Item>
				{/each}
			</NavigationMenu.List>
		</NavigationMenu.Root>
		{@render children()}
	</div>
</div>
