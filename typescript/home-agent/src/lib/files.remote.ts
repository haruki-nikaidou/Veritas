import { error } from '@sveltejs/kit';
import { command, getRequestEvent, query } from '$app/server';
import { FileServiceDefinition } from 'app-protobuf/home_agent/api/file';
import { parentPath } from '#lib/files.js';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import { fileView } from '#lib/server/views.js';

const fileService = () => getRequestEvent().locals.grpc.api(FileServiceDefinition);

/**
 * What folder `path` holds directly: the paths of its folders, and its
 * files. `path` is /session (the files of session `sessionId`), /home (the
 * member's lasting ones) or a folder under one of them.
 */
export const folderContents = query('unchecked', async ({ sessionId, path }: { sessionId: string; path: string }) => {
	if (typeof sessionId !== 'string' || typeof path !== 'string') error(400, m.error_invalid());
	const listed = await required(fileService().listFiles({ sessionId, path }));
	return { folders: listed.directories, files: listed.files.map(fileView) };
});

/** Delete the file at `path`, then list the folders it was under again. */
export const deleteFile = command('unchecked', async ({ sessionId, path }: { sessionId: string; path: string }) => {
	if (typeof sessionId !== 'string' || typeof path !== 'string') error(400, m.error_invalid());
	await required(fileService().deleteFile({ sessionId, path }));
	// A folder is there only while a file is under it: its last file takes it along.
	for (let folder = parentPath(path); folder !== ''; folder = parentPath(folder)) {
		void folderContents({ sessionId, path: folder }).refresh();
	}
});
