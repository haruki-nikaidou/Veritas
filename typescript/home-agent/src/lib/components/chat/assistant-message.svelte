<script lang="ts">
	import { Streamdown } from 'svelte-streamdown';
	import { m } from '#lib/paraglide/messages.js';
	import MarkdownCodeBlock from '#lib/components/chat/markdown-code-block.svelte';
	import ReasoningPart from '#lib/components/chat/reasoning-part.svelte';
	import ToolCall from '#lib/components/chat/tool-call.svelte';
	import * as Message from '#lib/components/ui/message/index.js';
	import * as Trace from '#lib/components/ui/trace/index.js';
	import type { PartView } from '#lib/views.js';

	/**
	 * The agent's message: its thinking and tool calls as a trace, its text
	 * as Markdown. `streaming`: the message is still being written;
	 * `stopped`: it was cut off when its turn stopped.
	 */
	let {
		parts,
		streaming = false,
		stopped = false
	}: { parts: PartView[]; streaming?: boolean; stopped?: boolean } = $props();

	type Segment =
		| { kind: 'trace'; first: number; parts: Exclude<PartView, { kind: 'text' }>[] }
		| { kind: 'text'; first: number; text: string };

	/** The parts in order, each run of thinking and tool calls one trace. */
	const segments = $derived.by(() => {
		const out: Segment[] = [];
		parts.forEach((part, index) => {
			const last = out.at(-1);
			if (part.kind === 'text') out.push({ kind: 'text', first: index, text: part.text });
			else if (last?.kind === 'trace') last.parts.push(part);
			else out.push({ kind: 'trace', first: index, parts: [part] });
		});
		return out;
	});
</script>

<Message.Root>
	<Message.Content class="gap-4">
		{#each segments as segment (segment.first)}
			{#if segment.kind === 'trace'}
				<Trace.Root>
					{#each segment.parts as part, offset (segment.first + offset)}
						{#if part.kind === 'reasoning'}
							<ReasoningPart
								text={part.text}
								thinking={streaming && segment.first + offset === parts.length - 1}
							/>
						{:else}
							<ToolCall {part} {streaming} />
						{/if}
					{/each}
				</Trace.Root>
			{:else}
				<Streamdown
					content={segment.text}
					controls={false}
					baseTheme="shadcn"
					components={{ code: MarkdownCodeBlock }}
					class="space-y-4 whitespace-normal [&>*:first-child]:mt-0 [&>*:last-child]:mb-0"
				>
					{#snippet codespan({ children })}
						<code class="rounded-sm bg-muted px-1 py-0.5 font-mono text-[0.9em]">{@render children()}</code>
					{/snippet}
				</Streamdown>
			{/if}
		{/each}
		{#if stopped}
			<p class="text-xs text-muted-foreground">{m.assistant_stopped()}</p>
		{/if}
	</Message.Content>
</Message.Root>
