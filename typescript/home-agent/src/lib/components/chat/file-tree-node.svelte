<script lang="ts" module>
	/** A folder or a file of a file tree. */
	export type FileNode =
		| { type: 'folder'; name: string; path: string; children: FileNode[] }
		| { type: 'file'; name: string; path: string; size: number };

	/** The files under `root` (a mount, `/session`) as a tree of what lies under it, folders first. */
	export function fileTree(root: string, files: { path: string; size: number }[]): FileNode[] {
		const top: FileNode[] = [];
		for (const file of files) {
			const segments = file.path.slice(root.length + 1).split('/');
			let level = top;
			let path = root;
			for (const name of segments.slice(0, -1)) {
				path = `${path}/${name}`;
				let folder = level.find((node) => node.type === 'folder' && node.name === name);
				if (folder === undefined) {
					folder = { type: 'folder', name, path, children: [] };
					level.push(folder);
				}
				if (folder.type === 'folder') level = folder.children;
			}
			level.push({ type: 'file', name: segments.at(-1) ?? file.path, path: file.path, size: file.size });
		}
		const sort = (nodes: FileNode[]) => {
			nodes.sort((a, b) => (a.type === b.type ? a.name.localeCompare(b.name) : a.type === 'folder' ? -1 : 1));
			for (const node of nodes) if (node.type === 'folder') sort(node.children);
		};
		sort(top);
		return top;
	}
</script>

<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon, Delete02Icon, File01Icon, Folder01Icon } from '@hugeicons/core-free-icons';
	import Self from './file-tree-node.svelte';
	import { Button } from 'ui-shadcn/button';
	import * as Collapsible from 'ui-shadcn/collapsible';
	import { downloadHref } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatBytes } from '#lib/views.js';

	/** A folder that opens to what is in it, or a file that downloads, with a delete action. */
	let {
		node,
		sessionId,
		ondelete
	}: { node: FileNode; sessionId: string; ondelete: (path: string) => void } = $props();
</script>

{#if node.type === 'folder'}
	<Collapsible.Root open class="group/folder">
		<Collapsible.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="ghost" size="sm" class="w-full justify-start">
					<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} class="transition-transform group-data-[state=open]/folder:rotate-90" />
					<HugeiconsIcon icon={Folder01Icon} strokeWidth={2} />
					<span class="truncate">{node.name}</span>
				</Button>
			{/snippet}
		</Collapsible.Trigger>
		<Collapsible.Content>
			<div class="ms-4 flex flex-col">
				{#each node.children as child (child.path)}
					<Self node={child} {sessionId} {ondelete} />
				{/each}
			</div>
		</Collapsible.Content>
	</Collapsible.Root>
{:else}
	<div class="group/file flex items-center gap-1">
		<Button
			variant="ghost"
			size="sm"
			class="min-w-0 flex-1 justify-start"
			href={downloadHref(node.path, sessionId)}
			download={node.name}
			title={m.files_download({ name: node.name })}
		>
			<HugeiconsIcon icon={File01Icon} strokeWidth={2} />
			<span class="truncate">{node.name}</span>
			<span class="ms-auto shrink-0 text-xs text-muted-foreground tabular-nums">{formatBytes(node.size)}</span>
		</Button>
		<Button
			variant="ghost"
			size="icon-sm"
			aria-label={m.files_delete({ name: node.name })}
			title={m.files_delete({ name: node.name })}
			onclick={() => ondelete(node.path)}
		>
			<HugeiconsIcon icon={Delete02Icon} strokeWidth={2} />
		</Button>
	</div>
{/if}
