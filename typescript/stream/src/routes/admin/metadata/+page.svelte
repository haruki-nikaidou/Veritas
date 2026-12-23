<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { CheckmarkCircle02Icon } from '@hugeicons/core-free-icons';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import { Switch } from 'ui-shadcn/switch';
	import * as Table from 'ui-shadcn/table';
	import { metadataApi, setMetadataApi, waiting as waitingQuery } from '#lib/metadata.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { keepValues } from '#lib/remote-form.js';
	import { matchStateLabel } from '#lib/stream.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const api = $derived(await metadataApi());
	const waiting = $derived(await waitingQuery());
	const { fields } = setMetadataApi;

	/** Whether TMDB is used, as the switch shows it: the token's field is there only then. */
	let tmdb = $derived(api.tmdbConfigured);

	const dateFormat = $derived(new Intl.DateTimeFormat(getLocale(), { dateStyle: 'long', timeStyle: 'short' }));

	toastForm(() => setMetadataApi, () => m.metadata_saved(), { failures: false });
</script>

<PageTitle parts={[m.metadata_title(), m.nav_admin()]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-1">
			<h1 class="text-2xl font-semibold">{m.metadata_title()}</h1>
			<p class="text-muted">{m.metadata_description()}</p>
		</div>

		<form {...setMetadataApi.enhance(keepValues)}>
			<Field.FieldGroup>
				<FormAlert issues={fields.allIssues()} />
				<div class="grid gap-4 sm:grid-cols-[2fr_1fr]">
					<Field.Field>
						<Field.FieldLabel for="metadata-anidb-client">{m.metadata_anidb_client()}</Field.FieldLabel>
						<Input
							id="metadata-anidb-client"
							{...fields.anidb_client.as('text', api.anidbClient)}
							maxlength={32}
							pattern="[A-Za-z0-9]*"
							autocomplete="off"
							autocapitalize="none"
							spellcheck="false"
						/>
						<Field.FieldDescription>{m.metadata_anidb_client_hint()}</Field.FieldDescription>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="metadata-anidb-version">{m.metadata_anidb_version()}</Field.FieldLabel>
						<Input
							id="metadata-anidb-version"
							{...fields.anidb_client_version.as('number', api.anidbClientVersion)}
							min={1}
							max={9999}
							step={1}
							required
						/>
					</Field.Field>
				</div>
				{#if api.anidbClient !== ''}
					<p class="text-sm text-muted">
						{api.anidbTitlesLoadedAt === null
							? m.metadata_anidb_not_loaded()
							: m.metadata_anidb_loaded({ date: dateFormat.format(new Date(api.anidbTitlesLoadedAt)) })}
					</p>
				{/if}
				<Field.Field orientation="horizontal">
					<Switch id="metadata-tmdb" name={fields.tmdb_enabled.as('checkbox').name} bind:checked={tmdb} />
					<Field.FieldContent>
						<Field.FieldLabel for="metadata-tmdb">{m.metadata_tmdb()}</Field.FieldLabel>
						<Field.FieldDescription>{m.metadata_tmdb_hint()}</Field.FieldDescription>
					</Field.FieldContent>
				</Field.Field>
				{#if tmdb}
					<Field.Field>
						<Field.FieldLabel for="metadata-tmdb-token">{m.metadata_tmdb_token()}</Field.FieldLabel>
						<Input
							id="metadata-tmdb-token"
							{...fields._tmdb_token.as('password')}
							autocomplete="off"
							required={!api.tmdbConfigured}
						/>
						<Field.FieldDescription>
							{api.tmdbConfigured ? m.metadata_tmdb_token_keep() : m.metadata_tmdb_token_hint()}
						</Field.FieldDescription>
					</Field.Field>
				{/if}
				<Field.Field>
					<Field.FieldLabel for="metadata-language">{m.metadata_language()}</Field.FieldLabel>
					<Input
						id="metadata-language"
						{...fields.language.as('text', api.language)}
						maxlength={35}
						autocapitalize="none"
						spellcheck="false"
						required
					/>
					<Field.FieldDescription>{m.metadata_language_hint()}</Field.FieldDescription>
				</Field.Field>
				<Button type="submit" class="self-start" disabled={setMetadataApi.pending > 0}>{m.save()}</Button>
			</Field.FieldGroup>
		</form>

		<section class="flex flex-col gap-4">
			<div class="flex flex-col gap-1">
				<h2 class="text-lg font-semibold">{m.waiting_title()}</h2>
				<p class="text-muted">{m.waiting_description()}</p>
			</div>
			{#if waiting.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><HugeiconsIcon icon={CheckmarkCircle02Icon} strokeWidth={2} /></Empty.Media>
						<Empty.Title>{m.waiting_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.waiting_name()}</Table.Head>
							<Table.Head>{m.waiting_state()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each waiting as { title, state } (title.id)}
							<Table.Row>
								<Table.Cell class="font-medium whitespace-normal">
									<a href={resolve('/(app)/titles/[title]/edit', { title: title.id })} class="hover:underline">
										{title.name}
									</a>
								</Table.Cell>
								<Table.Cell>
									<Badge variant={state === 'pending' ? 'secondary' : 'outline'}>{matchStateLabel(state)}</Badge>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
		</section>
	</div>
</div>
