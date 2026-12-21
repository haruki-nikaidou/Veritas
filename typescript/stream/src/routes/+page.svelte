<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Film01Icon } from '@hugeicons/core-free-icons';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Card from 'ui-shadcn/card';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import { createTitle, titles as titlesQuery } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const titles = $derived(await titlesQuery());
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<h1 class="text-2xl font-semibold">{m.nav_library()}</h1>
			{#if data.can.manage}
				<FormDialog
					form={createTitle}
					label={m.title_create()}
					title={m.title_create()}
					submit={m.create()}
					success={() => m.title_created()}
					variant="default"
				>
					<Field.Field>
						<Field.FieldLabel for="create-title-name">{m.title_name()}</Field.FieldLabel>
						<Input
							id="create-title-name"
							{...createTitle.fields.name.as('text', '')}
							maxlength={200}
							required
							autocomplete="off"
						/>
					</Field.Field>
				</FormDialog>
			{/if}
		</div>

		{#if titles.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={Film01Icon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.titles_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<div class="grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-4">
				{#each titles as item (item.id)}
					<a href={resolve('/titles/[title]', { title: item.id })} class="rounded-xl focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none">
						<Card.Root class="h-full transition-colors hover:bg-muted/50">
							<Card.Header>
								<Card.Title class="line-clamp-2">{item.name}</Card.Title>
							</Card.Header>
						</Card.Root>
					</a>
				{/each}
			</div>
		{/if}
	</div>
</div>
