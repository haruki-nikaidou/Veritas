import { getLocale } from '#lib/paraglide/runtime.js';

/** `amount` minor units of `currency`, formatted for the reader's locale. */
export function formatAmount(amount: number, currency: string, exponent: number): string {
	return new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency,
		minimumFractionDigits: exponent,
		maximumFractionDigits: exponent
	}).format(amount / 10 ** exponent);
}

/** `amount` minor units as a plain decimal, as an amount field shows it: `-12.34`. */
export function decimalOf(amount: number, exponent: number): string {
	const sign = amount < 0 ? '-' : '';
	const digits = String(Math.abs(amount)).padStart(exponent + 1, '0');
	if (exponent === 0) return sign + digits;
	return `${sign}${digits.slice(0, -exponent)}.${digits.slice(-exponent)}`;
}

/**
 * An entered amount as integer minor units: spaces and `,` are ignored, at
 * most `exponent` decimals. `null` when malformed or, unless `signed`, not
 * above zero.
 */
export function parseAmount(text: string, exponent: number, signed = false): number | null {
	const cleaned = text.replace(/[\s,]/g, '');
	const pattern = new RegExp(`^(-)?(\\d{1,13})(?:\\.(\\d{0,${exponent}}))?$`);
	const match = pattern.exec(cleaned);
	if (match === null || (match[1] !== undefined && !signed)) return null;
	const fraction = (match[3] ?? '').padEnd(exponent, '0');
	const magnitude = Number(match[2]) * 10 ** exponent + Number(fraction || '0');
	const amount = match[1] === undefined ? magnitude : -magnitude;
	if (!signed && amount <= 0) return null;
	return amount;
}
