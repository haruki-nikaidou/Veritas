<script lang="ts" generics="Output extends object">
	import { untrack, type Component, type Snippet } from 'svelte';
	import { Button, ComposedModal, ModalBody, ModalFooter, ModalHeader, Stack } from 'carbon-components-svelte';
	import type { ButtonProps } from 'carbon-components-svelte/src/Button/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A modal that asks before it submits the remote form `form`, with the
	 * fields in `children` (bound through `form.fields`), if any. With a
	 * `label` its button opens the modal; without one a menu item does,
	 * through `open`. It toasts `success(result)` unless that is `null`, or
	 * why it was refused.
	 */
	let {
		form,
		label,
		title,
		description,
		confirm = label ?? '',
		success,
		kind = 'danger-tertiary',
		size = 'small',
		icon,
		open = $bindable(false),
		children
	}: {
		form: FormInstance<Output>;
		label?: string | undefined;
		title: string;
		description: string;
		confirm?: string;
		success?: (result: Output) => string | null;
		kind?: ButtonProps['kind'];
		size?: ButtonProps['size'];
		icon?: Component | undefined;
		open?: boolean;
		children?: Snippet;
	} = $props();

	const danger = $derived(kind?.startsWith('danger') ?? false);
	/** Counts the openings: the modal keeps its content once opened, and each opening mounts the form anew. */
	let opening = $state(0);

	toastForm(() => form, (result) => success?.(result) ?? null);

	// Each opening starts from the page's values, not the last one's choices.
	$effect.pre(() => {
		if (!open) return;
		untrack(() => {
			form.fields.set({});
			opening++;
		});
	});
</script>

{#if label !== undefined}
	<Button {kind} {size} {icon} disabled={form.pending > 0} onclick={() => (open = true)}>{label}</Button>
{/if}
<ComposedModal bind:open lazy size="xs" {danger} alert>
	{#key opening}
		<form
			{...form.enhance(async ({ submit }) => {
				open = false;
				await submit();
			})}
		>
			<ModalHeader {title} iconDescription={m.dialog_close()} />
			<ModalBody hasForm={children !== undefined}>
				<Stack gap={5}>
					<p>{description}</p>
					{@render children?.()}
				</Stack>
			</ModalBody>
			<ModalFooter>
				<Button kind="secondary" onclick={() => (open = false)}>{m.dialog_cancel()}</Button>
				<Button type="submit" kind={danger ? 'danger' : 'primary'}>{confirm}</Button>
			</ModalFooter>
		</form>
	{/key}
</ComposedModal>

<style>
	/* The modal lays out its header, body and footer as its own grid rows. */
	form {
		display: contents;
	}
</style>
