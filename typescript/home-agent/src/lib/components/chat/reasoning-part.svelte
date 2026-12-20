<script lang="ts">
	import { IconBulb } from '@tabler/icons-svelte';
	import * as Trace from '#lib/components/ui/trace/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** The agent's thinking: open while it thinks (`thinking`), closed once it is done. */
	let { text, thinking }: { text: string; thinking: boolean } = $props();

	// Follows `thinking` until the member opens or closes it.
	let open = $derived(thinking);
</script>

<Trace.Collapsible bind:open={() => open, (next) => (open = next)}>
	<Trace.CollapsibleTrigger>
		<Trace.Line status={thinking ? 'running' : undefined}>
			<Trace.Icon><IconBulb /></Trace.Icon>
			<Trace.Title>{thinking ? m.reasoning_thinking() : m.reasoning_thought()}</Trace.Title>
		</Trace.Line>
	</Trace.CollapsibleTrigger>
	<Trace.CollapsibleContent class="whitespace-pre-wrap">{text}</Trace.CollapsibleContent>
</Trace.Collapsible>
