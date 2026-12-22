<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import {
		Clock01Icon,
		Compass01Icon,
		LibraryIcon,
		Logout01Icon,
		Search01Icon,
		Settings01Icon,
		SunMoonIcon,
		UserCircleIcon,
		UserIcon
	} from '@hugeicons/core-free-icons';
	import { userPrefersMode } from 'mode-watcher';
	import * as Avatar from 'ui-shadcn/avatar';
	import { Button } from 'ui-shadcn/button';
	import * as DropdownMenu from 'ui-shadcn/dropdown-menu';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;

	type Tab = '/(app)' | '/(app)/library' | '/(app)/history' | '/(app)/search' | '/admin';

	/** The application's tabs; Administration only for a member who may manage the platform. */
	const tabs = $derived<{ route: Tab; label: string; icon: IconSvgElement }[]>([
		{ route: '/(app)', label: m.nav_explore(), icon: Compass01Icon },
		{ route: '/(app)/library', label: m.nav_library(), icon: LibraryIcon },
		{ route: '/(app)/history', label: m.nav_history(), icon: Clock01Icon },
		{ route: '/(app)/search', label: m.nav_search(), icon: Search01Icon },
		...(data.can.manage ? [{ route: '/admin' as const, label: m.nav_admin(), icon: Settings01Icon }] : [])
	]);

	/** The tab the page is under: the pages of titles and episodes are the library's. */
	const section = $derived.by((): Tab => {
		const route = page.route.id ?? '';
		if (route.startsWith('/(app)/library') || route.startsWith('/(app)/titles')) return '/(app)/library';
		if (route.startsWith('/(app)/history')) return '/(app)/history';
		if (route.startsWith('/(app)/search')) return '/(app)/search';
		return '/(app)';
	});
</script>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} class="hidden"></form>

<div class="flex h-svh flex-col">
	<header class="flex h-12 shrink-0 items-center gap-4 border-b px-4 max-sm:gap-1 max-sm:px-2">
		<a href={resolve('/(app)')} class="flex min-w-0 items-center gap-2">
			<img src={asset('logo.svg')} alt="" class="size-6" />
			<span class="truncate font-semibold max-md:sr-only">{data.site.name}</span>
			<span class="text-muted max-lg:hidden">{m.app_title()}</span>
		</a>
		<!-- Narrow screens show the tabs' icons only; the label stays for screen readers. -->
		<nav class="flex items-center gap-1 max-sm:gap-0">
			{#each tabs as tab (tab.route)}
				{@const current = section === tab.route}
				<Button
					href={resolve(tab.route)}
					variant={current ? 'secondary' : 'ghost'}
					size="sm"
					aria-current={current ? 'page' : undefined}
					title={tab.label}
				>
					<HugeiconsIcon icon={tab.icon} strokeWidth={2} data-icon="inline-start" />
					<span class="max-sm:sr-only">{tab.label}</span>
				</Button>
			{/each}
		</nav>
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button {...props} variant="ghost" size="sm" class="ms-auto max-w-56">
						<Avatar.Root size="sm" data-icon="inline-start">
							{#if data.memberAvatar !== null}
								<!-- A member-given URL on another origin. -->
								<Avatar.Image src={data.memberAvatar} alt="" referrerpolicy="no-referrer" />
							{/if}
							<Avatar.Fallback><HugeiconsIcon icon={UserCircleIcon} strokeWidth={2} /></Avatar.Fallback>
						</Avatar.Root>
						<span class="truncate max-md:sr-only">{data.memberName}</span>
					</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content class="min-w-56" align="end">
				<DropdownMenu.Group>
					<DropdownMenu.Label class="truncate">{data.memberName}</DropdownMenu.Label>
				</DropdownMenu.Group>
				<DropdownMenu.Separator />
				<DropdownMenu.Group>
					<DropdownMenu.Item>
						{#snippet child({ props })}
							<!-- The account pages are the dashboard's, on another origin. -->
							<a href="{data.site.webOrigin}/account" rel="external" {...props}>
								<HugeiconsIcon icon={UserIcon} strokeWidth={2} />
								{m.nav_account()}
							</a>
						{/snippet}
					</DropdownMenu.Item>
					<DropdownMenu.Sub>
						<DropdownMenu.SubTrigger>
							<HugeiconsIcon icon={SunMoonIcon} strokeWidth={2} />
							{m.nav_theme()}
						</DropdownMenu.SubTrigger>
						<DropdownMenu.SubContent>
							<DropdownMenu.RadioGroup bind:value={userPrefersMode.current}>
								<DropdownMenu.RadioItem value="light">{m.nav_theme_light()}</DropdownMenu.RadioItem>
								<DropdownMenu.RadioItem value="dark">{m.nav_theme_dark()}</DropdownMenu.RadioItem>
								<DropdownMenu.RadioItem value="system">{m.nav_theme_system()}</DropdownMenu.RadioItem>
							</DropdownMenu.RadioGroup>
						</DropdownMenu.SubContent>
					</DropdownMenu.Sub>
				</DropdownMenu.Group>
				<DropdownMenu.Separator />
				<DropdownMenu.Group>
					<DropdownMenu.Item onSelect={() => signOut.requestSubmit()}>
						<HugeiconsIcon icon={Logout01Icon} strokeWidth={2} />
						{m.nav_sign_out()}
					</DropdownMenu.Item>
				</DropdownMenu.Group>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	</header>
	<main class="flex min-h-0 flex-1 flex-col">
		{@render children()}
	</main>
</div>
