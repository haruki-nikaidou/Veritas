import { error, json } from '@sveltejs/kit';
import { IntakeServiceDefinition, type UploadVideoRequest } from 'app-protobuf/stream/api/intake';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import { MAX_UPLOAD_BYTES } from '#lib/stream.js';
import type { RequestHandler } from './$types';

/** The largest piece of the file one gRPC message carries. */
const PIECE_BYTES = 1024 * 1024;

/**
 * Upload a video as an episode's video: the request's body is the file,
 * streamed on to IntakeService's `UploadVideo` as it arrives. app-server
 * checks the permission and the size; this only spares it what it would
 * refuse anyway. Answers the submission's id.
 */
export const POST: RequestHandler = async ({ locals, params, request }) => {
	const length = Number(request.headers.get('content-length'));
	if (!request.headers.has('content-length') || !Number.isSafeInteger(length) || length <= 0) {
		error(411, m.error_length_required());
	}
	if (length > MAX_UPLOAD_BYTES) error(413, m.error_too_large());
	const body = request.body;
	if (body === null) error(411, m.error_length_required());

	async function* parts(stream: ReadableStream<Uint8Array>): AsyncGenerator<UploadVideoRequest> {
		yield { start: { episodeId: params.episode, sizeBytes: BigInt(length) } };
		for await (const chunk of stream) {
			for (let offset = 0; offset < chunk.byteLength; offset += PIECE_BYTES) {
				yield { data: chunk.subarray(offset, offset + PIECE_BYTES) };
			}
		}
	}

	const submission = await required(
		locals.grpc.api(IntakeServiceDefinition).uploadVideo(parts(body), { signal: request.signal })
	);
	return json({ id: submission.id });
};
