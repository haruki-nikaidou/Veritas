/**
 * Sizes of stored files, on both sides. app-server counts bytes in
 * integers; forms enter GiB.
 */
import { getLocale } from '#lib/paraglide/runtime.js';

const UNITS = ['B', 'KiB', 'MiB', 'GiB', 'TiB'] as const;
const GIB = 2n ** 30n;
const MAX_BYTES = 2n ** 63n - 1n;

/** `bytes` for the reader, in the largest binary unit not above it (`1.5 GiB`). */
export function formatBytes(bytes: bigint): string {
	let unit = 0;
	while (unit < UNITS.length - 1 && bytes >= 1024n ** BigInt(unit + 1)) unit += 1;
	const scaled = Number(bytes) / 1024 ** unit;
	return `${new Intl.NumberFormat(getLocale(), { maximumFractionDigits: 1 }).format(scaled)} ${UNITS[unit]}`;
}

/** A form's GiB value in bytes; `null` when it is not a plain decimal of up to three places, or too large. */
export function gibInputToBytes(text: string): bigint | null {
	const match = /^(\d+)(?:\.(\d{1,3}))?$/.exec(text.trim());
	if (match === null) return null;
	const milli = BigInt(match[1]) * 1000n + BigInt((match[2] ?? '').padEnd(3, '0'));
	const bytes = (milli * GIB) / 1000n;
	return bytes > MAX_BYTES ? null : bytes;
}

/** `bytes` as a form's GiB value: a plain decimal of up to three places, without grouping. */
export function bytesToGibInput(bytes: bigint): string {
	const milli = (bytes * 1000n + GIB / 2n) / GIB;
	const whole = milli / 1000n;
	const fraction = (milli % 1000n).toString().padStart(3, '0').replace(/0+$/, '');
	return fraction === '' ? whole.toString() : `${whole}.${fraction}`;
}

/** The share of `limitBytes` used, in percent, at most 100; a zero limit is used up. */
export function percentUsed(usedBytes: string, limitBytes: string): number {
	const limit = Number(limitBytes);
	return limit === 0 ? 100 : Math.min(100, (Number(usedBytes) / limit) * 100);
}
