<script lang="ts">
	import 'ui-carbon/styles';
	import { MenuDivider, MenuItem, MenuItemRadioGroup } from 'carbon-components-svelte';
	import ClosedCaption from 'carbon-icons-svelte/lib/ClosedCaption.svelte';
	import Contrast from 'carbon-icons-svelte/lib/Contrast.svelte';
	import Download from 'carbon-icons-svelte/lib/Download.svelte';
	import Locked from 'carbon-icons-svelte/lib/Locked.svelte';
	import Logout from 'carbon-icons-svelte/lib/Logout.svelte';
	import Settings from 'carbon-icons-svelte/lib/Settings.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import AppFrame from 'ui-carbon/app-frame.svelte';
	import { mode, type Mode } from 'ui-carbon/mode';
	import Toaster from 'ui-carbon/toaster.svelte';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { Icon } from '#lib/actions.js';
	import { m } from '#lib/paraglide/messages.js';
	import { sites } from '#lib/sites.remote.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;

	/** Queried, not loaded: setting or removing an account on the Settings page changes the header. */
	const siteList = $derived(await sites());
	const mayUseSites = $derived(data.can.add || data.can.addArbitrary);

	/** The application's sections: those of the private sites only for a member who may add torrents. */
	const sections = $derived<{ href: '/' | '/pt' | '/subtitles' | '/settings'; label: string; icon: Icon }[]>([
		{ href: '/', label: m.nav_torrents(), icon: Download },
		...(mayUseSites ? [{ href: '/pt' as const, label: m.nav_pt(), icon: Locked }] : []),
		...(mayUseSites && siteList.some((site) => site.configured && site.offersSubtitles)
			? [{ href: '/subtitles' as const, label: m.nav_subtitles(), icon: ClosedCaption }]
			: []),
		{ href: '/settings', label: m.nav_settings(), icon: Settings }
	]);

	/** Whether the page is in the section at `href`, or is it. */
	function isCurrent(href: string): boolean {
		const route = page.route.id;
		return route === href || (href !== '/' && route !== null && route.startsWith(`${href}/`));
	}

	const MODES = $derived<{ mode: Mode; label: string }[]>([
		{ mode: 'light', label: m.nav_theme_light() },
		{ mode: 'dark', label: m.nav_theme_dark() },
		{ mode: 'system', label: m.nav_theme_system() }
	]);
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} hidden></form>

<AppFrame
	siteName={data.site.name}
	appName={m.app_title()}
	home={resolve('/')}
	logo={asset('logo.svg')}
	sections={sections.map((section) => ({
		...section,
		href: resolve(section.href),
		current: isCurrent(section.href)
	}))}
	memberName={data.memberName}
	memberAvatar={data.memberAvatar}
	toggleLabel={m.nav_toggle()}
	skipLabel={m.nav_skip()}
>
	{#snippet menu()}
		<!-- The account pages are the dashboard's, on another origin. -->
		<MenuItem
			icon={User}
			labelText={m.nav_account()}
			on:click={() => location.assign(`${data.site.webOrigin}/account`)}
		/>
		<MenuItem icon={Contrast} labelText={m.nav_theme()}>
			<MenuItemRadioGroup labelText={m.nav_theme()} selectedId="theme-{mode.current}">
				{#each MODES as choice (choice.mode)}
					<MenuItem
						id="theme-{choice.mode}"
						labelText={choice.label}
						on:click={() => (mode.current = choice.mode)}
					/>
				{/each}
			</MenuItemRadioGroup>
		</MenuItem>
		<MenuDivider />
		<MenuItem icon={Logout} labelText={m.nav_sign_out()} on:click={() => signOut.requestSubmit()} />
	{/snippet}
	{@render children()}
</AppFrame>

<Toaster labelText={m.toast_label()} closeButtonDescription={m.toast_close()} />
