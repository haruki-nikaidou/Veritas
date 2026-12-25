<script lang="ts">
	import {
		Button,
		DescriptionList,
		DescriptionListItem,
		EmptyState,
		InlineNotification,
		ProgressBar,
		Select,
		SelectItem,
		SidePanel,
		SkeletonText,
		Stack,
		Tab,
		TabContent,
		Tabs,
		Tag
	} from 'carbon-components-svelte';
	import Edit from 'carbon-icons-svelte/lib/Edit.svelte';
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
	import { stateLabel, stateTag } from '#lib/states.js';
	import { detail, peers } from '#lib/torrents.remote.js';
	import type { Can, FilePriorityName, TorrentView } from '#lib/torrents.js';

	/**
	 * One torrent in full, in a side panel: what the list knows of it, and
	 * what qBittorrent is asked while the panel is open (properties, trackers
	 * and files every 5 s, the peers every 2 s while their tab shows).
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

	/** The panel's tabs, in order: `selected` is an index into it. */
	const TABS = ['general', 'trackers', 'files', 'peers'] as const;

	const TRACKER_STATUS = [
		m.tracker_disabled,
		m.tracker_not_contacted,
		m.tracker_working,
		m.tracker_updating,
		m.tracker_not_working
	];

	let selected = $state(0);
	const tab = $derived(TABS[selected]);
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
	<DescriptionListItem term={label}><span class="value">{value || '—'}</span></DescriptionListItem>
{/snippet}

<!-- What a tab shows while qBittorrent has not answered, or when it could not be asked. -->
{#snippet waiting(query: { error: App.Error | undefined; ready: boolean } | null)}
	{#if query?.error}
		<InlineNotification
			kind="error"
			lowContrast
			hideCloseButton
			title={m.load_failed()}
			subtitle={query.error.message}
		/>
	{:else if !query?.ready}
		<SkeletonText paragraph lines={4} />
	{/if}
{/snippet}

{#snippet none(text: string)}
	<EmptyState size="sm" titleText={text} />
{/snippet}

<SidePanel
	bind:open
	includeOverlay
	size="xl"
	titleText={torrent ? torrent.title || torrent.name : m.action_details()}
	subtitleText={torrent ? (torrent.title ? torrent.name : torrent.infoHash) : undefined}
	closeIconDescription={m.dialog_close()}
>
	{#if torrent}
		{@const properties = info?.current?.properties}
		<Tabs bind:selected>
			<Tab label={m.detail_general()} />
			<Tab label={m.detail_trackers()} />
			<Tab label={m.detail_files()} />
			<Tab label={m.detail_peers()} />
			<svelte:fragment slot="content">
				<TabContent>
					<Stack gap={7}>
						<section>
							<div class="heading">
								<h3>{m.detail_metadata()}</h3>
								<Button kind="tertiary" size="small" icon={Edit} onclick={onedit}>{m.edit()}</Button>
							</div>
							<DescriptionList layout="horizontal" gap={3}>
								{@render item(m.metadata_title_field(), torrent.title)}
								{@render item(m.metadata_category(), categoryName ?? '')}
								{#each Object.entries(torrent.attributes) as [name, value] (name)}
									{@render item(name, value)}
								{/each}
							</DescriptionList>
						</section>
						<section>
							<h3>{m.detail_transfer()}</h3>
							<div class="transfer">
								<Tag type={stateTag(torrent.state)} size="sm">{stateLabel(torrent.state)}</Tag>
								<ProgressBar
									value={torrent.progress * 100}
									size="sm"
									labelText={m.column_progress()}
									hideLabel
								/>
								<span class="figure">{formatPercent(torrent.progress)}</span>
							</div>
							<DescriptionList layout="horizontal" gap={3}>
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
							</DescriptionList>
						</section>
						<section>
							<h3>{m.detail_torrent()}</h3>
							<DescriptionList layout="horizontal" gap={3}>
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
							</DescriptionList>
							{@render waiting(info)}
						</section>
					</Stack>
				</TabContent>

				<TabContent>
					<Stack gap={5}>
						{@render waiting(info)}
						<!-- A hidden tab stays mounted: its table is rendered only while it shows. -->
						{#if tab === 'trackers' && info?.current}
							{#if info.current.trackers.length === 0}
								{@render none(m.trackers_none())}
							{:else}
								<div class="table-scroller">
									<table class="bx--data-table bx--data-table--short">
										<thead>
											<tr>
												<th><div class="bx--table-header-label">{m.tracker_url()}</div></th>
												<th><div class="bx--table-header-label">{m.column_status()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.tracker_tier()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.column_seeds()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.column_peers()}</div></th>
												<th class="numeric">
													<div class="bx--table-header-label">{m.tracker_downloaded()}</div>
												</th>
												<th><div class="bx--table-header-label">{m.tracker_message()}</div></th>
											</tr>
										</thead>
										<tbody>
											{#each info.current.trackers as tracker (tracker.url)}
												<tr>
													<td class="long">{tracker.url}</td>
													<td>{(TRACKER_STATUS[tracker.status] ?? m.state_unknown)()}</td>
													<td class="numeric">{count(tracker.tier)}</td>
													<td class="numeric">{count(tracker.seeds)}</td>
													<td class="numeric">{count(tracker.leechers)}</td>
													<td class="numeric">{count(tracker.downloaded)}</td>
													<td class="long">{tracker.message}</td>
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
							{/if}
						{/if}
					</Stack>
				</TabContent>

				<TabContent>
					<Stack gap={5}>
						{@render waiting(info)}
						{#if tab === 'files' && info?.current}
							{@const files = info.current.files}
							{#if files.length === 0}
								{@render none(m.files_none())}
							{:else}
								<div class="table-scroller">
									<table class="bx--data-table bx--data-table--short">
										<thead>
											<tr>
												<th><div class="bx--table-header-label">{m.column_name()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.column_size()}</div></th>
												<th><div class="bx--table-header-label">{m.column_progress()}</div></th>
												<th><div class="bx--table-header-label">{m.files_priority()}</div></th>
											</tr>
										</thead>
										<tbody>
											{#each files.slice(0, filesShown) as file (file.index)}
												<tr>
													<td class="long">{file.name}</td>
													<td class="numeric">{formatBytes(file.size)}</td>
													<td>
														<div class="file-progress">
															<ProgressBar
																value={file.progress * 100}
																size="sm"
																labelText={m.column_progress()}
																hideLabel
															/>
															<span class="figure">{formatPercent(file.progress)}</span>
														</div>
													</td>
													<td>
														{#if can.manage}
															<Select
																size="sm"
																labelText={m.files_priority()}
																hideLabel
																disabled={offline}
																selected={file.priority}
																on:update={(event) =>
																	void setPriority(file.index, event.detail as FilePriorityName)}
															>
																{#each priorities as priority (priority.value)}
																	<SelectItem value={priority.value} text={priority.label} />
																{/each}
															</Select>
														{:else}
															{priorities.find((priority) => priority.value === file.priority)?.label}
														{/if}
													</td>
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
								{#if files.length > filesShown}
									<div>
										<Button kind="tertiary" size="small" onclick={() => (filesShown += FILES_STEP)}>
											{m.files_more({ count: files.length - filesShown })}
										</Button>
									</div>
								{/if}
							{/if}
						{/if}
					</Stack>
				</TabContent>

				<TabContent>
					<Stack gap={5}>
						{@render waiting(peerList)}
						{#if peerList?.current}
							{#if peerList.current.length === 0}
								{@render none(m.peers_none())}
							{:else}
								<div class="table-scroller">
									<table class="bx--data-table bx--data-table--short">
										<thead>
											<tr>
												<th><div class="bx--table-header-label">{m.peer_address()}</div></th>
												<th><div class="bx--table-header-label">{m.peer_client()}</div></th>
												<th><div class="bx--table-header-label">{m.peer_country()}</div></th>
												<th><div class="bx--table-header-label">{m.peer_connection()}</div></th>
												<th><div class="bx--table-header-label">{m.peer_flags()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.column_progress()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.column_down()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.column_up()}</div></th>
												<th class="numeric">
													<div class="bx--table-header-label">{m.detail_downloaded()}</div>
												</th>
												<th class="numeric"><div class="bx--table-header-label">{m.detail_uploaded()}</div></th>
												<th class="numeric"><div class="bx--table-header-label">{m.peer_relevance()}</div></th>
											</tr>
										</thead>
										<tbody>
											{#each peerList.current as peer (peer.address)}
												<tr>
													<td>{peer.address}</td>
													<td class="long">{peer.client}</td>
													<td>{peer.countryCode.toUpperCase()}</td>
													<td>{peer.connection}</td>
													<td>{peer.flags}</td>
													<td class="numeric">{formatPercent(peer.progress)}</td>
													<td class="numeric">{formatSpeed(peer.downloadSpeed)}</td>
													<td class="numeric">{formatSpeed(peer.uploadSpeed)}</td>
													<td class="numeric">{formatBytes(peer.downloaded)}</td>
													<td class="numeric">{formatBytes(peer.uploaded)}</td>
													<td class="numeric">{formatPercent(peer.relevance)}</td>
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
							{/if}
						{/if}
					</Stack>
				</TabContent>
			</svelte:fragment>
		</Tabs>
	{/if}
</SidePanel>

<style>
	section {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-05);
	}

	h3 {
		font-size: var(--cds-heading-compact-02-font-size);
		font-weight: var(--cds-heading-compact-02-font-weight);
		line-height: var(--cds-heading-compact-02-line-height);
	}

	.heading {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.value {
		overflow-wrap: anywhere;
	}

	.transfer,
	.file-progress {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-04);
	}

	.transfer > :global(.bx--progress-bar) {
		flex: 1;
	}

	.file-progress > :global(.bx--progress-bar) {
		width: 5rem;
	}

	.figure {
		font-size: var(--cds-helper-text-01-font-size);
		font-variant-numeric: tabular-nums;
	}

	/* Positioned, as every scroller: it holds what Carbon hides in its rows. */
	.table-scroller {
		position: relative;
		overflow-x: auto;
	}

	.table-scroller th.numeric .bx--table-header-label,
	.table-scroller td.numeric {
		text-align: end;
		font-variant-numeric: tabular-nums;
	}

	.table-scroller td {
		white-space: nowrap;
	}

	.table-scroller td.long {
		max-width: 18rem;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
