/** How the pages show sizes, speeds, durations and times. */
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';
import { UNKNOWN_ETA } from '#lib/torrents.js';

const UNITS = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB'];

/** `bytes` in IEC units, with one decimal from KiB up. */
export function formatBytes(bytes: number): string {
	let value = Math.max(0, bytes);
	let unit = 0;
	while (value >= 1024 && unit < UNITS.length - 1) {
		value /= 1024;
		unit += 1;
	}
	return `${unit === 0 ? value : value.toFixed(1)} ${UNITS[unit]}`;
}

/** A speed in bytes/s; `—` when nothing moves. */
export function formatSpeed(bytesPerSecond: number): string {
	return bytesPerSecond > 0 ? `${formatBytes(bytesPerSecond)}/s` : '—';
}

/** A speed limit in bytes/s; `∞` when there is none (0 or less). */
export function formatLimit(bytesPerSecond: number): string {
	return bytesPerSecond > 0 ? `${formatBytes(bytesPerSecond)}/s` : '∞';
}

/** A duration in its two largest units. */
export function formatDuration(totalSeconds: number): string {
	const all = Math.max(0, Math.floor(totalSeconds));
	const days = Math.floor(all / 86400);
	const hours = Math.floor((all % 86400) / 3600);
	const minutes = Math.floor((all % 3600) / 60);
	const seconds = all % 60;
	if (days > 0) return m.duration_days({ days, hours });
	if (hours > 0) return m.duration_hours({ hours, minutes });
	if (minutes > 0) return m.duration_minutes({ minutes, seconds });
	return m.duration_seconds({ seconds });
}

/** The time left; `∞` when qBittorrent does not know (8640000 and up). */
export function formatEta(seconds: number): string {
	return seconds < 0 || seconds >= UNKNOWN_ETA ? '∞' : formatDuration(seconds);
}

/** A share ratio; `∞` for qBittorrent's -1 (nothing downloaded). */
export function formatRatio(ratio: number): string {
	return ratio < 0 || !Number.isFinite(ratio) ? '∞' : ratio.toFixed(2);
}

/** A fraction 0..1 as a percentage, rounded down: 100% only when complete. */
export function formatPercent(fraction: number): string {
	return `${(Math.floor(Math.min(1, Math.max(0, fraction)) * 1000) / 10).toFixed(1)}%`;
}

/** A time in Unix seconds, in the reader's time zone; `—` when unset (0 or less). */
export function formatUnix(seconds: number): string {
	if (seconds <= 0) return '—';
	return new Date(seconds * 1000).toLocaleString(getLocale(), { dateStyle: 'medium', timeStyle: 'short' });
}
