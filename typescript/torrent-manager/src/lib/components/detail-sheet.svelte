<script lang="ts">
	import { IconAlertCircle, IconPencil } from '@tabler/icons-svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { Separator } from '#lib/components/ui/separator/index.js';
	import * as Sheet from '#lib/components/ui/sheet/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import {
		formatBytes,
		formatDuration,
		formatEta,
		formatLimit,
		formatPercent,
		formatRatio,
		formatSpeed,
		formatUnix
	} from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { poll } from '#lib/poll.js';
	import { stateLabel, stateVariant } from '#lib/states.js';
	import { detail, peers } from '#lib/torrents.remote.js';
	import type { Can, FilePriorityName, TorrentView } from '#lib/torrents.js';

	/**
	 * One torrent in full, in a sheet: what the list knows of it, and what
	 * qBittorrent is asked while the sheet is open (properties, trackers and
	 * files every 5 s, the peers every 2 s while their tab shows).
	 * `onpriority` changes a file's priority and resolves to whether it did.
	 */
	let {
		open = $bindable(false),
		torrent,
		categoryName,
		can,
		offline,
		onedit,
		onpriority
	}: {
		open: boolean;
		torrent: TorrentView | undefined;
		/** The name of the torrent's category, if it has one. */
		categoryName: string | undefined;
		can: Can;
		offline: boolean;
		onedit: () => void;
		onpriority: (index: number, priority: FilePriorityName) => Promise<boolean>;
	} = $props();

	/** Files shown at first, and added by each "show more": a torrent can hold thousands. */
	const FILES_STEP = 200;

	const TRACKER_STATUS = [
		m.tracker_disabled,
		m.tracker_not_contacted,
		m.tracker_working,
		m.tracker_updating,
		m.tracker_not_working
	];

	let tab = $state('general');
	let filesShown = $state(FILES_STEP);

	const hash = $derived(open ? torrent?.infoHash : undefined);
	const info = $derived(hash === undefined ? null : detail(hash));
	const peerList = $derived(hash === undefined || tab !== 'peers' ? null : peers(hash));

	$effect(() => poll(info, 5000));
	$effect(() => poll(peerList, 2000));

	const priorities = $derived<{ value: FilePriorityName; label: string }[]>([
		{ value: 'DO_NOT_DOWNLOAD', label: m.priority_skip() },
		{ value: 'NORMAL', label: m.priority_normal() },
		{ value: 'HIGH', label: m.priority_high() },
		{ value: 'MAXIMAL', label: m.priority_maximal() }
	]);

	async function setPriority(index: number, priority: FilePriorityName) {
		if (await onpriority(index, priority)) await info?.refresh();
	}

	/** A count qBittorrent may not know (-1). */
	function count(value: number): string {
		return value < 0 ? '—' : String(value);
	}
</script>

{#snippet item(label: string, value: string)}
	<dt class="text-muted-foreground">{label}</dt>
	<dd class="min-w-0 break-words">{value || '—'}</dd>
{/snippet}

<!-- What a tab shows while qBittorrent has not answered, or when it could not be asked. -->
{#snippet waiting(query: { error: App.Error | undefined; ready: boolean } | null)}
	{#if query?.error}
		<Alert.Root variant="destructive">
			<IconAlertCircle />
			<Alert.Title>{m.load_failed()}</Alert.Title>
			<Alert.Description>{query.error.message}</Alert.Description>
		</Alert.Root>
	{:else if !query?.ready}
		<div class="flex flex-col gap-3">
			{#each { length: 4 }, row (row)}
				<Skeleton class="h-8 w-full" />
			{/each}
		</div>
	{/if}
{/snippet}

{#snippet none(text: string)}
	<Empty.Root class="border border-dashed">
		<Empty.Header>
			<Empty.Title>{text}</Empty.Title>
		</Empty.Header>
	</Empty.Root>
{/snippet}

<Sheet.Root bind:open>
	<Sheet.Content class="gap-0 data-[side=right]:w-full data-[side=right]:sm:max-w-4xl">
		{#if torrent}
			{@const properties = info?.current?.properties}
			<Sheet.Header class="pe-12">
				<Sheet.Title class="truncate">{torrent.title || torrent.name}</Sheet.Title>
				<Sheet.Description class="truncate">{torrent.title ? torrent.name : torrent.infoHash}</Sheet.Description>
			</Sheet.Header>
			<Tabs.Root bind:value={tab} class="min-h-0 flex-1 px-4 pb-4">
				<Tabs.List>
					<Tabs.Trigger value="general">{m.detail_general()}</Tabs.Trigger>
					<Tabs.Trigger value="trackers">{m.detail_trackers()}</Tabs.Trigger>
					<Tabs.Trigger value="files">{m.detail_files()}</Tabs.Trigger>
					<Tabs.Trigger value="peers">{m.detail_peers()}</Tabs.Trigger>
				</Tabs.List>

				<Tabs.Content value="general" class="flex min-h-0 flex-col gap-4 overflow-y-auto pt-2">
					<section class="flex flex-col gap-3">
						<div class="flex items-center justify-between">
							<h3 class="font-medium">{m.detail_metadata()}</h3>
							<Button variant="outline" size="sm" onclick={onedit}>
								<IconPencil data-icon="inline-start" />
								{m.edit()}
							</Button>
						</div>
						<dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2">
							{@render item(m.metadata_title_field(), torrent.title)}
							{@render item(m.metadata_category(), categoryName ?? '')}
							{#each Object.entries(torrent.attributes) as [name, value] (name)}
								{@render item(name, value)}
							{/each}
						</dl>
					</section>
					<Separator />
					<section class="flex flex-col gap-3">
						<h3 class="font-medium">{m.detail_transfer()}</h3>
						<div class="flex items-center gap-3">
							<Badge variant={stateVariant(torrent.state)}>{stateLabel(torrent.state)}</Badge>
							<Progress value={torrent.progress * 100} class="flex-1" />
							<span class="text-xs tabular-nums">{formatPercent(torrent.progress)}</span>
						</div>
						<dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2">
							{@render item(
								m.column_size(),
								m.detail_size_of({ size: formatBytes(torrent.size), total: formatBytes(torrent.totalSize) })
							)}
							{@render item(m.detail_downloaded(), formatBytes(torrent.downloaded))}
							{@render item(m.detail_uploaded(), formatBytes(torrent.uploaded))}
							{@render item(m.column_ratio(), formatRatio(torrent.ratio))}
							{@render item(
								m.detail_download_speed(),
								m.detail_speed_limit({
									speed: formatSpeed(torrent.downloadSpeed),
									limit: formatLimit(torrent.downloadLimit)
								})
							)}
							{@render item(
								m.detail_upload_speed(),
								m.detail_speed_limit({
									speed: formatSpeed(torrent.uploadSpeed),
									limit: formatLimit(torrent.uploadLimit)
								})
							)}
							{@render item(m.column_eta(), formatEta(torrent.etaSeconds))}
							{@render item(m.column_seeds(), `${torrent.seedsConnected} (${torrent.seedsTotal})`)}
							{@render item(m.column_peers(), `${torrent.leechersConnected} (${torrent.leechersTotal})`)}
							{@render item(m.detail_availability(), count(Math.round(torrent.availability * 100) / 100))}
							{#if properties}
								{@render item(
									m.detail_average_speed(),
									`↓ ${formatSpeed(properties.downloadSpeedAvg)} · ↑ ${formatSpeed(properties.uploadSpeedAvg)}`
								)}
								{@render item(
									m.detail_connections(),
									`${properties.connections} (${count(properties.connectionsLimit)})`
								)}
								{@render item(m.detail_time_active(), formatDuration(properties.timeElapsedSeconds))}
								{@render item(m.detail_seeding_time(), formatDuration(properties.seedingTimeSeconds))}
								{@render item(m.detail_wasted(), formatBytes(properties.totalWasted))}
								{@render item(m.detail_reannounce(), formatDuration(properties.reannounceSeconds))}
							{/if}
						</dl>
					</section>
					<Separator />
					<section class="flex flex-col gap-3">
						<h3 class="font-medium">{m.detail_torrent()}</h3>
						<dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2">
							{@render item(m.column_name(), torrent.name)}
							{@render item(m.detail_hash(), torrent.infoHash)}
							{@render item(m.add_save_path(), torrent.savePath)}
							{@render item(m.detail_content_path(), torrent.contentPath)}
							{@render item(m.qb_category(), torrent.category)}
							{@render item(m.tags(), torrent.tags.join(', '))}
							{@render item(m.detail_tracker(), torrent.tracker)}
							{@render item(m.column_added(), formatUnix(torrent.addedAt))}
							{@render item(m.detail_completed(), formatUnix(torrent.completedAt))}
							{@render item(m.detail_last_activity(), formatUnix(torrent.lastActivityAt))}
							{@render item(m.detail_private(), torrent.private ? m.yes() : m.no())}
							{#if properties}
								{@render item(
									m.detail_pieces(),
									m.detail_pieces_of({
										have: properties.piecesHave,
										total: properties.piecesTotal,
										size: formatBytes(properties.pieceSize)
									})
								)}
								{@render item(m.detail_created_by(), properties.createdBy)}
								{@render item(m.detail_created_at(), formatUnix(properties.createdAt))}
								{@render item(m.detail_comment(), properties.comment)}
							{/if}
						</dl>
						{@render waiting(info)}
					</section>
				</Tabs.Content>

				<Tabs.Content value="trackers" class="flex min-h-0 flex-col gap-3 overflow-y-auto pt-2">
					{@render waiting(info)}
					<!-- A hidden tab stays mounted: its table is rendered only while it shows. -->
					{#if tab === 'trackers' && info?.current}
						{#if info.current.trackers.length === 0}
							{@render none(m.trackers_none())}
						{:else}
							<Table.Root>
								<Table.Header>
									<Table.Row>
										<Table.Head>{m.tracker_url()}</Table.Head>
										<Table.Head>{m.column_status()}</Table.Head>
										<Table.Head class="text-end">{m.tracker_tier()}</Table.Head>
										<Table.Head class="text-end">{m.column_seeds()}</Table.Head>
										<Table.Head class="text-end">{m.column_peers()}</Table.Head>
										<Table.Head class="text-end">{m.tracker_downloaded()}</Table.Head>
										<Table.Head>{m.tracker_message()}</Table.Head>
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each info.current.trackers as tracker (tracker.url)}
										<Table.Row>
											<Table.Cell class="max-w-72 truncate">{tracker.url}</Table.Cell>
											<Table.Cell>{(TRACKER_STATUS[tracker.status] ?? m.state_unknown)()}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{count(tracker.tier)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{count(tracker.seeds)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{count(tracker.leechers)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{count(tracker.downloaded)}</Table.Cell>
											<Table.Cell class="max-w-72 truncate">{tracker.message}</Table.Cell>
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
						{/if}
					{/if}
				</Tabs.Content>

				<Tabs.Content value="files" class="flex min-h-0 flex-col gap-3 overflow-y-auto pt-2">
					{@render waiting(info)}
					{#if tab === 'files' && info?.current}
						{@const files = info.current.files}
						{#if files.length === 0}
							{@render none(m.files_none())}
						{:else}
							<Table.Root>
								<Table.Header>
									<Table.Row>
										<Table.Head>{m.column_name()}</Table.Head>
										<Table.Head class="text-end">{m.column_size()}</Table.Head>
										<Table.Head>{m.column_progress()}</Table.Head>
										<Table.Head>{m.files_priority()}</Table.Head>
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each files.slice(0, filesShown) as file (file.index)}
										<Table.Row>
											<Table.Cell class="max-w-96 truncate">{file.name}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatBytes(file.size)}</Table.Cell>
											<Table.Cell>
												<div class="flex items-center gap-2">
													<Progress value={file.progress * 100} class="w-20" />
													<span class="text-xs tabular-nums">{formatPercent(file.progress)}</span>
												</div>
											</Table.Cell>
											<Table.Cell>
												{#if can.manage}
													<Select.Root
														type="single"
														items={priorities}
														disabled={offline}
														bind:value={
															() => file.priority,
															(priority) => void setPriority(file.index, priority as FilePriorityName)
														}
													>
														<Select.Trigger size="sm" aria-label={m.files_priority()}>
															<Select.Value />
														</Select.Trigger>
														<Select.Content>
															<Select.Group>
																{#each priorities as priority (priority.value)}
																	<Select.Item value={priority.value} label={priority.label} />
																{/each}
															</Select.Group>
														</Select.Content>
													</Select.Root>
												{:else}
													{priorities.find((priority) => priority.value === file.priority)?.label}
												{/if}
											</Table.Cell>
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
							{#if files.length > filesShown}
								<Button variant="outline" size="sm" class="self-start" onclick={() => (filesShown += FILES_STEP)}>
									{m.files_more({ count: files.length - filesShown })}
								</Button>
							{/if}
						{/if}
					{/if}
				</Tabs.Content>

				<Tabs.Content value="peers" class="flex min-h-0 flex-col gap-3 overflow-y-auto pt-2">
					{@render waiting(peerList)}
					{#if peerList?.current}
						{#if peerList.current.length === 0}
							{@render none(m.peers_none())}
						{:else}
							<Table.Root>
								<Table.Header>
									<Table.Row>
										<Table.Head>{m.peer_address()}</Table.Head>
										<Table.Head>{m.peer_client()}</Table.Head>
										<Table.Head>{m.peer_country()}</Table.Head>
										<Table.Head>{m.peer_connection()}</Table.Head>
										<Table.Head>{m.peer_flags()}</Table.Head>
										<Table.Head class="text-end">{m.column_progress()}</Table.Head>
										<Table.Head class="text-end">{m.column_down()}</Table.Head>
										<Table.Head class="text-end">{m.column_up()}</Table.Head>
										<Table.Head class="text-end">{m.detail_downloaded()}</Table.Head>
										<Table.Head class="text-end">{m.detail_uploaded()}</Table.Head>
										<Table.Head class="text-end">{m.peer_relevance()}</Table.Head>
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each peerList.current as peer (peer.address)}
										<Table.Row>
											<Table.Cell>{peer.address}</Table.Cell>
											<Table.Cell class="max-w-48 truncate">{peer.client}</Table.Cell>
											<Table.Cell>{peer.countryCode.toUpperCase()}</Table.Cell>
											<Table.Cell>{peer.connection}</Table.Cell>
											<Table.Cell>{peer.flags}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatPercent(peer.progress)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatSpeed(peer.downloadSpeed)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatSpeed(peer.uploadSpeed)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatBytes(peer.downloaded)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatBytes(peer.uploaded)}</Table.Cell>
											<Table.Cell class="text-end tabular-nums">{formatPercent(peer.relevance)}</Table.Cell>
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
						{/if}
					{/if}
				</Tabs.Content>
			</Tabs.Root>
		{:else}
			<Sheet.Header>
				<Sheet.Title>{m.action_details()}</Sheet.Title>
			</Sheet.Header>
		{/if}
	</Sheet.Content>
</Sheet.Root>
