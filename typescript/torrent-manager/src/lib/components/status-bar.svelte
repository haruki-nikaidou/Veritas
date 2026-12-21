<script lang="ts">
	import ArrowDown from 'carbon-icons-svelte/lib/ArrowDown.svelte';
	import ArrowUp from 'carbon-icons-svelte/lib/ArrowUp.svelte';
	import type { Icon } from '#lib/actions.js';
	import { formatBytes, formatLimit, formatSpeed } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { AgentView, TransferView } from '#lib/torrents.js';

	/**
	 * The foot of the torrent list: the agent and qBittorrent, the free disk
	 * space, and the total speeds with their limits.
	 */
	let { agent, transfer }: { agent: AgentView; transfer: TransferView } = $props();
</script>

{#snippet speed(label: string, Arrow: Icon, bytesPerSecond: number, limit: number)}
	<!-- The arrow names the figure; hovering it shows the name too. -->
	<span class="speed" title={label}>
		<Arrow size={16} aria-label={label} />
		{formatSpeed(bytesPerSecond)}
		<span class="limit">({formatLimit(limit)})</span>
	</span>
{/snippet}

<footer>
	<span>
		{agent.connected ? m.status_agent({ version: agent.agentVersion || '?' }) : m.status_agent_offline()}
	</span>
	{#if agent.connected && agent.qbittorrentReachable}
		<span class="item">{m.status_qbittorrent({ version: agent.qbittorrentVersion || '?' })}</span>
	{/if}
	<span class="item">{m.status_free_space({ size: formatBytes(transfer.freeSpace) })}</span>
	<div class="speeds">
		{@render speed(m.status_download(), ArrowDown, transfer.downloadSpeed, transfer.downloadLimit)}
		{@render speed(m.status_upload(), ArrowUp, transfer.uploadSpeed, transfer.uploadLimit)}
	</div>
</footer>

<style>
	footer {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-04);
		height: 2.25rem;
		padding-inline: var(--cds-spacing-05);
		overflow-x: auto;
		border-block-start: 1px solid var(--cds-border-subtle);
		background-color: var(--cds-layer);
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
		white-space: nowrap;
	}

	/* A rule before each item after the first. */
	.item {
		padding-inline-start: var(--cds-spacing-04);
		border-inline-start: 1px solid var(--cds-border-subtle);
	}

	.speeds {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-04);
		margin-inline-start: auto;
	}

	.speed {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-02);
		color: var(--cds-text-primary);
		font-variant-numeric: tabular-nums;
	}

	.limit {
		color: var(--cds-text-secondary);
	}
</style>
