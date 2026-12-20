import { FileServiceDefinition } from 'app-protobuf/home_agent/api/file';
import { fileName } from '#lib/files.js';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

/**
 * Download a file the agent may reach, by its absolute path; a file under
 * /session needs `?session=<id>`. Always an attachment of no particular
 * type: the agent and the web write these files, so the browser never
 * renders one.
 */
export const GET: RequestHandler = async ({ params, url, locals }) => {
	const path = `/${params.path}`;
	const { data } = await required(
		locals.grpc
			.api(FileServiceDefinition)
			.readFile({ sessionId: url.searchParams.get('session') ?? undefined, path })
	);
	return new Response(data.slice(), {
		headers: {
			'content-type': 'application/octet-stream',
			'content-disposition': `attachment; filename*=UTF-8''${encodeURIComponent(fileName(path))}`,
			'cache-control': 'private, no-store'
		}
	});
};
