/**
 * Passkey ceremonies in the browser. app-server answers WebAuthn options as
 * `{"publicKey": {...}}` JSON (`proto/auth/edge/passkey.proto`), and takes
 * the credential as `PublicKeyCredential.toJSON()` writes it. Each step is a
 * remote `command`, which may not redirect: it answers where to go instead.
 */
import { goto } from '$app/navigation';
import type { RemoteFormIssue } from '$app/server';

/**
 * Where a ceremony's step sends the browser instead of answering (a page
 * of this site, or another origin app-server allowed), or the sentence it
 * was refused with.
 */
export type PasskeyDetour = { location: string } | { refused: string };

/** Go to `location`, as a redirect of the step that answered it does. */
export async function follow(location: string): Promise<void> {
	const url = new URL(location, window.location.href);
	if (url.origin === window.location.origin) await goto(url, { invalidateAll: true });
	else window.location.assign(url);
}

/** Whether `e` is the visitor (or the browser) turning the ceremony down. */
function declined(e: unknown): boolean {
	return e instanceof DOMException && (e.name === 'AbortError' || e.name === 'NotAllowedError');
}

/**
 * Ask the browser for a passkey with the request options `optionsJson`;
 * the credential as JSON, or `null` when it was turned down or aborted.
 */
export async function getCredential(
	optionsJson: string,
	mediation: CredentialMediationRequirement | undefined,
	signal: AbortSignal
): Promise<string | null> {
	const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(JSON.parse(optionsJson).publicKey);
	try {
		const credential = await navigator.credentials.get({ publicKey, mediation, signal });
		return credential instanceof PublicKeyCredential ? JSON.stringify(credential.toJSON()) : null;
	} catch (e) {
		if (declined(e)) return null;
		throw e;
	}
}

/** Create a passkey with the creation options `optionsJson`, as {@link getCredential}. */
export async function createCredential(optionsJson: string): Promise<string | null> {
	const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(JSON.parse(optionsJson).publicKey);
	try {
		const credential = await navigator.credentials.create({ publicKey });
		return credential instanceof PublicKeyCredential ? JSON.stringify(credential.toJSON()) : null;
	} catch (e) {
		if (declined(e)) return null;
		throw e;
	}
}

/** What a sign-in page's alert reads of one of its remote forms. */
interface AlertedForm {
	readonly element: HTMLFormElement | null;
	readonly fields: { allIssues(): RemoteFormIssue[] | undefined };
}

/**
 * What a sign-in page's alert shows: the passkey ceremony's failure
 * `ceremony`, else why the form `last` submitted was refused. Before one is
 * submitted on the page (a refused submission without JavaScript), the
 * issues of every form in `forms`.
 */
export function alertIssues(
	ceremony: string | null,
	forms: AlertedForm[],
	last: EventTarget | null
): RemoteFormIssue[] | undefined {
	if (ceremony !== null) return [{ message: ceremony, path: [] }];
	if (last === null) return forms.flatMap((form) => form.fields.allIssues() ?? []);
	return forms.find((form) => form.element === last)?.fields.allIssues();
}
