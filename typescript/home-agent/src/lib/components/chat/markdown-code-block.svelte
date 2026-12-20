<script lang="ts">
	import * as CodeBlock from '#lib/components/ui/code-block/index.js';
	import { useHighlightedCode } from '#lib/hooks/use-highlighted-code.svelte.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A fenced code block of the agent's Markdown (`components.code` of
	 * Streamdown). `incomplete` holds until the closing fence arrives.
	 */
	let { token, incomplete }: { token: { text: string; lang?: string }; incomplete: boolean } = $props();

	const language = $derived(token.lang?.split(/\s/)[0] ?? '');
	const lines = useHighlightedCode(
		() => token.text,
		() => language
	);
</script>

<CodeBlock.Root size="sm">
	<CodeBlock.Header>
		<CodeBlock.Title>{language || m.code_text()}</CodeBlock.Title>
		<CodeBlock.Actions>
			<CodeBlock.CopyButton value={token.text} disabled={incomplete} />
		</CodeBlock.Actions>
	</CodeBlock.Header>
	<CodeBlock.Content class="max-h-96">
		{#each lines.current as line, index (index)}
			<CodeBlock.Line code={line} />
		{/each}
	</CodeBlock.Content>
</CodeBlock.Root>
