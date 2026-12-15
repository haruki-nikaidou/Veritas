/** The `app.torrent.api` messages as the plain data of `#lib/torrents.js`. */
import {
	FilePriority,
	TorrentState,
	type Peer,
	type TorrentDetail,
	type TransferInfo
} from 'app-protobuf/torrent/api/common';
import type { ListTorrentsResponse, TorrentItem } from 'app-protobuf/torrent/api/torrent';
import type {
	DetailView,
	FilePriorityName,
	Overview,
	PeerView,
	TorrentStateName,
	TorrentView,
	TransferView
} from '#lib/torrents.js';

/** A state this build does not know (a newer app-server) reads as qBittorrent's `unknown`. */
function stateName(state: TorrentState): TorrentStateName {
	const name = TorrentState[state] as keyof typeof TorrentState | undefined;
	return name === undefined || name === 'UNRECOGNIZED' ? 'UNSPECIFIED' : name;
}

function priorityName(priority: FilePriority): FilePriorityName {
	const name = FilePriority[priority] as keyof typeof FilePriority | undefined;
	return name === undefined || name === 'UNRECOGNIZED' ? 'NORMAL' : name;
}

function torrentView({ torrent, metadata }: TorrentItem): TorrentView[] {
	if (torrent === undefined) return [];
	return [
		{
			...torrent,
			state: stateName(torrent.state),
			size: Number(torrent.size),
			totalSize: Number(torrent.totalSize),
			downloaded: Number(torrent.downloaded),
			uploaded: Number(torrent.uploaded),
			amountLeft: Number(torrent.amountLeft),
			downloadSpeed: Number(torrent.downloadSpeed),
			uploadSpeed: Number(torrent.uploadSpeed),
			etaSeconds: Number(torrent.etaSeconds),
			addedAt: Number(torrent.addedAt),
			completedAt: Number(torrent.completedAt),
			lastActivityAt: Number(torrent.lastActivityAt),
			downloadLimit: Number(torrent.downloadLimit),
			uploadLimit: Number(torrent.uploadLimit),
			title: metadata?.title ?? '',
			categoryId: metadata?.categoryId ?? null,
			attributes: metadata?.attributes ?? {}
		}
	];
}

function transferView(transfer: TransferInfo | undefined): TransferView {
	return {
		downloadSpeed: Number(transfer?.downloadSpeed ?? 0),
		uploadSpeed: Number(transfer?.uploadSpeed ?? 0),
		downloadLimit: Number(transfer?.downloadLimit ?? 0),
		uploadLimit: Number(transfer?.uploadLimit ?? 0),
		altSpeedEnabled: transfer?.altSpeedEnabled ?? false,
		freeSpace: Number(transfer?.freeSpace ?? 0)
	};
}

export function overviewOf(response: ListTorrentsResponse): Overview {
	return {
		agent: {
			connected: response.agent?.connected ?? false,
			qbittorrentReachable: response.agent?.qbittorrentReachable ?? false,
			agentVersion: response.agent?.agentVersion ?? '',
			qbittorrentVersion: response.agent?.qbittorrentVersion ?? ''
		},
		torrents: response.torrents.flatMap(torrentView),
		transfer: transferView(response.transfer),
		qbCategories: response.qbCategories.map(({ name, savePath }) => ({ name, savePath })),
		qbTags: response.qbTags
	};
}

export function detailOf(detail: TorrentDetail | undefined): DetailView {
	const properties = detail?.properties;
	return {
		properties:
			properties === undefined
				? null
				: {
						...properties,
						createdAt: Number(properties.createdAt),
						pieceSize: Number(properties.pieceSize),
						totalWasted: Number(properties.totalWasted),
						timeElapsedSeconds: Number(properties.timeElapsedSeconds),
						seedingTimeSeconds: Number(properties.seedingTimeSeconds),
						downloadSpeedAvg: Number(properties.downloadSpeedAvg),
						uploadSpeedAvg: Number(properties.uploadSpeedAvg),
						reannounceSeconds: Number(properties.reannounceSeconds)
					},
		trackers: (detail?.trackers ?? []).map((tracker) => ({ ...tracker })),
		files: (detail?.files ?? []).map((file) => ({
			...file,
			size: Number(file.size),
			priority: priorityName(file.priority)
		}))
	};
}

export function peerView(peer: Peer): PeerView {
	return {
		...peer,
		downloadSpeed: Number(peer.downloadSpeed),
		uploadSpeed: Number(peer.uploadSpeed),
		downloaded: Number(peer.downloaded),
		uploaded: Number(peer.uploaded)
	};
}
