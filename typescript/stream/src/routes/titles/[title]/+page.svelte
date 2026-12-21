<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowLeft02Icon, Film01Icon, PencilEdit01Icon, PlayIcon } from '@hugeicons/core-free-icons';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import * as Item from 'ui-shadcn/item';
	import { createEpisode, deleteTitle, renameTitle, title as titleQuery } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatDuration } from '#lib/stream.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const { title, episodes } = $derived(await titleQuery(params.title));
	/** What a new episode is numbered unless the member says otherwise: the one after the last. */
	const nextNumber = $derived(episodes.reduce((highest, episode) => Math.max(highest, episode.number), 0) + 1);
</script>

<svelte:head>
	<title>{title.name} · {data.site.name}</title>
</svelte:head>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-2">
			<Button href={resolve('/')} variant="ghost" size="sm" class="self-start">
				<HugeiconsIcon icon={ArrowLeft02Icon} strokeWidth={2} data-icon="inline-start" />
				{m.nav_library()}
			</Button>
			<div class="flex flex-wrap items-center justify-between gap-3">
				<h1 class="min-w-0 text-2xl font-semibold break-words">{title.name}</h1>
				{#if data.can.manage}
					<div class="flex flex-wrap gap-2">
						<FormDialog
							form={renameTitle}
							label={m.action_rename()}
							title={m.title_rename()}
							submit={m.action_rename()}
							success={() => m.title_renamed()}
						>
							<input {...renameTitle.fields.id.as('hidden', title.id)} />
							<Field.Field>
								<Field.FieldLabel for="rename-title">{m.title_name()}</Field.FieldLabel>
								<Input
									id="rename-title"
									{...renameTitle.fields.name.as('text', title.name)}
									maxlength={200}
									required
									autocomplete="off"
								/>
							</Field.Field>
						</FormDialog>
						<ConfirmForm
							form={deleteTitle}
							label={m.action_delete()}
							title={m.title_delete_title({ name: title.name })}
							description={m.title_delete_description()}
							confirm={m.action_delete()}
						>
							<input {...deleteTitle.fields.id.as('hidden', title.id)} />
						</ConfirmForm>
					</div>
				{/if}
			</div>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-3">
			<h2 class="text-lg font-semibold">{m.episodes()}</h2>
			{#if data.can.manage}
				<FormDialog
					form={createEpisode}
					label={m.episode_create()}
					title={m.episode_create()}
					submit={m.create()}
					success={() => m.episode_created()}
					variant="default"
				>
					<input {...createEpisode.fields.title_id.as('hidden', title.id)} />
					<Field.Field>
						<Field.FieldLabel for="create-episode-number">{m.episode_number()}</Field.FieldLabel>
						<Input
							id="create-episode-number"
							{...createEpisode.fields.number.as('number', nextNumber)}
							min={0}
							max={9999}
							step={1}
							required
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="create-episode-name">{m.episode_name()}</Field.FieldLabel>
						<Input
							id="create-episode-name"
							{...createEpisode.fields.name.as('text', '')}
							maxlength={200}
							autocomplete="off"
						/>
						<Field.FieldDescription>{m.episode_name_hint()}</Field.FieldDescription>
					</Field.Field>
				</FormDialog>
			{/if}
		</div>

		{#if episodes.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={Film01Icon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.episodes_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<Item.Group class="gap-2">
				{#each episodes as episode (episode.id)}
					<Item.Root variant="outline" size="sm">
						<Item.Media class="w-10 justify-center text-lg font-semibold tabular-nums">{episode.number}</Item.Media>
						<Item.Content>
							<Item.Title>
								{#if episode.video === 'ready'}
									<a href={resolve('/watch/[episode]', { episode: episode.id })} class="hover:underline">
										{episode.name || m.episode_label({ number: episode.number })}
									</a>
								{:else}
									{episode.name || m.episode_label({ number: episode.number })}
								{/if}
							</Item.Title>
							<Item.Description>
								{#if episode.video === 'ready'}
									{formatDuration(episode.durationMs)}
								{:else if episode.video === 'processing'}
									<Badge variant="secondary">{m.video_processing()}</Badge>
								{:else}
									<Badge variant="outline">{m.video_none()}</Badge>
								{/if}
							</Item.Description>
						</Item.Content>
						<Item.Actions>
							{#if episode.video === 'ready'}
								<Button href={resolve('/watch/[episode]', { episode: episode.id })} size="sm">
									<HugeiconsIcon icon={PlayIcon} strokeWidth={2} data-icon="inline-start" />
									{m.action_watch()}
								</Button>
							{/if}
							{#if data.can.manage}
								<Button
									href={resolve('/titles/[title]/episodes/[episode]', { title: title.id, episode: episode.id })}
									variant="outline"
									size="sm"
								>
									<HugeiconsIcon icon={PencilEdit01Icon} strokeWidth={2} data-icon="inline-start" />
									{m.action_edit()}
								</Button>
							{/if}
						</Item.Actions>
					</Item.Root>
				{/each}
			</Item.Group>
		{/if}
	</div>
</div>
