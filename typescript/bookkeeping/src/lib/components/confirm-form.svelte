<script lang="ts">
	import { enhance } from '$app/forms';
	import type { Snippet } from 'svelte';
	import { Button, type ButtonSize, type ButtonVariant } from '#lib/components/ui/button/index.js';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A dialog that asks before it posts `fields` (and the fields of
	 * `children`) to `action`: `?/name` for this page's action (the page keeps
	 * its query), or another page's URL. With a `label` its button opens the
	 * dialog; without one a menu item does, through `open`. The page's `form`
	 * then holds the action's result, or why it was refused.
	 */
	let {
		action,
		label,
		title,
		description,
		confirm,
		fields = {},
		variant = 'destructive',
		size = 'sm',
		open = $bindable(false),
		children
	}: {
		action: string;
		label?: string | undefined;
		title: string;
		description: string;
		confirm: string;
		fields?: Record<string, string>;
		variant?: ButtonVariant;
		size?: ButtonSize;
		open?: boolean;
		children?: Snippet;
	} = $props();
</script>

<AlertDialog.Root bind:open>
	{#if label !== undefined}
		<AlertDialog.Trigger>
			{#snippet child({ props })}
				<Button {...props} {variant} {size}>{label}</Button>
			{/snippet}
		</AlertDialog.Trigger>
	{/if}
	<AlertDialog.Content>
		<form
			method="POST"
			action={action.startsWith('?/') ? formAction(action.slice(2)) : action}
			class="contents"
			use:enhance={() => {
				open = false;
				// Stay on this page when posting to another page's action; a
				// redirect is still followed.
				return ({ update }) => update({ navigate: false });
			}}
		>
			{#each Object.entries(fields) as [name, value] (name)}
				<input type="hidden" {name} {value} />
			{/each}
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
