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

/** Whether a form's checkbox or switch (bound `as('checkbox')`) was on. */
export function checked<T extends object>(data: T, name: keyof T & string): boolean {
	return data[name] === true;
}

/** A form's whole-number field (bound `as('number')`) from 0 to `max`; the form is refused otherwise. */
export function count<T extends object>(data: T, name: keyof T & string, max: number): number {
	const value: unknown = data[name];
	const number = typeof value === 'string' && value.trim() !== '' ? Number(value) : value;
	if (typeof number !== 'number' || !Number.isInteger(number) || number < 0 || number > max) {
		refuse({ error: 'invalid' });
	}
	return number;
}

/** A form's optional whole-number field: `undefined` when empty, else as {@link count}. */
export function optionalCount<T extends object>(data: T, name: keyof T & string, max: number): number | undefined {
	const value: unknown = data[name];
	if (value === undefined || value === null || value === '') return undefined;
	return count(data, name, max);
}

/** A file of a submitted form: Kit's remote forms hand it over as a `Blob` with a name, not a `File`. */
export type FormFile = Blob & { name: string };

/** Whether `value` is a submitted file. */
function isFormFile(value: unknown): value is FormFile {
	return value instanceof Blob && 'name' in value && typeof value.name === 'string';
}

/** A form's file field (bound `as('file')`); `null` when no file was chosen. */
export function fileOf<T extends object>(data: T, name: keyof T & string): FormFile | null {
	const value: unknown = data[name];
	return isFormFile(value) && value.size > 0 ? value : null;
}

/** Refuse the submitted form with the sentence for `e`, shown by its page. */
export function refuse(e: FormError): never {
	invalid(formErrorMessage(e));
}
