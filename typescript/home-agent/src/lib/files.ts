import { resolve } from '$app/paths';

/** The largest file the agent's storage takes: 8 MiB. */
export const MAX_FILE_BYTES = 8 * 1024 * 1024;

/** Where a file the agent may reach is downloaded; `/session` paths need their session. */
export function downloadHref(path: string, sessionId: string): string {
	const href = resolve('/files/[...path]', { path: path.replace(/^\//, '') });
	return `${href}?${new URLSearchParams({ session: sessionId })}`;
}

/** A path's last segment: the file's name. */
export function fileName(path: string): string {
	return path.slice(path.lastIndexOf('/') + 1);
}
