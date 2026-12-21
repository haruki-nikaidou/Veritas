import { untrack } from 'svelte';
import { toast } from 'ui-carbon/toast';
import type { RemoteFormIssue } from '$app/server';

/** What {@link toastForm} reads of a remote form (`form` from `$app/server`). */
interface Submitted<T> {
	readonly result: T | undefined;
	readonly fields: { allIssues(): RemoteFormIssue[] | undefined };
}

/** Whether the page has hydrated: components set up later than that are mounted by the app. */
let hydrated = false;

/**
 * Pop a toast for each submission of a remote form: `success(result)`
 * unless that is `null`, and, unless `failures` is false (the page shows
 * them itself), each sentence the form was refused with. Call it while the
 * component initialises. A form's result is a new object each time, so the
 * same result twice toasts twice. What the form holds when the component
 * mounts toasts only while the page hydrates (a submission without
 * JavaScript): a form keeps its last result across navigations, and coming
 * back to a page must not toast it again.
 */
export function toastForm<T extends object>(
	form: () => Submitted<T>,
	success: (result: T) => string | null,
	{ failures = true }: { failures?: boolean } = {}
) {
	const hydrating = !hydrated;
	/** Run `show` for what `read` returns, but not for what it held at mount unless hydrating. */
	function watch<V>(read: () => V | undefined, show: (value: V) => void) {
		let mounted = false;
		$effect(() => {
			const value = read();
			const stale = !mounted && !hydrating;
			mounted = true;
			hydrated = true;
			if (value === undefined || stale) return;
			untrack(() => show(value));
		});
	}
	watch(
		() => form().result,
		(result) => {
			const message = success(result);
			if (message !== null) toast.success(message);
		}
	);
	if (!failures) return;
	watch(
		() => form().fields.allIssues(),
		(issues) => {
			for (const issue of issues) toast.error(issue.message);
		}
	);
}
