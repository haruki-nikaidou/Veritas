<script lang="ts">
	import { IconShieldQuestion } from '@tabler/icons-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as CodeBlock from '#lib/components/ui/code-block/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { ApprovalView } from '#lib/views.js';

	/**
	 * A destructive operation the agent asked to run, with the arguments it
	 * holds for, and the member's two answers. `busy`: an answer is being sent.
	 */
	let {
		approval,
		busy,
		ondecide
	}: { approval: ApprovalView; busy: boolean; ondecide: (approve: boolean) => void } = $props();

	const args = $derived.by(() => {
		try {
			return JSON.stringify(JSON.parse(approval.argsJson), null, 2);
		} catch {
			return approval.argsJson;
		}
	});
</script>

<Item.Root variant="outline" class="flex-wrap">
	<Item.Media variant="icon"><IconShieldQuestion /></Item.Media>
	<Item.Content class="min-w-0">
		<Item.Title>
			{m.approval_title_before()}<code class="font-mono">{approval.toolset}.{approval.op}</code>{m.approval_title_after()}
		</Item.Title>
		<Item.Description class="line-clamp-none">{m.approval_description()}</Item.Description>
	</Item.Content>
	<Item.Actions>
		<Button variant="outline" size="sm" disabled={busy} onclick={() => ondecide(false)}>{m.approval_deny()}</Button>
		<Button size="sm" disabled={busy} onclick={() => ondecide(true)}>{m.approval_approve()}</Button>
	</Item.Actions>
	<Item.Footer class="basis-full">
		<CodeBlock.Root size="sm">
			<CodeBlock.Content wrap class="max-h-48" code={args} />
		</CodeBlock.Root>
	</Item.Footer>
</Item.Root>
