import type { RemoteQuery } from '$app/server';
import { untrack } from 'svelte';

/**
 * Keep `query` fresh: fetch it again every `interval` ms while the tab is
 * visible, and now when it holds a result from an earlier use. For an
 * `$effect`, which stops the polling with the function returned.
 */
export function poll<T>(query: RemoteQuery<T> | null, interval: number): (() => void) | undefined {
	if (query === null) return;
	// Untracked: the first result arriving must not start the effect over.
	if (untrack(() => query.ready)) void query.refresh();
	const timer = setInterval(() => {
		// Not while a call is out: a slow answer must not queue more calls.
		if (!document.hidden && !query.loading) void query.refresh();
	}, interval);
	return () => clearInterval(timer);
}
