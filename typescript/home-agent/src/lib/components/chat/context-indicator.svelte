<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.js';
	import * as HoverCard from '#lib/components/ui/hover-card/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatTokens } from '#lib/views.js';

	/** How much of the model's context the session's last call used. */
	let { tokens }: { tokens: number } = $props();
</script>

<HoverCard.Root openDelay={10} closeDelay={100}>
	<HoverCard.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="outline" size="sm" class="shrink-0 tabular-nums">
				{m.context_tokens({ count: formatTokens(tokens) })}
			</Button>
		{/snippet}
	</HoverCard.Trigger>
	<HoverCard.Content class="flex w-72 flex-col gap-2 text-sm">
		<div class="flex items-center justify-between gap-3">
			<span class="font-medium">{m.context_title()}</span>
			<span class="text-muted-foreground tabular-nums">{tokens.toLocaleString()}</span>
		</div>
		<p class="text-muted-foreground">{m.context_description()}</p>
	</HoverCard.Content>
</HoverCard.Root>
