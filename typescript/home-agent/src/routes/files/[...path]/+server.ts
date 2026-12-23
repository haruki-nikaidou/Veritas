import { FileServiceDefinition } from 'app-protobuf/home_agent/api/file';
import { fileName } from '#lib/files.js';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

/**
 * Download a file the agent may reach, by its absolute path, streamed as it
 * arrives, so of any size; a file under /session needs `?session=<id>`.
 * Always an attachment of no particular type: the agent and the web write
 * these files, so the browser never renders one.
 */
export const GET: RequestHandler = async ({ params, request, url, locals }) => {
	const path = `/${params.path}`;
	const parts = locals.grpc
		.api(FileServiceDefinition)
		.downloadFile(
			{ sessionId: url.searchParams.get('session') ?? undefined, path },
			{ signal: request.signal }
		)
		[Symbol.asyncIterator]();
	// A refusal comes before the first part, while its status can still be sent.
	let next = await required(parts.next());

	const body = new ReadableStream<Uint8Array>({
		async pull(controller) {
			if (next.done) {
				controller.close();
				return;
			}
			controller.enqueue(next.value.data);
			next = await parts.next();
		},
		async cancel() {
			await parts.return?.();
		}
	});
	return new Response(body, {
		headers: {
			'content-type': 'application/octet-stream',
			'content-disposition': `attachment; filename*=UTF-8''${encodeURIComponent(fileName(path))}`,
			'cache-control': 'private, no-store'
		}
	});
};
