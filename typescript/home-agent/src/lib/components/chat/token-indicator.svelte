<script lang="ts">
	import { Button } from 'ui-shadcn/button';
	import * as HoverCard from 'ui-shadcn/hover-card';
	import { m } from '#lib/paraglide/messages.js';
	import { formatTokens } from '#lib/views.js';

	/** How many tokens the session's model calls used in total. */
	let { tokens }: { tokens: number } = $props();
</script>

<HoverCard.Root openDelay={10} closeDelay={100}>
	<HoverCard.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="outline" size="sm" class="shrink-0 tabular-nums">
				{m.tokens_count({ count: formatTokens(tokens) })}
			</Button>
		{/snippet}
	</HoverCard.Trigger>
	<HoverCard.Content class="flex w-72 flex-col gap-2 text-sm">
		<div class="flex items-center justify-between gap-3">
			<span class="font-medium">{m.tokens_title()}</span>
			<span class="text-muted tabular-nums">{tokens.toLocaleString()}</span>
		</div>
		<p class="text-muted">{m.tokens_description()}</p>
	</HoverCard.Content>
</HoverCard.Root>
