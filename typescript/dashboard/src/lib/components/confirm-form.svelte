<script lang="ts" generics="Output extends object">
	import type { Component, Snippet } from 'svelte';
	import { Button, ComposedModal, ModalBody, ModalFooter, ModalHeader } from 'carbon-components-svelte';
	import type { ButtonProps } from 'carbon-components-svelte/src/Button/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A button that asks before it submits the remote form `form`, with the
	 * hidden fields in `children` (bound through `form.fields`), if any. It
	 * toasts `success(result)` unless that is `null`, or why it was refused.
	 * `onsuccess` hears the result too, and is where a page keeps it in its
	 * state: it runs once per submission, not in an effect. With `iconOnly` the
	 * button shows `icon` alone, and `label` in its tooltip.
	 */
	let {
		form,
		label,
		title,
		description,
		confirm = label,
		success,
		onsuccess,
		kind = 'danger-tertiary',
		size = 'small',
		icon,
		iconOnly = false,
		children
	}: {
		form: FormInstance<Output>;
		label: string;
		title: string;
		description: string;
		confirm?: string;
		success?: (result: Output) => string | null;
		onsuccess?: (result: Output) => void;
		kind?: ButtonProps['kind'];
		size?: ButtonProps['size'];
		icon?: Component | undefined;
		iconOnly?: boolean;
		children?: Snippet;
	} = $props();

	let open = $state(false);
	const danger = $derived(kind?.startsWith('danger') ?? false);

	toastForm(() => form, (result) => success?.(result) ?? null);
</script>

<Button
	{kind}
	{size}
	{icon}
	{iconOnly}
	iconDescription={iconOnly ? label : undefined}
	disabled={form.pending > 0}
	onclick={() => (open = true)}>{label}</Button
>
<ComposedModal bind:open lazy size="xs" {danger} alert>
	<form
		{...form.enhance(async ({ submit }) => {
			open = false;
			if ((await submit()) && form.result !== undefined) onsuccess?.(form.result);
		})}
	>
		{@render children?.()}
		<ModalHeader {title} iconDescription={m.dialog_close()} />
		<ModalBody>
			<p>{description}</p>
		</ModalBody>
		<ModalFooter>
			<Button kind="secondary" onclick={() => (open = false)}>{m.dialog_cancel()}</Button>
			<Button type="submit" kind={danger ? 'danger' : 'primary'}>{confirm}</Button>
		</ModalFooter>
	</form>
</ComposedModal>

<style>
	/* The modal lays out its header, body and footer as its own grid rows. */
	form {
		display: contents;
	}
</style>
