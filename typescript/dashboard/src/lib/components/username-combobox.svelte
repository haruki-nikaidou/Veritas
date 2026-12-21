<script lang="ts">
	import { Button, FloatingPortal, Search, SkeletonText } from 'carbon-components-svelte';
	import { tick } from 'svelte';
	import MemberAvatar from '#lib/components/member-avatar.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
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
	 * take the text as typed instead. Only a choice from the list counts:
	 * text left without one goes back to the choice. `value` is the first
	 * username; `id` is the text field's, for a label's `for`, or
	 * `labelText` labels it in place. The field shows `placeholder` while
	 * empty (by default `hint`, what to type), and then `hint` under it. A
	 * `required` field stops the form like any required field; any other
	 * can be cleared.
	 *
	 * Carbon's `Search` with a list drawn in Carbon's search-menu style, not
	 * Carbon's `ComboBox` or `SearchMenu`: both count their rows through
	 * state their rows update as they mount, which this app's compiler mode
	 * leaves stale, so rows that arrive while the list is open are not drawn,
	 * or are drawn beside "No one matches".
	 */
	let {
		id,
		name,
		value = '',
		kind = 'member',
		labelText,
		placeholder,
		hint = m.members_search_hint(),
		required = false,
		freeform = false
	}: {
		id: string;
		name: string;
		value?: string;
		kind?: 'member' | 'service_account';
		labelText?: string | undefined;
		placeholder?: string;
		hint?: string;
		required?: boolean;
		freeform?: boolean;
	} = $props();

	/** An entry of the list: an account found, or the text as typed. */
	interface Option {
		/** The username it posts. */
		username: string;
		/** What the field shows once it is chosen. */
		name: string;
		suggestion: UsernameSuggestion | null;
	}

	const SEARCHES = { member: memberSuggestions, service_account: serviceAccountSuggestions };
	/** How long typing pauses before the list is searched, in milliseconds. */
	const PAUSE = 250;

	/** What the field posts, and the name it shows for it. Follows `value` when the page hands a new one. */
	let chosen = $derived<{ username: string; name: string } | null>(
		value === '' ? null : { username: value, name: value }
	);
	/** The field's text: the choice's name, or what is being typed. */
	let text = $derived(chosen?.name ?? '');
	/** The search the list shows: the text typed, once typing pauses. */
	let term = $state('');
	let timer: ReturnType<typeof setTimeout> | undefined;
	let focused = $state(false);
	/** Whether the list was put away (Escape, a choice) while the field keeps the focus. */
	let dismissed = $state(false);
	/** The option the arrow keys are on; -1 for none. */
	let active = $state(-1);
	let input = $state<HTMLInputElement | null>(null);
	let anchor = $state<HTMLElement | null>(null);
	// Whether the form was submitted without the required account.
	let missed = $state(false);

	const open = $derived(focused && !dismissed);
	/** The directory search of this kind of account, while the list is open. */
	const search = $derived(open ? SEARCHES[kind](term) : undefined);
	/** What the directory found; `null` when the caller may not read it, `undefined` until it answers. */
	const found = $derived(search?.current);
	const loading = $derived(search?.loading ?? false);

	const options = $derived.by(() => {
		const list: Option[] = (found ?? []).map((suggestion) => ({
			username: suggestion.username,
			name: suggestion.name,
			suggestion
		}));
		if ((freeform || found === null) && term !== '' && !list.some((option) => option.username === term)) {
			list.push({ username: term, name: term, suggestion: null });
		}
		return list;
	});
	/** Why the list is empty, once it has answered: shown for a search, and to a caller who must type. */
	const empty = $derived(
		loading || options.length > 0 || (term === '' && found !== null && !search?.error)
			? null
			: search?.error
				? m.load_failed()
				: found === null
					? m.username_combobox_type()
					: m.username_combobox_none()
	);
	const shown = $derived(open && (loading || options.length > 0 || empty !== null));
	const menuId = $derived(`${id}-menu`);
	const optionId = (index: number) => `${id}-option-${index}`;

	function typed() {
		dismissed = false;
		active = -1;
		clearTimeout(timer);
		const next = text.trim();
		if (next === '') term = '';
		else timer = setTimeout(() => (term = next), PAUSE);
	}

	function choose(option: Option) {
		chosen = { username: option.username, name: option.name };
		text = option.name;
		dismissed = true;
		active = -1;
	}

	function cleared() {
		clearTimeout(timer);
		chosen = null;
		term = '';
		active = -1;
	}

	/** The field lost the focus: the list closes, and text typed without a choice goes back to the choice. */
	function left() {
		clearTimeout(timer);
		focused = false;
		active = -1;
		text = chosen?.name ?? '';
	}

	async function move(step: number) {
		if (options.length === 0) return;
		active = (active + step + options.length) % options.length;
		await tick();
		document.getElementById(optionId(active))?.scrollIntoView({ block: 'nearest' });
	}

	function keydown(event: KeyboardEvent) {
		if (event.isComposing) return;
		switch (event.key) {
			case 'ArrowDown':
				event.preventDefault();
				if (dismissed) dismissed = false;
				else void move(1);
				break;
			case 'ArrowUp':
				if (!shown) return;
				event.preventDefault();
				void move(-1);
				break;
			case 'Enter':
				if (shown && options[active]) {
					event.preventDefault();
					choose(options[active]);
				}
				break;
			case 'Escape':
				if (shown) {
					// Put the list away only: keep the text, and keep a dialog around the field open.
					event.preventDefault();
					event.stopImmediatePropagation();
					dismissed = true;
					active = -1;
				}
				break;
		}
	}

	/** The form was submitted without the required account: mark the field, in place of the browser's bubble. */
	function missing(event: Event) {
		event.preventDefault();
		missed = true;
		// The browser focuses the first field it reports itself; take the
		// focus only when nothing invalid has it.
		setTimeout(() => {
			if (!document.activeElement?.matches(':invalid, [aria-invalid="true"]')) input?.focus();
		});
	}
</script>

<!-- What the form posts: an input, so that the browser checks a required account; never shown or reached. -->
<input
	{name}
	value={chosen?.username ?? ''}
	{required}
	tabindex="-1"
	aria-hidden="true"
	class="bx--visually-hidden"
	oninvalid={missing}
/>
<div bind:this={anchor}>
	<Search
		{id}
		size="lg"
		labelText={labelText ?? ''}
		hideLabel={labelText === undefined}
		placeholder={placeholder ?? hint}
		helperText={placeholder === undefined ? '' : hint}
		invalid={missed && chosen === null}
		invalidText={kind === 'member' ? m.username_combobox_member() : m.username_combobox_service_account()}
		closeButtonLabelText={m.username_combobox_clear()}
		role="combobox"
		aria-autocomplete="list"
		aria-expanded={shown}
		aria-controls={shown ? menuId : undefined}
		aria-activedescendant={shown && active >= 0 ? optionId(active) : undefined}
		bind:value={text}
		bind:ref={input}
		on:keydown={keydown}
		on:focus={() => {
			focused = true;
			dismissed = false;
		}}
		on:blur={left}
		on:input={typed}
		on:clear={cleared}
	/>
</div>
{#if open}
	<FloatingPortal {anchor} open={shown}>
		<!-- Pressing in the list keeps the focus in the field, as a list box's options do. -->
		<div
			id={menuId}
			role="listbox"
			tabindex="-1"
			aria-label={labelText ?? placeholder ?? hint}
			aria-busy={loading || undefined}
			class="bx--search-menu__menu bx--search-menu__menu--lg"
			class:bx--search-menu__menu--hidden={!shown}
			onmousedown={(event) => event.preventDefault()}
		>
			{#each options as option, index (option.username)}
				<!-- The keys stay in the field, which moves through the options by `aria-activedescendant`. -->
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<div
					id={optionId(index)}
					role="option"
					tabindex="-1"
					aria-selected={index === active}
					class="bx--search-menu-item"
					class:bx--search-menu-item--highlighted={index === active}
					onclick={() => choose(option)}
					onmouseenter={() => (active = index)}
				>
					<span class="bx--search-menu-item__label">
						{#if option.suggestion === null}
							{m.username_combobox_use({ text: option.username })}
						{:else}
							<span class="account">
								{#if kind === 'member'}
									<MemberAvatar src={option.suggestion.avatarUrl} name={option.suggestion.name} size="sm" />
								{/if}
								<span class="names">
									<span>{option.suggestion.name}</span>
									{#if option.suggestion.name !== option.username}
										<span class="username">{option.username}</span>
									{/if}
								</span>
								{#if option.suggestion.state !== null && option.suggestion.state !== 'active'}
									<MemberStateBadge state={option.suggestion.state} />
								{/if}
							</span>
						{/if}
					</span>
				</div>
			{/each}
			{#if loading}
				<div class="bx--search-menu-item bx--search-menu-item--skeleton" aria-hidden="true">
					<SkeletonText width="75%" />
				</div>
			{:else if empty !== null}
				<div class="bx--search-menu__no-results" role="status">
					{empty}
					{#if search?.error}
						<Button kind="ghost" size="small" onclick={() => search?.refresh()}>{m.load_retry()}</Button>
					{/if}
				</div>
			{/if}
		</div>
	</FloatingPortal>
{/if}

<style>
	.account {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-width: 0;
	}

	.names {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.username {
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
	}
</style>