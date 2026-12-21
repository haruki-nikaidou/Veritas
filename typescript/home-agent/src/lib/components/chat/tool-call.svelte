<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { SourceCodeIcon } from '@hugeicons/core-free-icons';
	import ScriptCode from '#lib/components/chat/script-code.svelte';
	import * as CodeBlock from 'ui-shadcn/code-block';
	import * as Trace from 'ui-shadcn/trace';
	import { m } from '#lib/paraglide/messages.js';
	import type { PartView } from '#lib/views.js';

	/**
	 * One tool call of the agent as a line of its trace: running while the
	 * turn streams and no result came, failed when the result is an error or
	 * the turn ended without one. Opened, it shows the script and its output.
	 */
	let { part, streaming }: { part: Extract<PartView, { kind: 'tool' }>; streaming: boolean } = $props();

	/** The script of a `run_script` call (`{"code": …}`); for any other tool, its arguments. */
	const code = $derived.by(() => {
		try {
			const args: unknown = JSON.parse(part.argumentsJson);
			if (typeof args === 'object' && args !== null && 'code' in args && typeof args.code === 'string') return args.code;
		} catch {
			// Not JSON: show it as it is.
		}
		return part.argumentsJson;
	});

	const status = $derived<Trace.TraceLineStatus | undefined>(
		part.result === null ? (streaming ? 'running' : 'error') : part.result.isError ? 'error' : undefined
	);
	const script = $derived(part.name === 'run_script');
	const title = $derived(
		status === 'running'
			? script
				? m.tool_script_running()
				: m.tool_running({ name: part.name })
			: status === 'error'
				? script
					? m.tool_script_failed()
					: m.tool_failed({ name: part.name })
				: script
					? m.tool_script_ran()
					: m.tool_ran({ name: part.name })
	);
</script>

<Trace.Collapsible>
	<Trace.CollapsibleTrigger>
		<Trace.Line {status}>
			<Trace.Icon><HugeiconsIcon icon={SourceCodeIcon} strokeWidth={2} /></Trace.Icon>
			<Trace.Title>{title}</Trace.Title>
		</Trace.Line>
	</Trace.CollapsibleTrigger>
	<Trace.CollapsibleContent class="flex flex-col gap-2">
		<ScriptCode {code} title={script ? m.tool_script() : m.tool_arguments()} />
		{#if part.result !== null}
			<CodeBlock.Root size="sm" variant={part.result.isError ? 'destructive' : 'default'}>
				<CodeBlock.Header>
					<CodeBlock.Title>{m.tool_output()}</CodeBlock.Title>
					<CodeBlock.Actions>
						<CodeBlock.CopyButton value={part.result.output} />
					</CodeBlock.Actions>
				</CodeBlock.Header>
				<CodeBlock.Content wrap class="max-h-64" code={part.result.output || m.tool_no_output()} />
			</CodeBlock.Root>
		{/if}
	</Trace.CollapsibleContent>
</Trace.Collapsible>
