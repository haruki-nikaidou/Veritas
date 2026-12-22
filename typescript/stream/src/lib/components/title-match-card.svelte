<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AlertCircleIcon, LinkSquare02Icon, Search01Icon } from '@hugeicons/core-free-icons';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import * as Alert from 'ui-shadcn/alert';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Card from 'ui-shadcn/card';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import * as Item from 'ui-shadcn/item';
	import * as Select from 'ui-shadcn/select';
	import { Skeleton } from 'ui-shadcn/skeleton';
	import { linkTitle, requeueTitle, searchMetadata, unlinkTitle } from '#lib/metadata.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import {
		matchStateLabel,
		PROVIDER_NAMES,
		type CandidateView,
		type ProviderView,
		type TitleMatchView,
		type TitleView
	} from '#lib/stream.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * How a title stands with the metadata providers: its link, or a search
	 * for the entry to link it to. `onlinked` runs once the page shows what a
	 * link filled in.
	 */
	let { title, match, onlinked }: { title: TitleView; match: TitleMatchView; onlinked: () => void } = $props();

	let provider = $state<ProviderView>('anidb');
	// The title's name is where the search starts; what the member types then stays.
	// svelte-ignore state_referenced_locally
	let name = $state(title.name);
	let season = $state(1);
	/** The search shown; `null` before the first. */
	let search = $state.raw<{ provider: ProviderView; query: string } | null>(null);

	const refresh = $derived(linkTitle.for(`refresh ${title.id}`));
	const providers = (Object.keys(PROVIDER_NAMES) as ProviderView[]).map((value) => ({
		value,
		label: PROVIDER_NAMES[value]
	}));

	const description = $derived.by(() => {
		switch (match.state) {
			case 'pending':
				return m.match_pending_description();
			case 'matched':
				return m.match_matched_description({ provider: match.provider ? PROVIDER_NAMES[match.provider] : '' });
			case 'unmatched':
				return m.match_unmatched_description();
			case 'manual':
				return m.match_manual_description();
		}
	});

	/** The entry's page at its provider; a season is on its series' page. */
	const address = $derived(
		match.provider === 'anidb'
			? `https://anidb.net/anime/${match.reference}`
			: `https://www.themoviedb.org/${match.reference.split('/').slice(0, 2).join('/')}`
	);

	function kindLabel(kind: string): string {
		switch (kind) {
			case 'anime':
				return m.kind_anime();
			case 'tv':
				return m.kind_tv();
			default:
				return m.kind_movie();
		}
	}

	/** What a candidate is, under its name. */
	const facts = (found: CandidateView) =>
		[found.originalName === found.name ? '' : found.originalName, found.year, kindLabel(found.kind)]
			.filter((fact) => fact !== '' && fact !== null)
			.join(' · ');

	/** The message of a query's error (`App.Error`), when it has one. */
	const messageOf = (error: unknown) =>
		typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string'
			? error.message
			: m.error_refused();

	toastForm(() => refresh, () => m.match_linked());
	toastForm(() => requeueTitle, () => m.match_requeued());
</script>

{#snippet candidate(found: CandidateView, from: ProviderView)}
	{@const form = linkTitle.for(`${from} ${found.reference}`)}
	{@const issues = form.fields.allIssues()}
	<Item.Root variant="outline" size="sm">
		<Item.Content>
			<Item.Title>{found.name}</Item.Title>
			<Item.Description>{facts(found)}</Item.Description>
			{#if issues?.length}
				<p class="text-sm text-danger">{issues.map((issue) => issue.message).join(' ')}</p>
			{/if}
		</Item.Content>
		<Item.Actions>
			<form
				{...form.enhance(async ({ submit }) => {
					if (await submit()) {
						search = null;
						onlinked();
					}
				})}
			>
				<input {...form.fields.title_id.as('hidden', title.id)} />
				<input {...form.fields.provider.as('hidden', from)} />
				<input
					{...form.fields.reference.as('hidden', found.kind === 'tv' ? `${found.reference}/${season}` : found.reference)}
				/>
				<Button type="submit" variant="outline" size="sm" disabled={form.pending > 0}>{m.match_use()}</Button>
			</form>
		</Item.Actions>
	</Item.Root>
{/snippet}

<Card.Root>
	<Card.Header>
		<Card.Title class="flex flex-wrap items-center gap-2">
			<h2>{m.match_title()}</h2>
			<Badge variant={match.state === 'matched' ? 'default' : 'outline'}>{matchStateLabel(match.state)}</Badge>
		</Card.Title>
		<Card.Description>{description}</Card.Description>
	</Card.Header>
	<Card.Content class="flex flex-col gap-6">
		{#if match.provider !== null}
			<div class="flex flex-wrap items-center gap-2">
				<Button href={address} target="_blank" rel="external noreferrer" variant="outline" size="sm">
					<HugeiconsIcon icon={LinkSquare02Icon} strokeWidth={2} data-icon="inline-start" />
					{m.match_open({ provider: PROVIDER_NAMES[match.provider] })}
				</Button>
				<form
					{...refresh.enhance(async ({ submit }) => {
						if (await submit()) onlinked();
					})}
				>
					<input {...refresh.fields.title_id.as('hidden', title.id)} />
					<input {...refresh.fields.provider.as('hidden', match.provider)} />
					<input {...refresh.fields.reference.as('hidden', match.reference)} />
					<Button type="submit" variant="outline" size="sm" disabled={refresh.pending > 0}>{m.match_refresh()}</Button>
				</form>
				<ConfirmForm
					form={unlinkTitle}
					label={m.match_unlink()}
					title={m.match_unlink_title()}
					description={m.match_unlink_description()}
					confirm={m.match_unlink()}
					success={() => m.match_unlinked()}
				>
					<input {...unlinkTitle.fields.title_id.as('hidden', title.id)} />
				</ConfirmForm>
			</div>
		{:else}
			<form
				onsubmit={(event) => {
					event.preventDefault();
					search = { provider, query: name };
				}}
			>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-[10rem_1fr]">
						<Field.Field>
							<Field.FieldLabel for="match-provider">{m.match_provider()}</Field.FieldLabel>
							<Select.Root
								type="single"
								items={providers}
								bind:value={() => provider, (chosen) => (provider = chosen as ProviderView)}
							>
								<Select.Trigger id="match-provider"><Select.Value /></Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each providers as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="match-query">{m.match_query()}</Field.FieldLabel>
							<Input id="match-query" bind:value={name} maxlength={100} required autocomplete="off" />
						</Field.Field>
					</div>
					{#if provider === 'tmdb'}
						<Field.Field class="max-w-40">
							<Field.FieldLabel for="match-season">{m.match_season()}</Field.FieldLabel>
							<Input id="match-season" type="number" bind:value={season} min={0} max={999} step={1} required />
						</Field.Field>
					{/if}
					<div class="flex flex-wrap items-center gap-2">
						<Button type="submit" size="sm">
							<HugeiconsIcon icon={Search01Icon} strokeWidth={2} data-icon="inline-start" />
							{m.match_search()}
						</Button>
					</div>
				</Field.FieldGroup>
			</form>

			{#if search !== null}
				{@const shown = search}
				{#key shown}
					<svelte:boundary>
						{@const candidates = await searchMetadata(shown)}
						{#if candidates.length === 0}
							<p class="text-sm text-muted">{m.match_no_results()}</p>
						{:else}
							<Item.Group class="gap-2">
								{#each candidates as found (found.reference)}
									{@render candidate(found, shown.provider)}
								{/each}
							</Item.Group>
						{/if}

						{#snippet pending()}
							<Skeleton class="h-14 w-full" />
						{/snippet}

						{#snippet failed(error)}
							<Alert.Root variant="destructive">
								<HugeiconsIcon icon={AlertCircleIcon} strokeWidth={2} />
								<Alert.Description>{messageOf(error)}</Alert.Description>
							</Alert.Root>
						{/snippet}
					</svelte:boundary>
				{/key}
			{/if}

			<div class="flex flex-wrap gap-2">
				{#if match.state !== 'manual'}
					<ConfirmForm
						form={unlinkTitle}
						label={m.match_none()}
						title={m.match_none_title()}
						description={m.match_none_description()}
						confirm={m.match_none()}
						success={() => m.match_unlinked()}
						variant="outline"
					>
						<input {...unlinkTitle.fields.title_id.as('hidden', title.id)} />
					</ConfirmForm>
				{/if}
				{#if match.state !== 'pending'}
					<form {...requeueTitle}>
						<input {...requeueTitle.fields.title_id.as('hidden', title.id)} />
						<Button type="submit" variant="outline" size="sm" disabled={requeueTitle.pending > 0}>
							{m.match_requeue()}
						</Button>
					</form>
				{/if}
			</div>
		{/if}
	</Card.Content>
</Card.Root>
