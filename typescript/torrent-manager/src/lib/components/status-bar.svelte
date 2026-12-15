<script lang="ts">
	import { IconArrowDown, IconArrowUp, type Icon } from '@tabler/icons-svelte';
	import { Label } from '#lib/components/ui/label/index.js';
	import { Separator } from '#lib/components/ui/separator/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { formatBytes, formatLimit, formatSpeed } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { AgentView, Can, TransferView } from '#lib/torrents.js';

	/**
	 * The foot of the torrent list: the agent and qBittorrent, the free disk
	 * space, and the total speeds with their limits. `onaltspeed` turns
	 * qBittorrent's alternative speed limits on or off.
	 */
	let {
		agent,
		transfer,
		can,
		onaltspeed
	}: {
		agent: AgentView;
		transfer: TransferView;
		can: Can;
		onaltspeed: (enabled: boolean) => void;
	} = $props();
</script>

{#snippet speed(label: string, Arrow: Icon, bytesPerSecond: number, limit: number)}
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<span {...props} class="flex items-center gap-1 tabular-nums">
					<Arrow class="size-3.5" aria-label={label} />
					{formatSpeed(bytesPerSecond)}
					<span class="text-muted-foreground">({formatLimit(limit)})</span>
				</span>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Content>{label}</Tooltip.Content>
	</Tooltip.Root>
{/snippet}

<footer class="flex h-9 shrink-0 items-center gap-3 overflow-x-auto border-t px-4 text-xs whitespace-nowrap">
	<span>
		{agent.connected ? m.status_agent({ version: agent.agentVersion || '?' }) : m.status_agent_offline()}
	</span>
	{#if agent.connected && agent.qbittorrentReachable}
		<Separator orientation="vertical" />
		<span>{m.status_qbittorrent({ version: agent.qbittorrentVersion || '?' })}</span>
	{/if}
	<Separator orientation="vertical" />
	<span>{m.status_free_space({ size: formatBytes(transfer.freeSpace) })}</span>
	<div class="ms-auto flex items-center gap-3">
		{#if can.manage}
			<div class="flex items-center gap-2">
				<Switch
					id="alt-speed"
					size="sm"
					disabled={!agent.connected}
					bind:checked={() => transfer.altSpeedEnabled, onaltspeed}
				/>
				<Label for="alt-speed" class="text-xs font-normal">{m.status_alt_speed()}</Label>
			</div>
			<Separator orientation="vertical" />
		{/if}
		{@render speed(m.status_download(), IconArrowDown, transfer.downloadSpeed, transfer.downloadLimit)}
		{@render speed(m.status_upload(), IconArrowUp, transfer.uploadSpeed, transfer.uploadLimit)}
	</div>
</footer>
