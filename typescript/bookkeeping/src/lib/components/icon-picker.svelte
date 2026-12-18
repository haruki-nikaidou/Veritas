<script lang="ts">
	import Icon from '#lib/components/icon.svelte';
	import { Input } from '#lib/components/ui/input/index.js';
	import { searchIcons } from '#lib/icons.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { cn } from '#lib/utils.js';

	/** Choose a `tabler` icon, submitted as `name` (`tabler:<name>`). */
	let { name, value = $bindable('tabler:dots') }: { name: string; value?: string } = $props();

	let search = $state('');
	let query = $state('');

	// Search once typing pauses.
	$effect(() => {
		const next = search;
		const timer = setTimeout(() => (query = next), 200);
		return () => clearTimeout(timer);
	});

	const results = $derived(searchIcons({ prefix: 'tabler', query }));
</script>

<div class="flex flex-col gap-2">
	<div class="flex items-center gap-2">
		<span class="flex size-9 shrink-0 items-center justify-center rounded-md border">
			<Icon icon={value} class="size-5" />
		</span>
		<Input bind:value={search} placeholder={m.icon_search()} aria-label={m.icon_search()} autocomplete="off" />
	</div>
	<div class="grid max-h-40 grid-cols-8 gap-1 overflow-y-auto rounded-md border p-1" role="listbox" aria-label={m.icon_choose()}>
		{#each results.current ?? [] as icon (icon)}
			{@const full = `tabler:${icon}`}
			<button
				type="button"
				role="option"
				aria-selected={value === full}
				title={icon}
				class={cn(
					'flex aspect-square items-center justify-center rounded-md hover:bg-accent',
					value === full && 'bg-primary text-primary-foreground hover:bg-primary'
				)}
				onclick={() => (value = full)}
			>
				<Icon icon={full} class="size-5" />
			</button>
		{:else}
			<p class="col-span-8 p-2 text-sm text-muted-foreground">{results.loading ? m.loading() : m.icon_none()}</p>
		{/each}
	</div>
	<input type="hidden" {name} {value} />
</div>
