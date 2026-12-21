<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { Menu, MenuDivider, MenuItem, MenuItemRadioGroup } from 'carbon-components-svelte';
	import ChevronSort from 'carbon-icons-svelte/lib/ChevronSort.svelte';
	import Contrast from 'carbon-icons-svelte/lib/Contrast.svelte';
	import Logout from 'carbon-icons-svelte/lib/Logout.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import { mode, type Mode } from 'ui-carbon/mode';
	import MemberAvatar from '#lib/components/member-avatar.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** The signed-in member at the foot of the navigation: a menu to their page, the colour theme, and signing out. */
	let { memberName, memberAvatar }: { memberName: string; memberAvatar: string | null } = $props();

	let trigger: HTMLButtonElement | null = $state(null);
	let open = $state(false);
	let signOut: HTMLFormElement;

	const modes: { value: Mode; label: string }[] = $derived([
		{ value: 'light', label: m.nav_theme_light() },
		{ value: 'dark', label: m.nav_theme_dark() },
		{ value: 'system', label: m.nav_theme_system() }
	]);
</script>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} hidden></form>

<button
	bind:this={trigger}
	type="button"
	class="trigger"
	aria-haspopup="menu"
	aria-expanded={open}
	onclick={() => (open = !open)}
>
	<MemberAvatar src={memberAvatar} name={memberName} />
	<span class="name">{memberName}</span>
	<ChevronSort />
</button>

<Menu anchor={trigger} bind:open direction="top" labelText={memberName}>
	<MenuItem labelText={m.nav_my_page()} icon={User} on:click={() => goto(resolve('/(account)/account'))} />
	<!-- An item with children opens them as a submenu. -->
	<MenuItem labelText={m.nav_theme()} icon={Contrast}>
		<MenuItemRadioGroup labelText={m.nav_theme()} selectedId={`mode-${mode.current}`}>
			{#each modes as choice (choice.value)}
				<MenuItem
					id={`mode-${choice.value}`}
					labelText={choice.label}
					on:click={() => (mode.current = choice.value)}
				/>
			{/each}
		</MenuItemRadioGroup>
	</MenuItem>
	<MenuDivider />
	<MenuItem labelText={m.nav_sign_out()} icon={Logout} on:click={() => signOut.requestSubmit()} />
</Menu>

<style>
	.trigger {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-04);
		width: 100%;
		min-height: var(--cds-spacing-09);
		padding: var(--cds-spacing-03) var(--cds-spacing-05);
		border: none;
		background: none;
		color: var(--cds-text-primary);
		font-size: var(--cds-body-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		line-height: var(--cds-body-compact-01-line-height);
		text-align: start;
		cursor: pointer;
	}

	.trigger:hover {
		background-color: var(--cds-background-hover);
	}

	.trigger[aria-expanded='true'] {
		background-color: var(--cds-layer-selected);
	}

	.trigger:focus-visible {
		outline: 2px solid var(--cds-focus);
		outline-offset: -2px;
	}

	.trigger > :global(svg) {
		flex-shrink: 0;
		fill: var(--cds-icon-secondary);
	}

	.name {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
