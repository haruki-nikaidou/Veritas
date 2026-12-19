import { form, getRequestEvent, query } from '$app/server';
import { redirect } from '@sveltejs/kit';
import { AuthorizationServiceDefinition, type NextStep } from 'app-protobuf/connection/edge/authorization';
import { LogoutServiceDefinition } from 'app-protobuf/connection/edge/logout';
import { Status } from 'grpc-client';
import { field } from '#lib/server/form.js';
import { continuePage, follow, requestArg, submittedRequest, waiting } from '#lib/server/oauth.js';
import { endSession, memberName } from '#lib/server/session.js';
import { statusOf } from '#lib/server/sign-in.js';

/**
 * The pages of an authorization or logout request an application made: each
 * query describes the request named by the page's `?request=`, and each
 * form answers it and goes where app-server says, which may be the
 * application's origin.
 */

const authorization = () => getRequestEvent().locals.grpc.edge(AuthorizationServiceDefinition);

/** What the application asks for, for the member to allow or deny; signed out, the request goes on to sign in. */
export const consentRequest = query('unchecked', async (arg: string) => {
	const request = requestArg(arg);
	const { locals } = getRequestEvent();
	if (locals.member === null) redirect(303, continuePage(request));
	const { applicationName, iconUrl, scopes } = await waiting(() =>
		authorization().describeAuthorization({ request })
	);
	return { applicationName, iconUrl: iconUrl ?? null, scopes, memberName: memberName(locals) };
});

/**
 * Give the member's answer (`answer` is `allow` or `deny`), and go where
 * app-server says; signed out meanwhile, sign in first.
 */
export const answerConsent = form('unchecked', async (data: { request: string; answer: string }) => {
	const request = submittedRequest(data);
	const approve = field(data, 'answer') === 'allow';
	let step: NextStep;
	try {
		step = await waiting(() => authorization().answerConsent({ request, approve }));
	} catch (e) {
		if (statusOf(e) === Status.UNAUTHENTICATED) redirect(303, continuePage(request));
		throw e;
	}
	follow(step.location);
});

/** The application the signed-in member may not use. */
export const deniedRequest = query('unchecked', async (arg: string) => {
	const request = requestArg(arg);
	const { applicationName } = await waiting(() => authorization().describeAuthorization({ request }));
	return { applicationName };
});

/**
 * Leave a request the member may not use (`answer`): `cancel` gives up, and
 * the application hears that access was denied; `switch` signs out, and
 * takes the same request up as someone else.
 */
export const leaveDenied = form('unchecked', async (data: { request: string; answer: string }) => {
	const request = submittedRequest(data);
	if (field(data, 'answer') === 'switch') {
		const { locals, cookies } = getRequestEvent();
		await endSession(locals, cookies);
		redirect(303, `/oauth/sign-in?request=${encodeURIComponent(request)}`);
	}
	const step = await waiting(() => authorization().cancelAuthorization({ request }));
	follow(step.location);
});

/** Who asks the member to sign out. */
export const logoutRequest = query('unchecked', async (arg: string) => {
	const request = requestArg(arg);
	const { applicationName, iconUrl } = await waiting(() =>
		getRequestEvent().locals.grpc.edge(LogoutServiceDefinition).describeLogout({ request })
	);
	return { applicationName: applicationName ?? null, iconUrl: iconUrl ?? null };
});

/**
 * Give the member's answer (`answer` is `confirm` or `decline`), and go
 * where app-server says. The session cookie stays: app-server ends the
 * session only when it is the one the request was made in, and
 * `resolveSession` clears a cookie app-server no longer accepts.
 */
export const answerLogout = form('unchecked', async (data: { request: string; answer: string }) => {
	const request = submittedRequest(data);
	const confirm = field(data, 'answer') === 'confirm';
	const step = await waiting(() =>
		getRequestEvent().locals.grpc.edge(LogoutServiceDefinition).answerLogout({ request, confirm })
	);
	follow(step.location);
});
