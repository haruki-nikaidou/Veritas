<script lang="ts" generics="T">
	import { InlineNotification, NotificationActionButton, SkeletonText } from 'carbon-components-svelte';
	import type { Snippet } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Part of a page that loads after the rest (a remote `query` it does not
	 * wait for): `skeleton` (by default `rows` skeleton lines) until `value`
	 * resolves, then `children` with it. Once shown, a refresh keeps it until
	 * the new value is in. A rejected `value` shows why, with a retry.
	 */
	let {
		value,
		rows = 5,
		skeleton,
		children
	}: { value: Promise<T>; rows?: number; skeleton?: Snippet; children: Snippet<[T]> } = $props();

	/** The message of a query's error (`App.Error`), when it has one. */
	function messageOf(error: unknown): string | null {
		return typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
			? error.message
			: null;
	}
</script>

<svelte:boundary>
	{@render children(await value)}

	{#snippet pending()}
		{#if skeleton}
			{@render skeleton()}
		{:else}
			<SkeletonText paragraph lines={rows} width="100%" />
		{/if}
	{/snippet}

	{#snippet failed(error, reset)}
		{@const message = messageOf(error)}
		<InlineNotification kind="error" lowContrast hideCloseButton title={m.load_failed()} subtitle={message ?? ''}>
			<svelte:fragment slot="actions">
				<NotificationActionButton onclick={() => refreshAll().then(reset)}>{m.load_retry()}</NotificationActionButton>
			</svelte:fragment>
		</InlineNotification>
	{/snippet}
</svelte:boundary>