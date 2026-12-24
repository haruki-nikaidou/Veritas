<script lang="ts">
	import { Button, CopyButton } from 'carbon-components-svelte';
	import { copyText } from 'carbon-components-svelte/src/utils/copy-text.js';
	import Checkmark from 'carbon-icons-svelte/lib/Checkmark.svelte';
	import Copy from 'carbon-icons-svelte/lib/Copy.svelte';
	import { toast } from 'ui-carbon/toast';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Copy `value` to the clipboard: an icon button whose tooltip says so, and
	 * says when it is done. With `label`, a button showing that text, which
	 * toasts when it is done.
	 */
	let { value, label }: { value: string; label?: string } = $props();

	async function copy() {
		try {
			await copyText(value);
		} catch {
			toast.error(m.copy_failed());
			return;
		}
		toast.success(m.copy_done());
	}
</script>

{#if label}
	<Button kind="tertiary" size="small" icon={Copy} onclick={copy}>{label}</Button>
{:else}
	<CopyButton
		text={value}
		iconDescription={m.copy()}
		feedback={m.copy_done()}
		errorFeedback={m.copy_failed()}
		feedbackIcon={Checkmark}
		kind="ghost"
	/>
{/if}