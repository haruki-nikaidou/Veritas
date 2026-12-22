<script lang="ts" generics="Output extends object">
	import type { Component, Snippet } from 'svelte';
	import { Button, ComposedModal, ModalBody, ModalFooter, ModalHeader, Stack } from 'carbon-components-svelte';
	import type { ButtonProps } from 'carbon-components-svelte/src/Button/Button.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A button that opens the remote form `form` in a modal; `children` are
	 * its fields, bound through `form.fields`. A refused form stays open with
	 * why; one that went through closes, and toasts `success(result)` unless
	 * that is `null`. `onsuccess` hears the result too, and is where a page
	 * keeps it in its state: it runs once per submission, not in an effect.
	 */
	let {
		form,
		label,
		title,
		description,
		submit,
		success,
		onsuccess,
		kind = 'tertiary',
		size = 'small',
		icon,
		children
	}: {
		form: FormInstance<Output>;
		label: string;
		title: string;
		description?: string | undefined;
		submit: string;
		success?: (result: Output) => string | null;
		onsuccess?: (result: Output) => void;
		kind?: ButtonProps['kind'];
		size?: ButtonProps['size'];
		icon?: Component | undefined;
		children: Snippet;
	} = $props();

	let open = $state(false);
	/** Whether the form was submitted since the modal opened: only then are its issues this opening's. */
	let tried = $state(false);
	/**
	 * Counts openings. The modal keeps its content mounted once opened, so the
	 * form is keyed on it: each opening draws it anew, without what a field (a
	 * picker, a username search) kept from the last one. It must be the whole
	 * form: Kit forgets which fields were edited only when the form mounts, and
	 * shows an edited field without a value as empty, not as the page's value.
	 */
	let opening = $state(0);

	toastForm(() => form, (result) => success?.(result) ?? null, { failures: false });

	/** Opened or closed: a new opening starts from the page's values, without the last one's issues. */
	function reset() {
		form.fields.set({});
		tried = false;
	}
</script>

<Button
	{kind}
	{size}
	{icon}
	onclick={() => {
		reset();
		opening += 1;
		open = true;
	}}
>
	{label}
</Button>
<ComposedModal bind:open lazy on:close={reset}>
	{#key opening}
		<form
			{...form.enhance(async ({ submit }) => {
				tried = true;
				if (!(await submit())) return;
				open = false;
				if (form.result !== undefined) onsuccess?.(form.result);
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
