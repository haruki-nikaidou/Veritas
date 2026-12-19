<script lang="ts" generics="Output extends object">
	import type { Snippet } from 'svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { Button, type ButtonSize, type ButtonVariant } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A button that opens the remote form `form` in a dialog; `children` are
	 * its fields, bound through `form.fields`. A refused form stays open with
	 * why; one that went through closes, and toasts `success(result)` unless
	 * that is `null`.
	 */
	let {
		form,
		label,
		title,
		description,
		submit,
		success,
		variant = 'outline',
		size = 'sm',
		children
	}: {
		form: FormInstance<Output>;
		label: string;
		title: string;
		description?: string | undefined;
		submit: string;
		success?: (result: Output) => string | null;
		variant?: ButtonVariant;
		size?: ButtonSize;
		children: Snippet;
	} = $props();

	let open = $state(false);
	/** Whether the form was submitted since the dialog opened: only then are its issues this opening's. */
	let tried = $state(false);

	toastForm(() => form, (result) => success?.(result) ?? null, { failures: false });

	/** Opened or closed: a new opening starts from the page's values, without the last one's issues. */
	function changed() {
		form.fields.set({});
		tried = false;
	}
</script>

<Dialog.Root bind:open onOpenChange={changed}>
	<Dialog.Trigger>
		{#snippet child({ props })}
			<Button {...props} {variant} {size}>{label}</Button>
		{/snippet}
	</Dialog.Trigger>
	<Dialog.Content>
		<form
			{...form.enhance(async ({ submit }) => {
				tried = true;
				if (await submit()) open = false;
			})}
			class="flex flex-col gap-6"
		>
			<Dialog.Header>
				<Dialog.Title>{title}</Dialog.Title>
				{#if description}
					<Dialog.Description>{description}</Dialog.Description>
				{/if}
			</Dialog.Header>
			<FormAlert issues={tried ? form.fields.allIssues() : undefined} />
			<Field.FieldGroup>
				{@render children()}
			</Field.FieldGroup>
			<Dialog.Footer>
				<Button type="submit" disabled={form.pending > 0}>{submit}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
