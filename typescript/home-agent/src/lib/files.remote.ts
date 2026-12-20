import { error } from '@sveltejs/kit';
import { command, getRequestEvent, query } from '$app/server';
import { FileServiceDefinition } from 'app-protobuf/home_agent/api/file';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import { fileView } from '#lib/server/views.js';

const fileService = () => getRequestEvent().locals.grpc.api(FileServiceDefinition);

/** The files of session `sessionId` (/session) and the member's lasting ones (/home). */
export const sessionFiles = query('unchecked', async (sessionId: string) => {
	if (typeof sessionId !== 'string') error(400, m.error_invalid());
	const [session, home] = await Promise.all([
		required(fileService().listFiles({ sessionId, path: '/session' })),
		required(fileService().listFiles({ sessionId, path: '/home' }))
	]);
	return { session: session.files.map(fileView), home: home.files.map(fileView) };
});

/** Delete the file at `path`, then list the session's files again. */
export const deleteFile = command('unchecked', async ({ sessionId, path }: { sessionId: string; path: string }) => {
	if (typeof sessionId !== 'string' || typeof path !== 'string') error(400, m.error_invalid());
	await required(fileService().deleteFile({ sessionId, path }));
	void sessionFiles(sessionId).refresh();
});
