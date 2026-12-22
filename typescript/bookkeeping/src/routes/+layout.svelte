<script lang="ts">
	import 'ui-carbon/styles';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { MenuDivider, MenuItem, MenuItemRadioGroup } from 'carbon-components-svelte';
	import Calendar from 'carbon-icons-svelte/lib/Calendar.svelte';
	import Category from 'carbon-icons-svelte/lib/Category.svelte';
	import ChartColumn from 'carbon-icons-svelte/lib/ChartColumn.svelte';
	import Contrast from 'carbon-icons-svelte/lib/Contrast.svelte';
	import Home from 'carbon-icons-svelte/lib/Home.svelte';
	import ListBulleted from 'carbon-icons-svelte/lib/ListBulleted.svelte';
	import Logout from 'carbon-icons-svelte/lib/Logout.svelte';
	import Settings from 'carbon-icons-svelte/lib/Settings.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import UserMultiple from 'carbon-icons-svelte/lib/UserMultiple.svelte';
	import Wallet from 'carbon-icons-svelte/lib/Wallet.svelte';
	import AppFrame from 'ui-carbon/app-frame.svelte';
	import { mode, type Mode } from 'ui-carbon/mode';
	import Toaster from 'ui-carbon/toaster.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;
	let viewForm = $state<HTMLFormElement>();

	type Section = '/' | '/transactions' | '/accounts' | '/scheduled' | '/categories' | '/statistics' | '/settings';

	/** The application's sections; Settings only for a member who manages currencies. */
	const sections = $derived<{ href: Section; label: string; icon: typeof Home }[]>([
		{ href: '/', label: m.nav_home(), icon: Home },
		{ href: '/transactions', label: m.nav_transactions(), icon: ListBulleted },
		{ href: '/accounts', label: m.nav_accounts(), icon: Wallet },
		{ href: '/scheduled', label: m.nav_scheduled(), icon: Calendar },
		{ href: '/categories', label: m.nav_categories(), icon: Category },
		{ href: '/statistics', label: m.nav_statistics(), icon: ChartColumn },
		...(data.can.control ? [{ href: '/settings' as const, label: m.nav_settings(), icon: Settings }] : [])
	]);

	/** Whether the page is in `section`: `/accounts/[id]` is under Accounts. */
	function isCurrent(section: Section): boolean {
		const route = page.route.id ?? '';
		return section === '/' ? route === '/' : route === section || route.startsWith(`${section}/`);
	}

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

<AppFrame
	siteName={data.site.name}
	appName={m.app_title()}
	home={resolve('/')}
	logo={asset('logo.svg')}
	sections={sections.map((section) => ({ ...section, href: resolve(section.href), current: isCurrent(section.href) }))}
	memberName={data.memberName}
	memberAvatar={data.memberAvatar}
	toggleLabel={m.nav_toggle()}
	skipLabel={m.nav_skip()}
>
	{#snippet menu()}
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
	{/snippet}
	{@render children()}
</AppFrame>

<Toaster labelText={m.toast_label()} closeButtonDescription={m.toast_close()} />
