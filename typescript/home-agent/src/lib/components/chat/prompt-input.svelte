<script lang="ts">
	import type { Snippet } from 'svelte';
	import { IconArrowUp, IconPlayerStopFilled } from '@tabler/icons-svelte';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The field the member writes to the agent in: Enter sends, Shift+Enter
	 * breaks the line. While the agent answers (`streaming`) the send button
	 * stops it instead. `top` is shown above the text (attachments), `tools`
	 * beside the send button.
	 */
	let {
		value = $bindable(''),
		streaming = false,
		disabled = false,
		placeholder,
		onsend,
		onstop,
		top,
		tools
	}: {
		value?: string;
		streaming?: boolean;
		/** Sending is not possible now (a send or an upload is under way). */
		disabled?: boolean;
		placeholder: string;
		onsend: () => void;
		onstop?: () => void;
		top?: Snippet;
		tools?: Snippet;
	} = $props();

	const canSend = $derived(!streaming && !disabled && value.trim().length > 0);

	function submit(event: SubmitEvent) {
		event.preventDefault();
		if (canSend) onsend();
	}
</script>

<form onsubmit={submit} class="w-full">
	<InputGroup.Root class="rounded-xl">
		{#if top}
			<InputGroup.Addon align="block-start" class="flex-wrap">
				{@render top()}
			</InputGroup.Addon>
		{/if}
		<InputGroup.Textarea
			bind:value
			{placeholder}
			aria-label={placeholder}
			maxlength={32000}
			class="max-h-64 min-h-16 p-3"
			onkeydown={(event) => {
				if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
					event.preventDefault();
					event.currentTarget.form?.requestSubmit();
				}
			}}
		/>
		<InputGroup.Addon align="block-end" class="flex-wrap">
			{@render tools?.()}
			{#if streaming && onstop}
				<InputGroup.Button
					size="icon-sm"
					variant="default"
					class="ms-auto rounded-full"
					aria-label={m.chat_stop()}
					title={m.chat_stop()}
					onclick={onstop}
				>
					<IconPlayerStopFilled />
				</InputGroup.Button>
			{:else}
				<InputGroup.Button
					type="submit"
					size="icon-sm"
					variant="default"
					class="ms-auto rounded-full"
					disabled={!canSend}
					aria-label={m.chat_send()}
					title={m.chat_send()}
				>
					<IconArrowUp />
				</InputGroup.Button>
			{/if}
		</InputGroup.Addon>
	</InputGroup.Root>
</form>
