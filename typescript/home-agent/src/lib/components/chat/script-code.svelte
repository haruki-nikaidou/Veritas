<script lang="ts">
	import * as CodeBlock from '#lib/components/ui/code-block/index.js';
	import { useHighlightedCode } from '#lib/hooks/use-highlighted-code.svelte.js';

	/** The JavaScript of a `run_script` call, highlighted. */
	let { code, title }: { code: string; title: string } = $props();

	const lines = useHighlightedCode(
		() => code,
		() => 'javascript'
	);
</script>

<CodeBlock.Root size="sm">
	<CodeBlock.Header>
		<CodeBlock.Title>{title}</CodeBlock.Title>
		<CodeBlock.Actions>
			<CodeBlock.CopyButton value={code} />
		</CodeBlock.Actions>
	</CodeBlock.Header>
	<CodeBlock.Content class="max-h-80">
		{#each lines.current as line, index (index)}
			<CodeBlock.Line code={line} />
		{/each}
	</CodeBlock.Content>
</CodeBlock.Root>
