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

/** A form's optional text field: `undefined` when empty. */
export function optional<T extends object>(data: T, name: keyof T & string): string | undefined {
	return field(data, name).trim() || undefined;
}

/** A form's field of several values (bound `as('checkbox', value)`); `[]` when none. */
export function values<T extends object>(data: T, name: keyof T & string): string[] {
	const value: unknown = data[name];
	return Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [];
}

/** Whether a form's checkbox or switch (bound `as('checkbox')`) was on. */
export function checked<T extends object>(data: T, name: keyof T & string): boolean {
	return data[name] === true;
}

/** Refuse the submitted form with the sentence for `e`, shown by its page. */
export function refuse(e: FormError): never {
	invalid(formErrorMessage(e));
}

/** Refuse a form with a value no call was made for; `detail` says what is wrong with it. */
export function badValue(detail?: string): never {
	refuse(detail === undefined ? { error: 'invalid' } : { error: 'invalid', detail });
}
