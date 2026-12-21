<script lang="ts">
	import { NotificationQueue } from 'carbon-components-svelte';
	import { attach } from './toast.svelte.js';

	/** Where `toast` shows its notifications; the root layout renders it once. */
	let {
		labelText,
		closeButtonDescription
	}: {
		/** The notifications landmark's accessible name. */
		labelText: string;
		/** The close button's accessible name. */
		closeButtonDescription: string;
	} = $props();

	let queue = $state<NotificationQueue>();

	$effect(() => {
		const target = queue;
		if (target === undefined) return;
		return attach({ add: (notification) => target.add({ closeButtonDescription, ...notification }) });
	});
</script>

<NotificationQueue bind:this={queue} position="bottom-right" {labelText} />
