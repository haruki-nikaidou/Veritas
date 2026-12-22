<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import { ApiIcon, ArrowLeft02Icon, BucketIcon, ListViewIcon } from '@hugeicons/core-free-icons';
	import * as Sidebar from 'ui-shadcn/sidebar';
	import { m } from '#lib/paraglide/messages.js';

	/** Administration's sidebar: its pages, and the way back to the platform. */
	let { data }: { data: App.PageData } = $props();

	const sidebar = Sidebar.useSidebar();

	const links: { href: '/admin/queue' | '/admin/bucket' | '/admin/metadata'; label: string; icon: IconSvgElement }[] = [
		{ href: '/admin/queue', label: m.nav_queue(), icon: ListViewIcon },
		{ href: '/admin/bucket', label: m.nav_bucket(), icon: BucketIcon },
		{ href: '/admin/metadata', label: m.nav_metadata(), icon: ApiIcon }
	];

	/** A link closes the sidebar's sheet on a narrow screen. */
	const closeSheet = () => sidebar.setOpenMobile(false);
</script>

<Sidebar.Root>
	<Sidebar.Header>
		<div class="flex min-w-0 items-center gap-2 px-2 py-1">
			<img src={asset('logo.svg')} alt="" class="size-6" />
			<span class="truncate font-semibold">{data.site.name}</span>
			<span class="truncate text-muted">{m.nav_admin()}</span>
		</div>
	</Sidebar.Header>
	<Sidebar.Content>
		<Sidebar.Group>
			<Sidebar.GroupContent>
				<Sidebar.Menu>
					{#each links as link (link.href)}
						{@const current = page.route.id?.startsWith(link.href) ?? false}
						<Sidebar.MenuItem>
							<Sidebar.MenuButton isActive={current}>
								{#snippet child({ props })}
									<a
										href={resolve(link.href)}
										{...props}
										aria-current={current ? 'page' : undefined}
										onclick={closeSheet}
									>
										<HugeiconsIcon icon={link.icon} strokeWidth={2} />
										<span>{link.label}</span>
									</a>
								{/snippet}
							</Sidebar.MenuButton>
						</Sidebar.MenuItem>
					{/each}
				</Sidebar.Menu>
			</Sidebar.GroupContent>
		</Sidebar.Group>
	</Sidebar.Content>
	<Sidebar.Footer>
		<Sidebar.Menu>
			<Sidebar.MenuItem>
				<Sidebar.MenuButton>
					{#snippet child({ props })}
						<a href={resolve('/(app)')} {...props} onclick={closeSheet}>
							<HugeiconsIcon icon={ArrowLeft02Icon} strokeWidth={2} />
							<span>{m.admin_back()}</span>
						</a>
					{/snippet}
				</Sidebar.MenuButton>
			</Sidebar.MenuItem>
		</Sidebar.Menu>
	</Sidebar.Footer>
	<Sidebar.Rail />
</Sidebar.Root>
