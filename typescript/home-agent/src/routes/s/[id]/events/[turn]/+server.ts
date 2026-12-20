import { TurnEvent, TurnServiceDefinition } from 'app-protobuf/home_agent/api/turn';
import { ClientError, httpStatus } from 'grpc-client';
import type { RequestHandler } from './$types';

/** Where a reconnecting `EventSource` resumes: the last event it saw, as `id`. */
function startIndex(value: string | null): number {
	const index = Number(value ?? 0);
	return Number.isSafeInteger(index) && index >= 0 ? index : 0;
}

/**
 * The turn's events as server-sent events, from `Last-Event-ID` (a
 * reconnection) or `?from=` on. Each event is a `TurnEvent` as JSON with its
 * index as `id`; `end` follows the last, `failed` (with the HTTP status) a
 * refusal. The stream then closes.
 */
export const GET: RequestHandler = ({ params, request, url, locals }) => {
	const from = startIndex(request.headers.get('last-event-id') ?? url.searchParams.get('from'));
	const events = locals.grpc
		.api(TurnServiceDefinition)
		.subscribeTurn(
			{ sessionId: params.id, turnId: params.turn, fromIndex: BigInt(from) },
			{ signal: request.signal }
		);
	const encoder = new TextEncoder();

	const body = new ReadableStream<Uint8Array>({
		async start(controller) {
			const send = (chunk: string) => controller.enqueue(encoder.encode(chunk));
			let index = from;
			try {
				for await (const event of events) {
					index += 1;
					send(`id: ${index}\ndata: ${JSON.stringify(TurnEvent.toJSON(event))}\n\n`);
				}
				send('event: end\ndata: {}\n\n');
			} catch (e) {
				// The browser went away: nobody reads the stream any more.
				if (request.signal.aborted) return;
				const status = e instanceof ClientError ? httpStatus(e.code) : 500;
				send(`event: failed\ndata: ${JSON.stringify({ status })}\n\n`);
			}
			controller.close();
		}
	});

	return new Response(body, {
		headers: { 'content-type': 'text/event-stream', 'cache-control': 'no-store' }
	});
};
