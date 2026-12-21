<script lang="ts">
	import { CopyButton } from 'carbon-components-svelte';
	import Checkmark from 'carbon-icons-svelte/lib/Checkmark.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** Copy `value` to the clipboard: an icon button whose tooltip says so, and says when it is done. */
	let { value }: { value: string } = $props();
</script>

<CopyButton text={value} iconDescription={m.copy()} feedback={m.copy_done()} feedbackIcon={Checkmark} kind="ghost" />