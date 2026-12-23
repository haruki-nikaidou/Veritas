<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowLeft02Icon, Film01Icon, PencilEdit01Icon } from '@hugeicons/core-free-icons';
	import { tick } from 'svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Cover from '#lib/components/cover.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import TitleDetailsForm from '#lib/components/title-details-form.svelte';
	import TitleMatchCard from '#lib/components/title-match-card.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Card from 'ui-shadcn/card';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import * as Item from 'ui-shadcn/item';
	import {
		createEpisode,
		deleteTitle,
		removeCover,
		setCover,
		title as titleQuery,
		titles as titlesQuery
	} from '#lib/library.remote.js';
	import { titleMatch } from '#lib/metadata.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatDuration, MAX_COVER_BYTES } from '#lib/stream.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const { title, episodes } = $derived(await titleQuery(params.title));
	const match = $derived(await titleMatch(params.title));
	const titles = $derived(await titlesQuery());

	/** What the provider suggests, then what the library's titles use: each once. */
	const categories = $derived(
		[...new Set([match.suggestedCategory, ...titles.map((other) => other.category)])].filter((name) => name !== '')
	);
	const tags = $derived([...new Set([...match.suggestedTags, ...titles.flatMap((other) => other.tags)])]);

	/** What a new episode is numbered unless the member says otherwise: the one after the last. */
	const nextNumber = $derived(episodes.reduce((highest, episode) => Math.max(highest, episode.number), 0) + 1);

	let details = $state<TitleDetailsForm>();

	/** Whether the image chosen is larger than app-server takes: refused before it is sent. */
	let coverTooLarge = $state(false);
	/** Whether a cover was submitted: only then are the form's issues shown. */
	let coverTried = $state(false);

	toastForm(() => setCover, () => m.cover_saved(), { failures: false });
</script>

<PageTitle parts={[m.action_edit(), title.name]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-2">
			<Button
				href={resolve('/(app)/titles/[title]', { title: title.id })}
				variant="ghost"
				size="sm"
				class="max-w-full self-start"
			>
				<HugeiconsIcon icon={ArrowLeft02Icon} strokeWidth={2} data-icon="inline-start" />
				<span class="truncate">{title.name}</span>
			</Button>
			<h1 class="text-2xl font-semibold break-words">{title.name}</h1>
		</div>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.title_details()}</h2></Card.Title>
			</Card.Header>
			<Card.Content>
				{#key title.id}
					<TitleDetailsForm bind:this={details} {title} {categories} {tags} />
				{/key}
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.cover()}</h2></Card.Title>
				<Card.Description>{m.cover_description()}</Card.Description>
			</Card.Header>
			<Card.Content class="flex gap-6 max-sm:flex-col">
				<Cover {title} class="w-32 shrink-0 self-start" />
				<div class="flex min-w-0 flex-1 flex-col gap-4">
					<form
						{...setCover.enhance(async ({ element, submit }) => {
							const file = element.querySelector<HTMLInputElement>('input[type="file"]')?.files?.[0];
							coverTooLarge = file !== undefined && file.size > MAX_COVER_BYTES;
							if (coverTooLarge) return;
							coverTried = true;
							if (await submit()) {
								element.reset();
								coverTried = false;
							}
						})}
						enctype="multipart/form-data"
					>
						<Field.FieldGroup>
							<FormAlert
								issues={coverTooLarge
									? [{ message: m.error_too_large(), path: [] }]
									: coverTried
										? setCover.fields.allIssues()
										: undefined}
							/>
							<input {...setCover.fields.title_id.as('hidden', title.id)} />
							<Field.Field>
								<Field.FieldLabel for="cover-file">{m.cover_file()}</Field.FieldLabel>
								<Input
									id="cover-file"
									{...setCover.fields.file.as('file')}
									accept="image/jpeg,image/png,image/webp"
									required
								/>
							</Field.Field>
							<Button type="submit" size="sm" class="self-start" disabled={setCover.pending > 0}>{m.cover_save()}</Button>
						</Field.FieldGroup>
					</form>
					{#if title.coverId !== null}
						<div>
							<ConfirmForm
								form={removeCover}
								label={m.cover_remove()}
								title={m.cover_remove_title()}
								description={m.cover_remove_description()}
								confirm={m.cover_remove()}
								success={() => m.cover_removed()}
							>
								<input {...removeCover.fields.title_id.as('hidden', title.id)} />
							</ConfirmForm>
						</div>
					{/if}
				</div>
			</Card.Content>
		</Card.Root>

		{#key title.id}
			<TitleMatchCard
				{title}
				{match}
				onlinked={async () => {
					await tick();
					details?.takeOver();
				}}
			/>
		{/key}

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.episodes()}</h2></Card.Title>
				<Card.Action>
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
				</Card.Action>
			</Card.Header>
			<Card.Content>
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
									<Item.Title>{episode.name || m.episode_label({ number: episode.number })}</Item.Title>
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
									<Button
										href={resolve('/(app)/titles/[title]/edit/episodes/[episode]', {
											title: title.id,
											episode: episode.id
										})}
										variant="outline"
										size="sm"
									>
										<HugeiconsIcon icon={PencilEdit01Icon} strokeWidth={2} data-icon="inline-start" />
										{m.action_edit()}
									</Button>
								</Item.Actions>
							</Item.Root>
						{/each}
					</Item.Group>
				{/if}
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.title_delete()}</h2></Card.Title>
				<Card.Description>{m.title_delete_description()}</Card.Description>
			</Card.Header>
			<Card.Content>
				<ConfirmForm
					form={deleteTitle}
					label={m.action_delete()}
					title={m.title_delete_title({ name: title.name })}
					description={m.title_delete_description()}
					confirm={m.action_delete()}
				>
					<input {...deleteTitle.fields.id.as('hidden', title.id)} />
				</ConfirmForm>
			</Card.Content>
		</Card.Root>
	</div>
</div>
