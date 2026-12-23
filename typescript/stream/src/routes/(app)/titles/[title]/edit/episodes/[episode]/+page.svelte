<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowLeft02Icon, PlayIcon, SubtitleIcon } from '@hugeicons/core-free-icons';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import EpisodeThumbnail from '#lib/components/episode-thumbnail.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import UploadVideo from '#lib/components/upload-video.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Card from 'ui-shadcn/card';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import * as Item from 'ui-shadcn/item';
	import {
		addSubtitle,
		deleteEpisode,
		deleteSubtitle,
		episode as episodeQuery,
		removeVideo,
		updateEpisode
	} from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { poll } from '#lib/poll.js';
	import { keepValues } from '#lib/remote-form.js';
	import { formatDuration, MAX_SUBTITLE_BYTES } from '#lib/stream.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const query = $derived(episodeQuery(params.episode));
	const { title, episode, subtitles } = $derived(await query);
	const episodeLabel = $derived(episode.name || m.episode_label({ number: episode.number }));

	// While its video is processing the page follows it, and turns to ready by itself.
	$effect(() => poll(episode.video === 'processing' ? query : null, 2000));

	/** Whether the subtitle file chosen is larger than app-server takes: refused before it is sent. */
	let subtitleTooLarge = $state(false);
	/** Whether a subtitle was submitted: only then are the form's issues shown. */
	let subtitleTried = $state(false);

	toastForm(() => updateEpisode, () => m.episode_updated(), { failures: false });
	toastForm(() => addSubtitle, () => m.subtitle_added(), { failures: false });
</script>

<PageTitle parts={[m.action_edit(), title.name, episodeLabel]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-2">
			<Button href={resolve('/(app)/titles/[title]/edit', { title: title.id })} variant="ghost" size="sm" class="self-start">
				<HugeiconsIcon icon={ArrowLeft02Icon} strokeWidth={2} data-icon="inline-start" />
				{title.name}
			</Button>
			<h1 class="text-2xl font-semibold break-words">
				{m.episode_label({ number: episode.number })}{episode.name ? ` · ${episode.name}` : ''}
			</h1>
		</div>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.episode_details()}</h2></Card.Title>
				<Card.Action>
					<ConfirmForm
						form={deleteEpisode}
						label={m.action_delete()}
						title={m.episode_delete_title({ name: episodeLabel })}
						description={m.episode_delete_description()}
						confirm={m.action_delete()}
					>
						<input {...deleteEpisode.fields.id.as('hidden', episode.id)} />
						<input {...deleteEpisode.fields.title_id.as('hidden', title.id)} />
					</ConfirmForm>
				</Card.Action>
			</Card.Header>
			<Card.Content>
				<form {...updateEpisode.enhance(keepValues)}>
					<Field.FieldGroup>
						<FormAlert issues={updateEpisode.fields.allIssues()} />
						<input {...updateEpisode.fields.id.as('hidden', episode.id)} />
						<Field.Field>
							<Field.FieldLabel for="episode-number">{m.episode_number()}</Field.FieldLabel>
							<Input
								id="episode-number"
								{...updateEpisode.fields.number.as('number', episode.number)}
								min={0}
								max={9999}
								step={1}
								required
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="episode-name">{m.episode_name()}</Field.FieldLabel>
							<Input
								id="episode-name"
								{...updateEpisode.fields.name.as('text', episode.name)}
								maxlength={200}
								autocomplete="off"
							/>
							<Field.FieldDescription>{m.episode_name_hint()}</Field.FieldDescription>
						</Field.Field>
						<Button type="submit" class="self-start" disabled={updateEpisode.pending > 0}>{m.save()}</Button>
					</Field.FieldGroup>
				</form>
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.episode_video()}</h2></Card.Title>
				<Card.Description>
					{#if episode.video === 'ready'}
						{m.video_ready_description({ duration: formatDuration(episode.durationMs) })}
					{:else if episode.video === 'processing'}
						{m.video_processing_description()}
					{:else}
						{m.video_none_description()}
					{/if}
				</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-wrap items-center gap-2">
				{#if episode.video === 'ready'}
					{#if episode.thumbnailId !== null}
						<EpisodeThumbnail thumbnailId={episode.thumbnailId} class="mb-2 w-full max-w-72" />
						<!-- The buttons go under it. -->
						<div class="w-full"></div>
					{/if}
					<Button href={resolve('/watch/[episode]', { episode: episode.id })} size="sm">
						<HugeiconsIcon icon={PlayIcon} strokeWidth={2} data-icon="inline-start" />
						{m.action_watch()}
					</Button>
					<ConfirmForm
						form={removeVideo}
						label={m.video_remove()}
						title={m.video_remove_title()}
						description={m.video_remove_description()}
						confirm={m.video_remove()}
						success={() => m.video_removed()}
					>
						<input {...removeVideo.fields.episode_id.as('hidden', episode.id)} />
					</ConfirmForm>
				{:else if episode.video === 'processing'}
					<Badge variant="secondary">{m.video_processing()}</Badge>
					<Button href={resolve('/admin/queue')} variant="link" size="sm">{m.video_see_queue()}</Button>
				{:else}
					<UploadVideo episodeId={episode.id} onuploaded={() => void query.refresh()} />
				{/if}
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.subtitles()}</h2></Card.Title>
				<Card.Description>{m.subtitles_description()}</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-6">
				{#if subtitles.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><HugeiconsIcon icon={SubtitleIcon} strokeWidth={2} /></Empty.Media>
							<Empty.Title>{m.subtitles_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Item.Group class="gap-2">
						{#each subtitles as subtitle (subtitle.id)}
							{@const remove = deleteSubtitle.for(subtitle.id)}
							<Item.Root variant="outline" size="sm">
								<Item.Media variant="icon"><HugeiconsIcon icon={SubtitleIcon} strokeWidth={2} /></Item.Media>
								<Item.Content>
									<Item.Title>{subtitle.label}</Item.Title>
									<Item.Description>{subtitle.language}</Item.Description>
								</Item.Content>
								<Item.Actions>
									<ConfirmForm
										form={remove}
										label={m.action_delete()}
										title={m.subtitle_delete_title({ label: subtitle.label })}
										description={m.subtitle_delete_description()}
										confirm={m.action_delete()}
										success={() => m.subtitle_deleted()}
									>
										<input {...remove.fields.id.as('hidden', subtitle.id)} />
									</ConfirmForm>
								</Item.Actions>
							</Item.Root>
						{/each}
					</Item.Group>
				{/if}

				<form
					{...addSubtitle.enhance(async ({ element, submit }) => {
						const file = element.querySelector<HTMLInputElement>('input[type="file"]')?.files?.[0];
						subtitleTooLarge = file !== undefined && file.size > MAX_SUBTITLE_BYTES;
						if (subtitleTooLarge) return;
						subtitleTried = true;
						if (await submit()) {
							element.reset();
							subtitleTried = false;
						}
					})}
					enctype="multipart/form-data"
				>
					<Field.FieldSet>
						<Field.FieldLegend>{m.subtitle_add()}</Field.FieldLegend>
						<Field.FieldGroup>
							<FormAlert
								issues={subtitleTooLarge
									? [{ message: m.error_too_large(), path: [] }]
									: subtitleTried
										? addSubtitle.fields.allIssues()
										: undefined}
							/>
							<input {...addSubtitle.fields.episode_id.as('hidden', episode.id)} />
							<Field.Field>
								<Field.FieldLabel for="subtitle-file">{m.subtitle_file()}</Field.FieldLabel>
								<Input id="subtitle-file" {...addSubtitle.fields.file.as('file')} accept=".vtt,.ass" required />
								<Field.FieldDescription>{m.subtitle_file_hint()}</Field.FieldDescription>
							</Field.Field>
							<div class="grid gap-4 sm:grid-cols-2">
								<Field.Field>
									<Field.FieldLabel for="subtitle-language">{m.subtitle_language()}</Field.FieldLabel>
									<Input
										id="subtitle-language"
										{...addSubtitle.fields.language.as('text', '')}
										maxlength={35}
										placeholder="ja"
										autocapitalize="none"
										spellcheck="false"
										required
									/>
									<Field.FieldDescription>{m.subtitle_language_hint()}</Field.FieldDescription>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="subtitle-label">{m.subtitle_label()}</Field.FieldLabel>
									<Input
										id="subtitle-label"
										{...addSubtitle.fields.label.as('text', '')}
										maxlength={100}
										required
										autocomplete="off"
									/>
									<Field.FieldDescription>{m.subtitle_label_hint()}</Field.FieldDescription>
								</Field.Field>
							</div>
							<Button type="submit" class="self-start" disabled={addSubtitle.pending > 0}>{m.subtitle_add()}</Button>
						</Field.FieldGroup>
					</Field.FieldSet>
				</form>
			</Card.Content>
		</Card.Root>
	</div>
</div>
