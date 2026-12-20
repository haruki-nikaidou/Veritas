import { error, json } from '@sveltejs/kit';
import { FileServiceDefinition } from 'app-protobuf/home_agent/api/file';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import { MAX_FILE_BYTES } from '#lib/files.js';
import type { RequestHandler } from './$types';

/**
 * Attach a file to the session: the multipart field `file`, stored as
 * /session/uploads/<its name made safe>, replacing one of that name.
 */
export const POST: RequestHandler = async ({ params, request, locals }) => {
	const data = await request.formData();
	const file = data.get('file');
	if (!(file instanceof File)) error(400, m.error_invalid());
	if (file.size > MAX_FILE_BYTES) error(413, m.file_too_large());
	const entry = await required(
		locals.grpc.api(FileServiceDefinition).uploadFile({
			sessionId: params.id,
			filename: file.name,
			data: new Uint8Array(await file.arrayBuffer())
		})
	);
	return json({ path: entry.path, size: Number(entry.sizeBytes) });
};
