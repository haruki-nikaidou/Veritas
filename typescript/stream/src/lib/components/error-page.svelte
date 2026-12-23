<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AlertCircleIcon } from '@hugeicons/core-free-icons';
	import * as Alert from 'ui-shadcn/alert';
	import { Button } from 'ui-shadcn/button';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** Why there is no page: each `+error.svelte`, inside the bars of its layout. */
</script>

<PageTitle parts={[page.error?.message || String(page.status)]} />

<div class="mx-auto flex w-full max-w-3xl flex-col gap-4 px-6 py-8">
	<Alert.Root variant="destructive">
		<HugeiconsIcon icon={AlertCircleIcon} strokeWidth={2} />
		<Alert.Title>{page.status}</Alert.Title>
		{#if page.error?.message}
			<Alert.Description>{page.error.message}</Alert.Description>
		{/if}
	</Alert.Root>
	<Button href={resolve('/(app)')} variant="outline" size="sm" class="self-start">{m.nav_explore()}</Button>
</div>
