/**
 * Amounts of money and tokens, on both sides. app-server counts money in
 * integers: micro-USD (1e-6 USD) for budgets and prices, nano-USD (1e-9
 * USD) for what was spent; forms enter plain USD.
 */
import { getLocale } from '#lib/paraglide/runtime.js';

const MICRO_PER_USD = 1_000_000n;

/** `nanoUsd` for the reader, to the cent. */
export function formatUsd(nanoUsd: bigint): string {
	return new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'USD', maximumFractionDigits: 2 }).format(
		Number(nanoUsd) / 1e9
	);
}

/** A price in micro-USD for the reader, to the micro-dollar: prices are often below a cent. */
export function formatPrice(microUsd: bigint): string {
	return new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'USD', maximumFractionDigits: 6 }).format(
		Number(microUsd) / 1e6
	);
}

/** `micro` as a form's USD value: a plain decimal of up to six places, without grouping. */
export function microToUsdInput(micro: bigint): string {
	const whole = micro / MICRO_PER_USD;
	const fraction = (micro % MICRO_PER_USD).toString().padStart(6, '0').replace(/0+$/, '');
	return fraction === '' ? whole.toString() : `${whole}.${fraction}`;
}

/** A form's USD value in micro-USD; `null` when it is not a plain decimal of up to six places. */
export function usdInputToMicro(text: string): bigint | null {
	const match = /^(\d+)(?:\.(\d{1,6}))?$/.exec(text.trim());
	if (match === null) return null;
	return BigInt(match[1]) * MICRO_PER_USD + BigInt((match[2] ?? '').padEnd(6, '0'));
}

/** A count of tokens for the reader, shortened (`12K`). */
export function formatTokens(count: bigint): string {
	return new Intl.NumberFormat(getLocale(), { notation: 'compact' }).format(count);
}
