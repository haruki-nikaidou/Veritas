<script lang="ts">
	import { tick } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Cancel01Icon, SparklesIcon, Tick02Icon } from '@hugeicons/core-free-icons';
	import { toast } from 'svelte-sonner';
	import SessionFields from '#lib/components/chat/session-fields.svelte';
	import * as InputGroup from 'ui-shadcn/input-group';
	import { Button } from 'ui-shadcn/button';
	import { errorMessage } from '#lib/errors.js';
	import { m } from '#lib/paraglide/messages.js';
	import { regenerateTitle, updateSession } from '#lib/sessions.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { SessionView } from '#lib/views.js';

	/**
	 * The session's title, which a click turns into a field that renames it
	 * or has the model write it anew. `editing` while the field shows.
	 */
	let { session, editing = $bindable(false) }: { session: SessionView; editing?: boolean } = $props();

	const rename = updateSession.for('title');
	let writing = $state(false);
	let input = $state<HTMLInputElement | null>(null);

	toastForm(
		() => rename,
		() => m.session_renamed()
	);

	async function edit() {
		rename.fields.set({});
		editing = true;
		await tick();
		input?.select();
	}

	async function regenerate() {
		writing = true;
		try {
			await regenerateTitle({ sessionId: session.id });
			editing = false;
			toast.success(m.session_retitled());
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			writing = false;
		}
	}
</script>

{#if editing}
	<form
		{...rename.enhance(async ({ submit }) => {
			if (await submit()) editing = false;
		})}
		class="min-w-0 flex-1"
	>
		<SessionFields fields={rename.fields} {session} keep="options" />
		<InputGroup.Root class="h-8 min-h-8 max-w-md">
			<InputGroup.Input
				bind:ref={input}
				{...rename.fields.title.as('text', session.title)}
				aria-label={m.session_title()}
				placeholder={m.nav_new_conversation()}
				maxlength={120}
				onkeydown={(event) => {
					if (event.key === 'Escape') editing = false;
				}}
			/>
			<InputGroup.Addon align="inline-end">
				<InputGroup.Button
					size="icon-xs"
					aria-label={m.session_regenerate_title()}
					title={m.session_regenerate_title()}
					disabled={writing || rename.pending > 0}
					onclick={regenerate}
				>
					<HugeiconsIcon icon={SparklesIcon} strokeWidth={2} />
				</InputGroup.Button>
				<InputGroup.Button
					size="icon-xs"
					type="submit"
					aria-label={m.save()}
					disabled={writing || rename.pending > 0}
				>
					<HugeiconsIcon icon={Tick02Icon} strokeWidth={2} />
				</InputGroup.Button>
				<InputGroup.Button size="icon-xs" aria-label={m.dialog_cancel()} onclick={() => (editing = false)}>
					<HugeiconsIcon icon={Cancel01Icon} strokeWidth={2} />
				</InputGroup.Button>
			</InputGroup.Addon>
		</InputGroup.Root>
	</form>
{:else}
	<Button
		variant="ghost"
		size="sm"
		class="min-w-0 justify-start px-2 font-medium"
		title={m.session_rename()}
		onclick={edit}
	>
		<span class="truncate">{session.title || m.nav_new_conversation()}</span>
	</Button>
{/if}
