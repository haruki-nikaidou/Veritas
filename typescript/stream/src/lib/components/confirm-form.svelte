<script lang="ts" generics="Output extends object">
	import { untrack, type Snippet } from 'svelte';
	import { Button, type ButtonSize, type ButtonVariant } from '#lib/components/ui/button/index.js';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A dialog that asks before it submits the remote form `form`, with the
	 * fields in `children` (bound through `form.fields`), if any. With a
	 * `label` its button opens the dialog; without one a menu item does,
	 * through `open`. It toasts `success(result)` unless that is `null`, or
	 * why it was refused.
	 */
	let {
		form,
		label,
		title,
		description,
		confirm,
		success,
		variant = 'destructive',
		size = 'sm',
		open = $bindable(false),
		children
	}: {
		form: FormInstance<Output>;
		label?: string | undefined;
		title: string;
		description: string;
		confirm: string;
		success?: (result: Output) => string | null;
		variant?: ButtonVariant;
		size?: ButtonSize;
		open?: boolean;
		children?: Snippet;
	} = $props();

	toastForm(() => form, (result) => success?.(result) ?? null);

	// Each opening starts from the page's values, not the last one's choices.
	$effect.pre(() => {
		if (open) untrack(() => form.fields.set({}));
	});
</script>

<AlertDialog.Root bind:open>
	{#if label !== undefined}
		<AlertDialog.Trigger>
			{#snippet child({ props })}
				<Button {...props} {variant} {size} disabled={form.pending > 0}>{label}</Button>
			{/snippet}
		</AlertDialog.Trigger>
	{/if}
	<AlertDialog.Content>
		<form
			{...form.enhance(async ({ submit }) => {
				open = false;
				await submit();
			})}
			class="contents"
		>
			<AlertDialog.Header>
				<AlertDialog.Title>{title}</AlertDialog.Title>
				<AlertDialog.Description>{description}</AlertDialog.Description>
			</AlertDialog.Header>
			{@render children?.()}
			<AlertDialog.Footer>
				<AlertDialog.Cancel>{m.dialog_cancel()}</AlertDialog.Cancel>
				<Button type="submit" variant={variant === 'destructive' ? 'destructive' : 'default'}>{confirm}</Button>
			</AlertDialog.Footer>
		</form>
	</AlertDialog.Content>
</AlertDialog.Root>
