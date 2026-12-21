<script lang="ts">
	import './layout.css';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import { Film01Icon, ListViewIcon, Logout01Icon, Settings01Icon, SunMoonIcon, UserCircleIcon, UserIcon } from '@hugeicons/core-free-icons';
	import { ModeWatcher, userPrefersMode } from 'mode-watcher';
	import * as Avatar from 'ui-shadcn/avatar';
	import { Button } from 'ui-shadcn/button';
	import * as DropdownMenu from 'ui-shadcn/dropdown-menu';
	import { Toaster } from 'ui-shadcn/sonner';
	import * as Tooltip from 'ui-shadcn/tooltip';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;

	/** The application's tabs; Queue and Settings only for a member who may manage the platform. */
	const tabs = $derived<{ href: '/' | '/queue' | '/settings'; label: string; icon: IconSvgElement }[]>([
		{ href: '/', label: m.nav_library(), icon: Film01Icon },
		...(data.can.manage
			? [
					{ href: '/queue' as const, label: m.nav_queue(), icon: ListViewIcon },
					{ href: '/settings' as const, label: m.nav_settings(), icon: Settings01Icon }
				]
			: [])
	]);

	/** The tab the page is under: every page of titles, episodes and the player is the library's. */
	const section = $derived(page.route.id === '/queue' || page.route.id === '/settings' ? page.route.id : '/');
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} class="hidden"></form>

<Tooltip.Provider>
	<div class="flex h-svh flex-col">
		<header class="flex h-12 shrink-0 items-center gap-4 border-b px-4 max-sm:gap-2 max-sm:px-2">
			<a href={resolve('/')} class="flex min-w-0 items-center gap-2">
				<img src={asset('logo.svg')} alt="" class="size-6" />
				<span class="truncate font-semibold max-sm:sr-only">{data.site.name}</span>
				<span class="text-muted-foreground max-md:hidden">{m.app_title()}</span>
			</a>
			<!-- Narrow screens show the tabs' icons only; the label stays for screen readers. -->
			<nav class="flex items-center gap-1">
				{#each tabs as tab (tab.href)}
					{@const current = section === tab.href}
					<Button
						href={resolve(tab.href)}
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
							<span class="truncate max-sm:sr-only">{data.memberName}</span>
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
</Tooltip.Provider>

<!-- app.html sets the mode before the first paint: its script carries the CSP nonce. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster />
