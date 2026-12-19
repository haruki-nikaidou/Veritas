/**
 * Remote forms (`form` from `$app/server`), on the web server's side. A form
 * takes `'unchecked'` input, read through these helpers; a refusal is the
 * form's issue, which its page shows.
 */
import { invalid } from '@sveltejs/kit';
import { formErrorMessage, type FormError } from '#lib/form-error.js';

/** A text field of a submitted form; `''` when it is missing. */
export function field<T extends object>(data: T, name: keyof T & string): string {
	const value: unknown = data[name];
	return typeof value === 'string' ? value : '';
}

/** A form's field of several values (bound `as('checkbox', value)`, `'select multiple'` or indexed); `[]` when none. */
export function values<T extends object>(data: T, name: keyof T & string): string[] {
	const value: unknown = data[name];
	return Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [];
}

/** Whether a form's checkbox or switch (bound `as('checkbox')`) was on. */
export function checked<T extends object>(data: T, name: keyof T & string): boolean {
	return data[name] === true;
}

/** The entries of a comma-separated field, trimmed; empty ones are dropped. */
export function listOf(value: string): string[] {
	return value
		.split(',')
		.map((entry) => entry.trim())
		.filter((entry) => entry !== '');
}

/**
 * A speed limit field, entered in KiB/s, as bytes/s: 0 (unlimited) when
 * empty, `null` when not a number.
 */
export function limitOf<T extends object>(data: T, name: keyof T & string): bigint | null {
	const text = field(data, name).trim();
	if (text === '') return 0n;
	const kib = Number(text);
	return Number.isFinite(kib) && kib >= 0 ? BigInt(Math.round(kib * 1024)) : null;
}

/** Refuse the submitted form with the sentence for `e`, shown by its page. */
export function refuse(e: FormError): never {
	invalid(formErrorMessage(e));
}
