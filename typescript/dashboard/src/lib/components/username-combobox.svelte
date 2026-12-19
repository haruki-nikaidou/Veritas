<script lang="ts">
	import { tick } from 'svelte';
	import { IconSelector, IconX } from '@tabler/icons-svelte';
	import MemberAvatar from '#lib/components/member-avatar.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Command from '#lib/components/ui/command/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import {
		memberSuggestions,
		serviceAccountSuggestions,
		type UsernameSuggestion
	} from '#lib/username-search.remote.js';

	/**
	 * A form field naming a member, or a service account, by username,
	 * posted as `name` (empty for none). The list is searched in the
	 * directory as it is typed in (`#lib/username-search.remote.ts`); a
	 * caller who may not read the directory, and a `freeform` field, may
	 * take the text as typed instead. `value` is the first username; `id` is
	 * the trigger's, for its label; `hint` is the search box's placeholder.
	 * A `required` field stops the form like any required field; any other
	 * can be cleared.
	 */
	let {
		id,
		name,
		value = '',
		kind = 'member',
		placeholder,
		hint = m.members_search_hint(),
		required = false,
		freeform = false
	}: {
		id: string;
		name: string;
		value?: string;
		kind?: 'member' | 'service_account';
		placeholder?: string;
		hint?: string;
		required?: boolean;
		freeform?: boolean;
	} = $props();

	const SEARCHES = { member: memberSuggestions, service_account: serviceAccountSuggestions };
	/** How long typing pauses before the list is searched, in milliseconds. */
	const PAUSE = 250;

	/** What the field posts, and the name it shows for it. Follows `value` when the page hands a new one. */
	let chosen = $derived<{ username: string; name: string } | null>(
		value === '' ? null : { username: value, name: value }
	);
	let open = $state(false);
	let trigger = $state<HTMLButtonElement | null>(null);
	let search = $state('');
	/** The search the list shows: `search`, once typing pauses. */
	let term = $state('');
	let timer: ReturnType<typeof setTimeout> | undefined;
	// Whether the form was submitted without the required account.
	let missed = $state(false);
	const invalid = $derived(missed && chosen === null);
	/** The directory search of this kind of account. */
	const suggest = $derived(SEARCHES[kind]);

	function typed(text: string) {
		search = text;
		clearTimeout(timer);
		timer = setTimeout(() => (term = text.trim()), PAUSE);
	}

	/** Each opening starts from an empty search. */
	function opened(next: boolean) {
		if (!next) return;
		clearTimeout(timer);
		search = '';
		term = '';
	}

	/** Choose `account`, and give the focus back to the trigger so the keys go on through the form. */
	async function choose(account: { username: string; name: string }) {
		chosen = { username: account.username, name: account.name };
		open = false;
		await tick();
		trigger?.focus();
	}

	/** The form was submitted without the required account: mark the trigger, in place of the browser's bubble. */
	function missing(event: Event) {
		event.preventDefault();
		missed = true;
		// The browser focuses the first field it reports itself; take the
		// focus only when nothing invalid has it.
		setTimeout(() => {
			if (!document.activeElement?.matches(':invalid, [aria-invalid="true"]')) trigger?.focus();
		});
	}
</script>

{#snippet results(found: UsernameSuggestion[] | null)}
	<Command.Empty>{found === null ? m.username_combobox_type() : m.username_combobox_none()}</Command.Empty>
	{#if found !== null && found.length > 0}
		<Command.Group>
			{#each found as suggestion (suggestion.id)}
				<Command.Item
					value={suggestion.id}
					data-checked={suggestion.username === chosen?.username}
					onSelect={() => choose(suggestion)}
				>
					{#if kind === 'member'}
						<MemberAvatar src={suggestion.avatarUrl} name={suggestion.name} size="sm" />
					{/if}
					<span class="flex min-w-0 flex-col">
						<span class="truncate">{suggestion.name}</span>
						<span class="truncate text-xs text-muted-foreground">{suggestion.username}</span>
					</span>
					{#if suggestion.state !== 'active'}
						<MemberStateBadge state={suggestion.state} />
					{/if}
				</Command.Item>
			{/each}
		</Command.Group>
	{/if}
	{#if (freeform || found === null) && term !== '' && !found?.some((suggestion) => suggestion.username === term)}
		<Command.Group>
			<Command.Item value="typed" onSelect={() => choose({ username: term, name: term })}>
				<span class="truncate">{m.username_combobox_use({ text: term })}</span>
			</Command.Item>
		</Command.Group>
	{/if}
{/snippet}

<div class="relative flex gap-2">
	<!-- What the form posts: an input, so that the browser checks a required account; never shown or reached. -->
	<input
		{name}
		value={chosen?.username ?? ''}
		{required}
		tabindex="-1"
		aria-hidden="true"
		class="sr-only"
		oninvalid={missing}
	/>
	<Popover.Root bind:open onOpenChange={opened}>
		<Popover.Trigger {id} bind:ref={trigger}>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="outline"
					role="combobox"
					aria-expanded={open}
					aria-invalid={invalid || undefined}
					data-empty={chosen === null}
					class="min-w-0 flex-1 justify-between font-normal data-[empty=true]:text-muted-foreground"
				>
					{#if chosen === null}
						<span class="truncate">
							{placeholder ??
								(kind === 'member' ? m.username_combobox_member() : m.username_combobox_service_account())}
						</span>
					{:else}
						<span class="flex min-w-0 gap-2">
							<span class="truncate">{chosen.name}</span>
							{#if chosen.name !== chosen.username}
								<span class="truncate text-muted-foreground">{chosen.username}</span>
							{/if}
						</span>
					{/if}
					<IconSelector data-icon="inline-end" />
				</Button>
			{/snippet}
		</Popover.Trigger>
		<Popover.Content class="w-(--bits-popover-anchor-width) min-w-64 p-0" align="start">
			<!-- The directory searches: the list shows what it found as it is. -->
			<Command.Root shouldFilter={false}>
				<Command.Input placeholder={hint} aria-label={hint} bind:value={() => search, typed} />
				<Command.List>
					<svelte:boundary>
						{@render results(await suggest(term))}

						{#snippet pending()}
							<Command.Loading>{m.username_combobox_searching()}</Command.Loading>
						{/snippet}

						{#snippet failed(_, reset)}
							<div class="flex flex-col items-center gap-2 py-6 text-sm">
								{m.load_failed()}
								<Button variant="outline" size="sm" onclick={() => suggest(term).refresh().then(reset, reset)}>
									{m.load_retry()}
								</Button>
							</div>
						{/snippet}
					</svelte:boundary>
				</Command.List>
			</Command.Root>
		</Popover.Content>
	</Popover.Root>
	{#if !required && chosen !== null}
		<Button variant="ghost" size="icon" aria-label={m.username_combobox_clear()} onclick={() => (chosen = null)}>
			<IconX />
		</Button>
	{/if}
</div>
