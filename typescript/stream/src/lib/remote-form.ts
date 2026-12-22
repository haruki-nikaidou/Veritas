import type { RemoteFormIssue } from '$app/server';

/** What a remote form's `enhance` callback is handed. */
interface Submission {
	readonly element: HTMLFormElement;
	submit(): Promise<boolean>;
}

/**
 * A remote form (`form` from `$app/server`), or one instance of it
 * (`form.for(key)`), as the components posting it take it.
 */
export interface FormInstance<Output = unknown> {
	readonly result: Output | undefined;
	readonly pending: number;
	readonly fields: {
		allIssues(): RemoteFormIssue[] | undefined;
		/** Replace what the fields hold; `{}` puts each back to the value it was bound with once the form mounts anew. */
		set(input: object): unknown;
	};
	enhance(callback: (submission: Submission) => Promise<void> | void): {
		method: 'POST';
		action: string;
		[attachment: symbol]: (node: HTMLFormElement) => void;
	};
}

/**
 * Submit a page's own form without clearing it (`form.enhance(keepValues)`):
 * its fields then show what was saved, or what was refused.
 */
export async function keepValues({ submit }: Submission): Promise<void> {
	await submit();
}
