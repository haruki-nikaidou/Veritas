<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { BulbIcon } from '@hugeicons/core-free-icons';
	import * as Trace from 'ui-shadcn/trace';
	import { m } from '#lib/paraglide/messages.js';

	/** The agent's thinking: open while it thinks (`thinking`), closed once it is done. */
	let { text, thinking }: { text: string; thinking: boolean } = $props();

	// Follows `thinking` until the member opens or closes it.
	let open = $derived(thinking);
</script>

<Trace.Collapsible bind:open={() => open, (next) => (open = next)}>
	<Trace.CollapsibleTrigger>
		<Trace.Line status={thinking ? 'running' : undefined}>
			<Trace.Icon><HugeiconsIcon icon={BulbIcon} strokeWidth={2} /></Trace.Icon>
			<Trace.Title>{thinking ? m.reasoning_thinking() : m.reasoning_thought()}</Trace.Title>
		</Trace.Line>
	</Trace.CollapsibleTrigger>
	<Trace.CollapsibleContent class="whitespace-pre-wrap">{text}</Trace.CollapsibleContent>
</Trace.Collapsible>
