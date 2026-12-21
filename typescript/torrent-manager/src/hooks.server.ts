import { EDGE_SECRET, GRPC_API_URL, GRPC_EDGE_URL } from '$app/env/private';
import { error, redirect } from '@sveltejs/kit';
import type { Handle, ServerInit } from '@sveltejs/kit/hooks';
import { sequence } from '@sveltejs/kit/hooks';
import { SiteServiceDefinition, type SiteServiceClient } from 'app-protobuf/base/edge/site';
import { connect, type Backend } from 'grpc-client';
import { MODE_SCRIPT } from 'ui-carbon/mode-script';
import { getTextDirection } from '#lib/paraglide/runtime.js';
import { paraglideMiddleware } from '#lib/paraglide/server.js';
import { resolveSession } from '#lib/server/session.js';

let backend: Backend;
let site: SiteServiceClient;

export const init: ServerInit = () => {
	if (EDGE_SECRET === undefined) {
		throw new Error('EDGE_SECRET is not set: app-server refuses every edge call without it');
	}
	backend = connect({ apiUrl: GRPC_API_URL, edgeUrl: GRPC_EDGE_URL, edgeSecret: EDGE_SECRET });
	site = backend.as({}).edge(SiteServiceDefinition);
};

/**
 * Load the site's metadata and resolve the session cookie into `locals`.
 * Every page here is for a signed-in member: a signed-out visitor goes to
 * the dashboard's sign-in page, which returns to the page asked for
 * (app-server allows it when this origin is in `app_origins`). A request
 * that is not a page (a form post, a remote function) is refused instead.
 * The guard is for the visitor: every `api` call checks the session again.
 */
const handleSession: Handle = async ({ event, resolve }) => {
	const metadata = await site.getSiteMetadata({});
	event.locals.site = metadata;
	const { member, grpc } = await resolveSession(backend, event);
	if (member === null) {
		if (event.request.method === 'GET' && !event.isRemoteRequest) {
			redirect(303, `${metadata.webOrigin}/sign-in?return_to=${encodeURIComponent(event.url.href)}`, {
				external: [metadata.webOrigin]
			});
		}
		error(401);
	}
	event.locals.member = member;
	event.locals.grpc = grpc;
	return resolve(event);
};

/**
 * Headers for every response SvelteKit renders. The content security policy
 * is `csp` in vite.config.ts, where SvelteKit can add its script nonce.
 */
const handleSecurityHeaders: Handle = async ({ event, resolve }) => {
	const response = await resolve(event);
	response.headers.set('x-content-type-options', 'nosniff');
	response.headers.set('x-frame-options', 'DENY');
	// Not `no-referrer`: browsers then send `Origin: null` with same-origin
	// form posts, and SvelteKit's CSRF check rejects them.
	response.headers.set('referrer-policy', 'same-origin');
	response.headers.set('cross-origin-opener-policy', 'same-origin');
	if (event.url.protocol === 'https:') {
		response.headers.set('strict-transport-security', 'max-age=63072000');
	}
	return response;
};

const handleParaglide: Handle = ({ event, resolve }) => paraglideMiddleware(event.request, ({ request, locale }) => {
	return resolve({ ...event, request }, {
		transformPageChunk: ({ html }) =>
			html
				.replace('%paraglide.lang%', locale)
				.replace('%paraglide.dir%', getTextDirection(locale))
				.replace('%ui-carbon.mode%', MODE_SCRIPT)
	});
});

export const handle: Handle = sequence(handleSecurityHeaders, handleSession, handleParaglide);
