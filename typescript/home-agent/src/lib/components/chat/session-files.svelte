<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Folder02Icon } from '@hugeicons/core-free-icons';
	import { toast } from 'svelte-sonner';
	import FileTreeNode, { fileTree } from '#lib/components/chat/file-tree-node.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import * as AlertDialog from 'ui-shadcn/alert-dialog';
	import { Button } from 'ui-shadcn/button';
	import * as Sheet from 'ui-shadcn/sheet';
	import { errorMessage } from '#lib/errors.js';
	import { deleteFile, sessionFiles } from '#lib/files.remote.js';
	import { fileName } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	/** The files of the session and the member's lasting ones, as trees, in a sheet. */
	let { sessionId }: { sessionId: string } = $props();

	let open = $state(false);
	/** The file whose deletion is being asked about. */
	let deleting = $state<string | null>(null);

	async function remove(path: string) {
		deleting = null;
		try {
			await deleteFile({ sessionId, path });
			toast.success(m.files_deleted({ name: fileName(path) }));
		} catch (e) {
			toast.error(errorMessage(e));
		}
	}
</script>

<Sheet.Root
	bind:open={
		() => open,
		(next) => {
			open = next;
			// What the agent wrote since the sheet was last open.
			if (next) void sessionFiles(sessionId).refresh();
		}
	}
>
	<Sheet.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="icon-sm" title={m.files_title()} aria-label={m.files_title()}>
				<HugeiconsIcon icon={Folder02Icon} strokeWidth={2} />
			</Button>
		{/snippet}
	</Sheet.Trigger>
	<Sheet.Content class="overflow-y-auto">
		<Sheet.Header>
			<Sheet.Title>{m.files_title()}</Sheet.Title>
			<Sheet.Description>{m.files_description()}</Sheet.Description>
		</Sheet.Header>
		{#if open}
			<div class="flex flex-col gap-6 px-4 pb-4">
				<Deferred value={sessionFiles(sessionId)} rows={4}>
					{#snippet children(files)}
						{#each [{ root: '/session', label: m.files_session(), listed: files.session }, { root: '/home', label: m.files_home(), listed: files.home }] as mount (mount.root)}
							<section class="flex flex-col gap-1">
								<h3 class="font-mono text-sm font-medium">{mount.root}</h3>
								<p class="text-xs text-muted-foreground">{mount.label}</p>
								{#each fileTree(mount.root, mount.listed) as node (node.path)}
									<FileTreeNode {node} {sessionId} ondelete={(path) => (deleting = path)} />
								{:else}
									<p class="text-sm text-muted-foreground">{m.files_none()}</p>
								{/each}
							</section>
						{/each}
					{/snippet}
				</Deferred>
			</div>
		{/if}
	</Sheet.Content>
</Sheet.Root>

<AlertDialog.Root
	bind:open={
		() => deleting !== null,
		(next) => {
			if (!next) deleting = null;
		}
	}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>{m.files_delete_title({ name: fileName(deleting ?? '') })}</AlertDialog.Title>
			<AlertDialog.Description>{m.files_delete_description()}</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{m.dialog_cancel()}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={() => deleting !== null && remove(deleting)}>
				{m.delete()}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
