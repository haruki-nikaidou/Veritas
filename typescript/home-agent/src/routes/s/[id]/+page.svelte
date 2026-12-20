<script lang="ts">
	import ChatView from '#lib/components/chat/chat-view.svelte';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();
</script>

<!-- Another session is another chat: nothing it holds carries over. -->
{#key params.id}
	<ChatView id={params.id} />
{/key}
