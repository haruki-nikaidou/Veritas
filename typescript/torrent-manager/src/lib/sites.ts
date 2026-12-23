/** The private sites (trackers, and their subtitles) as the pages show them. */

export interface SiteView {
	id: string;
	name: string;
	/** Whether the family's account is set there. */
	configured: boolean;
	offersSubtitles: boolean;
}

/** One page of what a search found. */
export interface Found<T> {
	items: T[];
	/** The first page is 0. */
	lastPage: number;
}

/** A torrent as its site lists it. Times are text in the time zone of the site's account. */
export interface SiteTorrentView {
	id: string;
	title: string;
	/** Empty: none. */
	subtitle: string;
	category: string;
	/** What its traffic counts for, e.g. `2X Free`; empty: all of it. */
	promotion: string;
	/** Empty: unknown. */
	promotionEndsAt: string;
	uploadedAt: string;
	sizeBytes: number;
	/** What downloading it adds to the account's downloaded amount. */
	countedBytes: number;
	seeders: number;
	leechers: number;
	snatched: number;
}

export interface SiteSubtitleView {
	id: string;
	title: string;
	language: string;
	uploadedAt: string;
	sizeBytes: number;
	/** How often it was downloaded. */
	hits: number;
	/** Empty: unknown. */
	uploader: string;
}

/** What a download does to the site's account. */
export interface DownloadPreviewView {
	uploadedBytes: number;
	downloadedBytes: number;
	/** `null`: nothing was downloaded yet. */
	ratio: number | null;
	ratioAfter: number | null;
	/** The mark (1, 3 or 5) the download takes the ratio below; `null`: none. */
	fallsBelow: number | null;
	/** What U2 advises; `null` when the download does not count, or on another site. */
	u2: {
		/** What the account has, as a decimal. */
		ucoin: string;
		/** The UCoin making the torrent free for a day costs, estimated; `null`: U2 offers no magic for it. */
		freeDayCost: number | null;
		magicUrl: string;
	} | null;
}

/** What a site answered, or why it could not be asked. */
export type Asked<T> = { value: T; unavailable: null } | { value: null; unavailable: string };
