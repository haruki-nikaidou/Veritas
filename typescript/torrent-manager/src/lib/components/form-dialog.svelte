<script lang="ts" generics="Output extends object">
	import { untrack, type Component, type Snippet } from 'svelte';
	import { Button, ComposedModal, ModalBody, ModalFooter, ModalHeader, Stack } from 'carbon-components-svelte';
	import type { ButtonProps } from 'carbon-components-svelte/src/Button/Button.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * The remote form `form` in a modal; `children` are its fields, bound
	 * through `form.fields`. With a `label` its button opens the modal;
	 * without one a menu item does, through `open`. A refused form stays open
	 * with why; one that went through closes, and toasts `success(result)`
	 * unless that is `null`.
	 */
	let {
		form,
		label,
		title,
		description,
		submit,
		success,
		kind = 'tertiary',
		size = 'small',
		icon,
		open = $bindable(false),
		children
	}: {
		form: FormInstance<Output>;
		label?: string | undefined;
		title: string;
		description?: string | undefined;
		submit: string;
		success?: (result: Output) => string | null;
		kind?: ButtonProps['kind'];
		size?: ButtonProps['size'];
		icon?: Component | undefined;
		open?: boolean;
		children: Snippet;
	} = $props();

	/** Whether the form was submitted since the modal opened: only then are its issues this opening's. */
	let tried = $state(false);
	/**
	 * Counts the openings: the modal keeps its content once opened, and each
	 * opening mounts the form anew. It must be the whole form: Kit forgets which
	 * fields were edited only when the form mounts, and shows an edited field
	 * without a value as empty, not as the page's value.
	 */
	let opening = $state(0);

	toastForm(() => form, (result) => success?.(result) ?? null, { failures: false });

	// Each opening, by its button or by the page, starts from the page's values, without the last one's issues.
	$effect.pre(() => {
		if (!open) return;
		untrack(() => {
			form.fields.set({});
			tried = false;
			opening++;
		});
	});
</script>

{#if label !== undefined}
	<Button {kind} {size} {icon} onclick={() => (open = true)}>{label}</Button>
{/if}
<ComposedModal bind:open lazy>
	{#key opening}
		<form
			{...form.enhance(async ({ submit }) => {
				tried = true;
				if (await submit()) open = false;
			})}
		>
			<ModalHeader {title} iconDescription={m.dialog_close()} />
			<ModalBody hasForm>
				<Stack gap={6}>
					{#if description}
						<p>{description}</p>
					{/if}
					<FormAlert issues={tried ? form.fields.allIssues() : undefined} />
					{@render children()}
				</Stack>
			</ModalBody>
			<ModalFooter>
				<Button kind="secondary" onclick={() => (open = false)}>{m.dialog_cancel()}</Button>
				<Button type="submit" disabled={form.pending > 0}>{submit}</Button>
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
