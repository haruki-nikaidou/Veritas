<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import { badgeVariants } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import { Textarea } from 'ui-shadcn/textarea';
	import { updateTitle } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import type { TitleView } from '#lib/stream.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/** How many suggestions a field shows. */
	const MAX_SUGGESTIONS = 20;

	/**
	 * A title's details. `categories` and `tags` are what its provider
	 * suggests, then what other titles use: a click puts one in its field.
	 */
	let { title, categories, tags }: { title: TitleView; categories: string[]; tags: string[] } = $props();

	const form = $derived(updateTitle.for(title.id));
	const fields = $derived(form.fields);

	/** The tags in the field, as the member left it. */
	const chosen = $derived(
		(fields.tags.value() ?? title.tags.join(','))
			.split(',')
			.map((tag) => tag.trim())
			.filter((tag) => tag !== '')
	);
	const category = $derived(fields.category.value() ?? title.category);
	const offeredTags = $derived(tags.filter((tag) => !chosen.includes(tag)).slice(0, MAX_SUGGESTIONS));
	const offeredCategories = $derived(categories.filter((name) => name !== category).slice(0, MAX_SUGGESTIONS));

	/** Show what a provider filled in, whatever the fields hold; the others keep what was typed. */
	export function takeOver() {
		fields.original_name.set(title.originalName);
		fields.year.set(title.year ?? undefined);
		fields.synopsis.set(title.synopsis);
	}

	toastForm(() => form, () => m.title_updated(), { failures: false });
</script>

{#snippet suggestions(names: string[], choose: (name: string) => void)}
	{#if names.length > 0}
		<div role="group" aria-label={m.title_suggestions()} class="flex flex-wrap gap-1.5">
			{#each names as name (name)}
				<button
					type="button"
					class={[badgeVariants({ variant: 'outline' }), 'cursor-pointer hover:bg-default']}
					onclick={() => choose(name)}
				>
					+ {name}
				</button>
			{/each}
		</div>
	{/if}
{/snippet}

<form {...form.enhance(keepValues)}>
	<Field.FieldGroup>
		<FormAlert issues={fields.allIssues()} />
		<input {...fields.id.as('hidden', title.id)} />
		<Field.Field>
			<Field.FieldLabel for="title-name">{m.title_name()}</Field.FieldLabel>
			<Input
				id="title-name"
				{...fields.name.as('text', title.name)}
				maxlength={200}
				required
				autocomplete="off"
			/>
		</Field.Field>
		<div class="grid gap-4 sm:grid-cols-[1fr_8rem]">
			<Field.Field>
				<Field.FieldLabel for="title-original-name">{m.title_original_name()}</Field.FieldLabel>
				<Input
					id="title-original-name"
					{...fields.original_name.as('text', title.originalName)}
					maxlength={200}
					autocomplete="off"
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="title-year">{m.title_year()}</Field.FieldLabel>
				<Input
					id="title-year"
					{...fields.year.as('number', title.year ?? undefined)}
					min={1870}
					max={2200}
					step={1}
				/>
			</Field.Field>
		</div>
		<Field.Field>
			<Field.FieldLabel for="title-category">{m.title_category()}</Field.FieldLabel>
			<Input
				id="title-category"
				{...fields.category.as('text', title.category)}
				maxlength={40}
				list="title-categories"
				autocomplete="off"
			/>
			<datalist id="title-categories">
				{#each categories as name (name)}
					<option value={name}></option>
				{/each}
			</datalist>
			{@render suggestions(offeredCategories, (name) => fields.category.set(name))}
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="title-tags">{m.title_tags()}</Field.FieldLabel>
			<Input id="title-tags" {...fields.tags.as('text', title.tags.join(', '))} autocomplete="off" />
			<Field.FieldDescription>{m.title_tags_hint()}</Field.FieldDescription>
			{@render suggestions(offeredTags, (name) => fields.tags.set([...chosen, name].join(', ')))}
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="title-synopsis">{m.title_synopsis()}</Field.FieldLabel>
			<Textarea id="title-synopsis" {...fields.synopsis.as('text', title.synopsis)} maxlength={5000} class="min-h-32" />
		</Field.Field>
		<Button type="submit" class="self-start" disabled={form.pending > 0}>{m.save()}</Button>
	</Field.FieldGroup>
</form>
