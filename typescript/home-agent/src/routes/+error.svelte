<script lang="ts">
	import { page } from '$app/state';
	import { IconAlertCircle } from '@tabler/icons-svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
</script>

<div class="mx-auto w-full max-w-3xl px-6 py-8">
	<Alert.Root variant="destructive">
		<IconAlertCircle />
		<Alert.Title>{page.status}</Alert.Title>
		{#if page.error?.message}
			<Alert.Description>{page.error.message}</Alert.Description>
		{/if}
	</Alert.Root>
</div>
