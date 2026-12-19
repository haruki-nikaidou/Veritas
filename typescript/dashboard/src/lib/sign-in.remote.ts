import { command, form, getRequestEvent, query } from '$app/server';
import type { RequestEvent } from '@sveltejs/kit';
import { EmailCodeSignInServiceDefinition, type ConfirmMagicLinkResponse } from 'app-protobuf/auth/edge/email_code';
import { PasswordSignInServiceDefinition } from 'app-protobuf/auth/edge/password';
import { SignInServiceDefinition } from 'app-protobuf/auth/edge/sign_in';
import { TotpSignInServiceDefinition } from 'app-protobuf/auth/edge/totp';
import { RetryAfter, Status } from 'grpc-client';
import { field, refuse } from '#lib/server/form.js';
import {
	continueFlow,
	heldFlow,
	passkeyFinish,
	passkeyOptions,
	passkeyStep,
	refusal,
	reportFactor,
	setFlow,
	signInProviders,
	statusOf,
	textArg,
	upstreamBegin
} from '#lib/server/sign-in.js';

/**
 * The sign-in flow's pages: the sign-in form, the method and second-factor
 * steps and a mailed link. Each form calls one RPC of the flow
 * (`proto/auth/edge/sign_in.proto`) and goes where the answer says; the
 * passkey ceremony's steps are commands, which answer where to go instead.
 */

/** The enabled upstream providers, which the sign-in form and the security page offer. */
export const upstreamProviders = query(() => signInProviders(getRequestEvent()));

/**
 * Begin a flow without an identifier, for a method that names the member
 * itself.
 */
async function begin(event: RequestEvent, returnTo: string): Promise<string> {
	const wait = new RetryAfter();
	try {
		const { flow } = await event.locals.grpc
			.edge(SignInServiceDefinition)
			.startSignIn({ returnTo: returnTo || undefined }, wait.options);
		setFlow(event.cookies, flow);
		return flow;
	} catch (e) {
		refusal(e, wait, event.cookies);
	}
}

/** Begin a flow for the member named by `identifier`, and go to its first step. */
export const identify = form('unchecked', async (data: { identifier: string; return_to: string }) => {
	const event = getRequestEvent();
	const identifier = field(data, 'identifier').trim();
	if (identifier === '') refuse({ error: 'invalid' });
	const wait = new RetryAfter();
	let started;
	try {
		started = await event.locals.grpc
			.edge(SignInServiceDefinition)
			.startSignIn({ identifier, returnTo: field(data, 'return_to') || undefined }, wait.options);
	} catch (e) {
		refusal(e, wait, event.cookies);
	}
	setFlow(event.cookies, started.flow);
	return continueFlow(event, started.flow, started.step);
});

/** Begin a flow going on to `returnTo`, and a passkey sign-in in it. */
export const beginPasskeySignIn = command('unchecked', (returnTo: string) => {
	const event = getRequestEvent();
	return passkeyStep(async () => passkeyOptions(event, await begin(event, textArg(returnTo))));
});

/** Begin a passkey sign-in in the held flow. */
export const passkeySignInOptions = command(() => {
	const event = getRequestEvent();
	return passkeyStep(() => passkeyOptions(event, heldFlow(event.cookies)));
});

/** Finish the held flow's passkey sign-in with the browser's credential, and go on. */
export const finishPasskeySignIn = command('unchecked', (credential: string) => {
	const event = getRequestEvent();
	return passkeyStep(() => passkeyFinish(event, heldFlow(event.cookies), textArg(credential)));
});

/** Begin a flow without an identifier, and send the browser to the chosen upstream provider. */
export const signInUpstream = form('unchecked', async (data: { provider: string; return_to: string }) => {
	const event = getRequestEvent();
	const flow = await begin(event, field(data, 'return_to'));
	return upstreamBegin(event, flow, field(data, 'provider'));
});

/** Send the browser to the chosen upstream provider for the held flow. */
export const continueUpstream = form('unchecked', async (data: { provider: string }) => {
	const event = getRequestEvent();
	return upstreamBegin(event, heldFlow(event.cookies), field(data, 'provider'));
});

/** Check the member's password. The field starts with `_`, so a refused form never sends it back. */
export const checkPassword = form('unchecked', async (data: { _password: string }) => {
	const event = getRequestEvent();
	const flow = heldFlow(event.cookies);
	const password = field(data, '_password');
	return reportFactor(event, flow, (options) =>
		event.locals.grpc.edge(PasswordSignInServiceDefinition).checkPassword({ flow, password }, options)
	);
});

/** Mail the member a code (and, as configured, a link) for the held flow. */
export const requestEmailCode = form(async () => {
	const event = getRequestEvent();
	const flow = heldFlow(event.cookies);
	const wait = new RetryAfter();
	try {
		const { expiresAt } = await event.locals.grpc
			.edge(EmailCodeSignInServiceDefinition)
			.requestEmailCode({ flow }, wait.options);
		return { codeSent: true as const, expiresAt: expiresAt?.toISOString() };
	} catch (e) {
		refusal(e, wait, event.cookies);
	}
});

/** Check a mailed code. */
export const checkEmailCode = form('unchecked', async (data: { code: string }) => {
	const event = getRequestEvent();
	const flow = heldFlow(event.cookies);
	const code = field(data, 'code');
	return reportFactor(event, flow, (options) =>
		event.locals.grpc.edge(EmailCodeSignInServiceDefinition).checkEmailCode({ flow, code }, options)
	);
});

/** Check an authenticator's code, as the second factor. */
export const checkTotp = form('unchecked', async (data: { code: string }) => {
	const event = getRequestEvent();
	const flow = heldFlow(event.cookies);
	const code = field(data, 'code');
	return reportFactor(event, flow, (options) =>
		event.locals.grpc.edge(TotpSignInServiceDefinition).checkTotp({ flow, code }, options)
	);
});

/** Check a recovery code, as the second factor. */
export const checkRecoveryCode = form('unchecked', async (data: { code: string }) => {
	const event = getRequestEvent();
	const flow = heldFlow(event.cookies);
	const code = field(data, 'code');
	return reportFactor(event, flow, (options) =>
		event.locals.grpc.edge(TotpSignInServiceDefinition).checkRecoveryCode({ flow, code }, options)
	);
});

/**
 * Confirm the mailed link `token` in a browser other than the one that
 * holds its flow, which goes on in this one.
 */
export const confirmMagicLink = form('unchecked', async (data: { token: string }) => {
	const event = getRequestEvent();
	const wait = new RetryAfter();
	let confirmed: ConfirmMagicLinkResponse;
	try {
		confirmed = await event.locals.grpc
			.edge(EmailCodeSignInServiceDefinition)
			.confirmMagicLink({ link: field(data, 'token') }, wait.options);
	} catch (e) {
		if (statusOf(e) === Status.NOT_FOUND) refuse({ error: 'expired' });
		refusal(e, wait, event.cookies);
	}
	setFlow(event.cookies, confirmed.flow);
	if (!confirmed.accepted) refuse({ error: 'rejected' });
	return continueFlow(event, confirmed.flow, confirmed.step);
});
