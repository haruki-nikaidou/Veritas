/** The menus of the player's bar; at most one is open. */
export type PlayerMenu = 'chapters' | 'tracks' | 'speed';

/** What the player is doing, as its controls show it. Times are in seconds. */
export class PlayerState {
	playing = $state(false);
	/** Playing, but without anything to show yet. */
	waiting = $state(true);
	current = $state(0);
	duration = $state(0);
	/** Until where the video is loaded. */
	buffered = $state(0);
	/** From 0 to 1. */
	volume = $state(1);
	muted = $state(false);
	rate = $state(1);
	fullscreen = $state(false);
	/** The audio track playing, by its position. */
	audio = $state(0);
	/** The subtitle shown; `null` for none. */
	subtitle = $state<string | null>(null);

	/** Whether the member moved or pressed something within the last seconds. */
	active = $state(true);
	menu = $state<PlayerMenu | null>(null);
	/** Where the member drags the timeline to, before they let go. */
	scrub = $state<number | null>(null);

	/** The controls are away only while the video plays and the member does nothing. */
	readonly controlsVisible = $derived(this.active || !this.playing || this.menu !== null || this.scrub !== null);
}

/** What the controls make the player do. */
export interface PlayerActions {
	toggle(): void;
	/** Go to a time, in seconds. */
	seek(seconds: number): void;
	/** Go forward by some seconds, or back. */
	skip(delta: number): void;
	setVolume(volume: number): void;
	toggleMute(): void;
	setRate(rate: number): void;
	setAudio(position: number): void;
	setSubtitle(id: string | null): void;
	toggleFullscreen(): void;
}
