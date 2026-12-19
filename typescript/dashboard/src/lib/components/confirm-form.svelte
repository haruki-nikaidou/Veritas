<script lang="ts" generics="Output extends object">
	import type { Snippet } from 'svelte';
	import { Button, type ButtonSize, type ButtonVariant } from '#lib/components/ui/button/index.js';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A button that asks before it submits the remote form `form`, with the
	 * hidden fields in `children` (bound through `form.fields`), if any. It
	 * toasts `success(result)` unless that is `null`, or why it was refused.
	 */
	let {
		form,
		label,
		title,
		description,
		confirm = label,
		success,
		variant = 'destructive',
		size = 'sm',
		children
	}: {
		form: FormInstance<Output>;
		label: string;
		title: string;
		description: string;
		confirm?: string;
		success?: (result: Output) => string | null;
		variant?: ButtonVariant;
		size?: ButtonSize;
		children?: Snippet;
	} = $props();

	let open = $state(false);

	toastForm(() => form, (result) => success?.(result) ?? null);
</script>

<AlertDialog.Root bind:open>
	<AlertDialog.Trigger>
		{#snippet child({ props })}
			<Button {...props} {variant} {size} disabled={form.pending > 0}>{label}</Button>
		{/snippet}
	</AlertDialog.Trigger>
	<AlertDialog.Content>
		<form
			{...form.enhance(async ({ submit }) => {
				open = false;
				await submit();
			})}
			class="contents"
		>
			{@render children?.()}
			<AlertDialog.Header>
				<AlertDialog.Title>{title}</AlertDialog.Title>
				<AlertDialog.Description>{description}</AlertDialog.Description>
			</AlertDialog.Header>
			<AlertDialog.Footer>
				<AlertDialog.Cancel>{m.dialog_cancel()}</AlertDialog.Cancel>
				<Button type="submit" variant={variant === 'destructive' ? 'destructive' : 'default'}>{confirm}</Button>
			</AlertDialog.Footer>
		</form>
	</AlertDialog.Content>
</AlertDialog.Root>
