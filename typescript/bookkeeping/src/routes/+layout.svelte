<script lang="ts">
	import 'ui-carbon/styles';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { MediaQuery } from 'svelte/reactivity';
	import {
		MenuButton,
		MenuDivider,
		MenuItem,
		MenuItemRadioGroup,
		Tab,
		Tabs,
		UserAvatar
	} from 'carbon-components-svelte';
	import Calendar from 'carbon-icons-svelte/lib/Calendar.svelte';
	import Category from 'carbon-icons-svelte/lib/Category.svelte';
	import ChartColumn from 'carbon-icons-svelte/lib/ChartColumn.svelte';
	import Contrast from 'carbon-icons-svelte/lib/Contrast.svelte';
	import Home from 'carbon-icons-svelte/lib/Home.svelte';
	import ListBulleted from 'carbon-icons-svelte/lib/ListBulleted.svelte';
	import Logout from 'carbon-icons-svelte/lib/Logout.svelte';
	import Settings from 'carbon-icons-svelte/lib/Settings.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import UserAvatarIcon from 'carbon-icons-svelte/lib/UserAvatar.svelte';
	import UserMultiple from 'carbon-icons-svelte/lib/UserMultiple.svelte';
	import Wallet from 'carbon-icons-svelte/lib/Wallet.svelte';
	import { mode, type Mode } from 'ui-carbon/mode';
	import Toaster from 'ui-carbon/toaster.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;
	let viewForm = $state<HTMLFormElement>();

	type Tab = '/' | '/transactions' | '/accounts' | '/scheduled' | '/categories' | '/statistics' | '/settings';

	/** The application's tabs; Settings only for a member who manages currencies. */
	const tabs = $derived<{ href: Tab; label: string; icon: typeof Home }[]>([
		{ href: '/', label: m.nav_home(), icon: Home },
		{ href: '/transactions', label: m.nav_transactions(), icon: ListBulleted },
		{ href: '/accounts', label: m.nav_accounts(), icon: Wallet },
		{ href: '/scheduled', label: m.nav_scheduled(), icon: Calendar },
		{ href: '/categories', label: m.nav_categories(), icon: Category },
		{ href: '/statistics', label: m.nav_statistics(), icon: ChartColumn },
		...(data.can.control ? [{ href: '/settings' as const, label: m.nav_settings(), icon: Settings }] : [])
	]);

	/** Whether `tab` is the page's tab: `/accounts/[id]` is under Accounts. */
	function isCurrent(tab: Tab): boolean {
		const route = page.route.id ?? '';
		return tab === '/' ? route === '/' : route === tab || route.startsWith(`${tab}/`);
	}

	const current = $derived(tabs.findIndex((tab) => isCurrent(tab.href)));

	// Narrow screens show the tabs' icons only; each label stays its tab's name and tooltip.
	const narrow = new MediaQuery('max-width: 42rem');

	const THEMES: { mode: Mode; label: () => string }[] = [
		{ mode: 'light', label: m.nav_theme_light },
		{ mode: 'dark', label: m.nav_theme_dark },
		{ mode: 'system', label: m.nav_theme_system }
	];

	// Follows the page's data, which the menu item's post reloads.
	let all = $derived(data.all);
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} hidden></form>
{#if data.can.control}
	<!-- A full page load: every page loads again with the other books. -->
	<form bind:this={viewForm} method="POST" action={resolve('/view')} hidden>
		<input type="hidden" name="all" value={all ? '1' : ''} />
	</form>
{/if}

<div class="frame">
	<header>
		<a href={resolve('/')} class="brand">
			<img src={asset('logo.svg')} alt="" />
			<span class="site">{data.site.name}</span>
			<span class="app">{m.app_title()}</span>
		</a>
		<div class="tabs">
			<Tabs navigation selected={current} iconOnly={narrow.current}>
				{#each tabs as tab (tab.href)}
					<Tab href={resolve(tab.href)} label={tab.label} icon={tab.icon} />
				{/each}
			</Tabs>
		</div>
		<MenuButton kind="ghost" labelText={data.memberName} intrinsicAlign="end" class="member">
			<svelte:fragment slot="labelChildren">
				<UserAvatar
					size="sm"
					image={data.memberAvatar ?? undefined}
					imageDescription=""
					imageAttributes={{ referrerpolicy: 'no-referrer' }}
					icon={UserAvatarIcon}
				/>
				<span class="member-name">{data.memberName}</span>
			</svelte:fragment>
			{#if data.can.control}
				<MenuItem
					icon={UserMultiple}
					labelText={m.nav_everyone()}
					selectable
					bind:selected={all}
					on:click={() => queueMicrotask(() => viewForm?.requestSubmit())}
				/>
				<MenuDivider />
			{/if}
			<!-- The account pages are the dashboard's, on another origin. -->
			<MenuItem icon={User} labelText={m.nav_account()} on:click={() => location.assign(`${data.site.webOrigin}/account`)} />
			<MenuItem icon={Contrast} labelText={m.nav_theme()}>
				<MenuItemRadioGroup
					labelText={m.nav_theme()}
					bind:selectedId={
						() => `theme-${mode.current}`,
						(id) => (mode.current = THEMES.find((theme) => `theme-${theme.mode}` === id)?.mode ?? 'system')
					}
				>
					{#each THEMES as theme (theme.mode)}
						<MenuItem id="theme-{theme.mode}" labelText={theme.label()} />
					{/each}
				</MenuItemRadioGroup>
			</MenuItem>
			<MenuDivider />
			<MenuItem icon={Logout} labelText={m.nav_sign_out()} on:click={() => signOut.requestSubmit()} />
		</MenuButton>
	</header>
	<main>
		{@render children()}
	</main>
</div>

<Toaster labelText={m.toast_label()} closeButtonDescription={m.toast_close()} />

<style>
	.frame {
		display: flex;
		flex-direction: column;
		block-size: 100svh;
	}

	header {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-05);
		min-block-size: var(--cds-spacing-09);
		padding-inline: var(--cds-spacing-05);
		border-block-end: 1px solid var(--cds-border-subtle);
		background-color: var(--cds-layer);
	}

	.brand {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-inline-size: 0;
		color: var(--cds-text-primary);
		text-decoration: none;
	}

	.brand img {
		inline-size: var(--cds-spacing-06);
		block-size: var(--cds-spacing-06);
	}

	.site {
		overflow: hidden;
		font-weight: 600;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.app {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}

	.tabs {
		flex: 0 1 auto;
		min-inline-size: 0;
		align-self: flex-end;
	}

	header :global(.member) {
		flex-shrink: 1;
		min-inline-size: 0;
		max-inline-size: 14rem;
		margin-inline-start: auto;
	}

	.member-name {
		overflow: hidden;
		margin-inline-start: var(--cds-spacing-03);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	main {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-block-size: 0;
	}

	@media (max-width: 66rem) {
		.app {
			display: none;
		}
	}

	@media (max-width: 42rem) {
		header {
			gap: var(--cds-spacing-03);
			padding-inline: var(--cds-spacing-03);
		}

		.site,
		.member-name {
			position: absolute;
			overflow: hidden;
			inline-size: 1px;
			block-size: 1px;
			clip-path: inset(50%);
			white-space: nowrap;
		}
	}
</style>
