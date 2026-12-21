<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AlertCircleIcon } from '@hugeicons/core-free-icons';
	import * as Alert from 'ui-shadcn/alert';
	import { Button } from 'ui-shadcn/button';
	import { Skeleton } from 'ui-shadcn/skeleton';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Part of a page that loads after the rest (a remote `query` it does not
	 * wait for): `skeleton` (by default `rows` bars) until `value` resolves,
	 * then `children` with it. Once shown, a refresh keeps it until the new
	 * value is in. A rejected `value` shows why, with a retry.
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
			<div class="flex flex-col gap-3">
				{#each { length: rows }, row (row)}
					<Skeleton class="h-10 w-full" />
				{/each}
			</div>
		{/if}
	{/snippet}

	{#snippet failed(error, reset)}
		{@const message = messageOf(error)}
		<Alert.Root variant="destructive">
			<HugeiconsIcon icon={AlertCircleIcon} strokeWidth={2} />
			<Alert.Title>{m.load_failed()}</Alert.Title>
			{#if message}
				<Alert.Description>{message}</Alert.Description>
			{/if}
			<Alert.Action>
				<Button variant="outline" size="sm" onclick={() => refreshAll().then(reset)}>{m.load_retry()}</Button>
			</Alert.Action>
		</Alert.Root>
	{/snippet}
</svelte:boundary>
