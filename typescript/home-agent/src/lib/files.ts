import { resolve } from '$app/paths';

/** The largest file a member uploads: 8 MiB. */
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

/** The folder a path is in; empty for /session or /home, which are in none. */
export function parentPath(path: string): string {
	return path.slice(0, path.lastIndexOf('/'));
}
