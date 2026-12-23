<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Clock01Icon } from '@hugeicons/core-free-icons';
	import Cover from '#lib/components/cover.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import * as Empty from 'ui-shadcn/empty';
	import { history } from '#lib/discovery.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { episodeLine } from '#lib/stream.js';

	const DAY_MS = 24 * 60 * 60 * 1000;

	/** What a day is called: today and yesterday by their names, any other by its date. */
	function dayName(at: Date): string {
		const midnight = (date: Date) => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
		// Rounded: a day the clocks change is an hour longer or shorter.
		const days = Math.round((midnight(new Date()) - midnight(at)) / DAY_MS);
		return days <= 1
			? new Intl.RelativeTimeFormat(getLocale(), { numeric: 'auto' }).format(-days, 'day')
			: new Intl.DateTimeFormat(getLocale(), { dateStyle: 'full' }).format(at);
	}

	const entries = $derived(await history());
	/** Each entry with the day it starts, if it is the first of one. */
	const rows = $derived.by(() => {
		let last = '';
		return entries.map((entry) => {
			const day = dayName(new Date(entry.watchedAt));
			const heading = day === last ? null : day;
			last = day;
			return { entry, heading };
		});
	});
	const timeFormat = $derived(new Intl.DateTimeFormat(getLocale(), { timeStyle: 'short' }));
</script>

<PageTitle parts={[m.nav_history()]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{m.nav_history()}</h1>

		{#if rows.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={Clock01Icon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.history_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<!-- One list, not one per day: the server may be in another time zone, and only the headings then move. -->
			<div class="ms-1.5 flex flex-col border-s ps-6 max-sm:ps-4">
				{#each rows as { entry, heading } (entry.title.id)}
					{#if heading !== null}
						<h2 class="relative pt-6 pb-2 font-semibold first-letter:uppercase first:pt-0">
							<span
								class="absolute -start-6 bottom-3.5 size-3 -translate-x-1/2 rounded-full border-2 border-background bg-accent max-sm:-start-4 rtl:translate-x-1/2"
							></span>
							{heading}
						</h2>
					{/if}
					<a
						href={resolve('/(app)/titles/[title]', { title: entry.title.id })}
						class="-mx-2 flex items-center gap-4 rounded-xl p-2 outline-none hover:bg-surface-hover focus-visible:status-focused"
					>
						<Cover title={entry.title} class="w-14 shrink-0" />
						<div class="flex min-w-0 flex-1 flex-col gap-0.5">
							<span class="line-clamp-2 font-medium break-words">{entry.title.name}</span>
							<span class="line-clamp-2 text-sm text-muted">{episodeLine(entry.episodeNumber, entry.episodeName)}</span>
							<span class="text-xs text-muted">{m.history_episodes({ count: entry.episodesWatched })}</span>
						</div>
						<time datetime={entry.watchedAt} class="shrink-0 text-sm text-muted tabular-nums">
							{timeFormat.format(new Date(entry.watchedAt))}
						</time>
					</a>
				{/each}
			</div>
		{/if}
	</div>
</div>
