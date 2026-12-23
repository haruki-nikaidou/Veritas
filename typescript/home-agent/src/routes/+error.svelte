<script lang="ts">
	import { page } from '$app/state';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AlertCircleIcon } from '@hugeicons/core-free-icons';
	import * as Alert from 'ui-shadcn/alert';
	import PageTitle from '#lib/components/page-title.svelte';
</script>

<PageTitle parts={[page.error?.message || String(page.status)]} />

<div class="mx-auto w-full max-w-3xl px-6 py-8">
	<Alert.Root variant="destructive">
		<HugeiconsIcon icon={AlertCircleIcon} strokeWidth={2} />
		<Alert.Title>{page.status}</Alert.Title>
		{#if page.error?.message}
			<Alert.Description>{page.error.message}</Alert.Description>
		{/if}
	</Alert.Root>
</div>
