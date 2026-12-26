<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon, Delete02Icon, File01Icon, Folder01Icon } from '@hugeicons/core-free-icons';
	import Self from './file-tree.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import { Button } from 'ui-shadcn/button';
	import * as Collapsible from 'ui-shadcn/collapsible';
	import { downloadHref, fileName } from '#lib/files.js';
	import { folderContents } from '#lib/files.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatBytes } from '#lib/views.js';

	/**
	 * What folder `path` holds directly: its folders, then its files, each by
	 * name. A folder is closed until it is opened, and only then is what it
	 * holds loaded. A file downloads. A file or a folder has a delete action:
	 * `ondelete` is told its path, and whether it is a folder.
	 */
	let {
		sessionId,
		path,
		ondelete
	}: { sessionId: string; path: string; ondelete: (path: string, folder: boolean) => void } = $props();

	/** The folders here that are open. */
	const opened = new SvelteSet<string>();

	function toggle(folder: string, open: boolean) {
		if (!open) {
			opened.delete(folder);
			return;
		}
		// What the agent wrote there since it was last open.
		void folderContents({ sessionId, path: folder }).refresh();
		opened.add(folder);
	}
</script>

<Deferred value={folderContents({ sessionId, path })} rows={1}>
	{#snippet children(contents)}
		{@const folders = [...contents.folders].sort((a, b) => fileName(a).localeCompare(fileName(b)))}
		{@const files = [...contents.files].sort((a, b) => fileName(a.path).localeCompare(fileName(b.path)))}
		{#each folders as folder (folder)}
			{@const name = fileName(folder)}
			<Collapsible.Root bind:open={() => opened.has(folder), (open) => toggle(folder, open)}>
				<div class="flex items-center gap-1">
					<Collapsible.Trigger>
						{#snippet child({ props })}
							<Button {...props} variant="ghost" size="sm" class="group/folder min-w-0 flex-1 justify-start">
								<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} class="transition-transform group-aria-expanded/folder:rotate-90" />
								<HugeiconsIcon icon={Folder01Icon} strokeWidth={2} />
								<span class="truncate">{name}</span>
							</Button>
						{/snippet}
					</Collapsible.Trigger>
					<Button
						variant="ghost"
						size="icon-sm"
						aria-label={m.files_delete({ name })}
						title={m.files_delete({ name })}
						onclick={() => ondelete(folder, true)}
					>
						<HugeiconsIcon icon={Delete02Icon} strokeWidth={2} />
					</Button>
				</div>
				<Collapsible.Content>
					{#if opened.has(folder)}
						<div class="ms-4 flex flex-col">
							<Self {sessionId} path={folder} {ondelete} />
						</div>
					{/if}
				</Collapsible.Content>
			</Collapsible.Root>
		{/each}
		{#each files as file (file.path)}
			{@const name = fileName(file.path)}
			<div class="group/file flex items-center gap-1">
				<Button
					variant="ghost"
					size="sm"
					class="min-w-0 flex-1 justify-start"
					href={downloadHref(file.path, sessionId)}
					download={name}
					title={m.files_download({ name })}
				>
					<HugeiconsIcon icon={File01Icon} strokeWidth={2} />
					<span class="truncate">{name}</span>
					<span class="ms-auto shrink-0 text-xs text-muted tabular-nums">{formatBytes(file.size)}</span>
				</Button>
				<Button
					variant="ghost"
					size="icon-sm"
					aria-label={m.files_delete({ name })}
					title={m.files_delete({ name })}
					onclick={() => ondelete(file.path, false)}
				>
					<HugeiconsIcon icon={Delete02Icon} strokeWidth={2} />
				</Button>
			</div>
		{/each}
		{#if folders.length === 0 && files.length === 0}
			<p class="px-2 text-sm text-muted">{m.files_none()}</p>
		{/if}
	{/snippet}
</Deferred>
