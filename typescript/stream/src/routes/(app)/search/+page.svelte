<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Search01Icon } from '@hugeicons/core-free-icons';
	import { onDestroy, onMount } from 'svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import TitleGrid from '#lib/components/title-grid.svelte';
	import * as Empty from 'ui-shadcn/empty';
	import { Input } from 'ui-shadcn/input';
	import { search } from '#lib/discovery.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	/** The search is the address's; the field runs ahead of it while the member types. */
	const q = $derived((page.url.searchParams.get('q') ?? '').trim());
	let text = $state(page.url.searchParams.get('q') ?? '');
	const titles = $derived(q === '' ? [] : await search(q));

	let field = $state<HTMLElement | null>(null);
	let timer: ReturnType<typeof setTimeout> | undefined;

	function typed() {
		clearTimeout(timer);
		timer = setTimeout(() => {
			void goto(`?q=${encodeURIComponent(text)}`, { replace: true, reset: false });
		}, 300);
	}

	onMount(() => field?.focus());
	onDestroy(() => clearTimeout(timer));
</script>

<PageTitle parts={[m.nav_search()]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="sr-only">{m.nav_search()}</h1>
		<Input
			type="search"
			bind:ref={field}
			bind:value={text}
			oninput={typed}
			aria-label={m.search_label()}
			placeholder={m.search_placeholder()}
			maxlength={100}
			autocomplete="off"
		/>

		{#if titles.length > 0}
			<TitleGrid {titles} />
		{:else if q !== ''}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={Search01Icon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.search_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{/if}
	</div>
</div>
