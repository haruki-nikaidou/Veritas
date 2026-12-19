import { command, form, getRequestEvent, query } from '$app/server';
import { error, redirect, type Cookies } from '@sveltejs/kit';
import { PasskeySignInServiceDefinition } from 'app-protobuf/auth/edge/passkey';
import { PasswordSignInServiceDefinition } from 'app-protobuf/auth/edge/password';
import { SignInServiceDefinition } from 'app-protobuf/auth/edge/sign_in';
import { InvitationKind } from 'app-protobuf/membership/api/invitation';
import {
	InvitationServiceDefinition,
	type InspectInvitationResponse
} from 'app-protobuf/membership/edge/invitation';
import { ClientError, RetryAfter, Status } from 'grpc-client';
import { formErrorMessage, type FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { field, refuse } from '#lib/server/form.js';
import {
	COMPLETE_PAGE,
	enrolmentFlow,
	passkeyStep,
	refusal,
	reportFactor,
	setFlow,
	statusOf,
	textArg,
	upstreamBegin
} from '#lib/server/sign-in.js';

/**
 * Enrolling a member: an invitation or an enrolment link begins it, and
 * the enrolment page names the member and sets its first credential
 * (`proto/auth/edge/sign_in.proto`).
 */

/** Where an enrolment goes once its flow is cleared or ran out: the enrolment page explains it. */
const ENROL_PAGE = '/enrol';

/**
 * Refuse an enrolment form; `invalid` for a credential app-server refused.
 * A flow that ran out goes back to the enrolment page, which explains it.
 */
function enrolRefusal(e: unknown, wait: RetryAfter, cookies: Cookies, invalid: FormError): never {
	switch (statusOf(e)) {
		case Status.NOT_FOUND:
			redirect(303, ENROL_PAGE);
		case Status.INVALID_ARGUMENT:
			refuse(invalid);
		case Status.FAILED_PRECONDITION:
			refuse({ error: 'not_activated' });
		default:
			refusal(e, wait, cookies);
	}
}

/** Name the member being enrolled: its username, unless fixed, and display name. */
export const nameEnrolment = form('unchecked', async (data: { username: string; display_name: string }) => {
	const event = getRequestEvent();
	const flow = enrolmentFlow(event.cookies);
	try {
		await event.locals.grpc.edge(SignInServiceDefinition).nameEnrolment({
			flow,
			username: field(data, 'username').trim() || undefined,
			displayName: field(data, 'display_name').trim() || undefined
		});
	} catch (e) {
		switch (statusOf(e)) {
			case Status.INVALID_ARGUMENT:
				refuse({ error: 'invalid' });
			case Status.FAILED_PRECONDITION:
				redirect(303, COMPLETE_PAGE);
			case Status.NOT_FOUND:
				redirect(303, ENROL_PAGE);
			default:
				throw e;
		}
	}
	return { named: true as const };
});

/**
 * Set the member's password, and go on. The fields start with `_`, so a
 * refused form never sends them back.
 */
export const enrolPassword = form('unchecked', async (data: { _password: string; _confirm: string }) => {
	const event = getRequestEvent();
	const flow = enrolmentFlow(event.cookies);
	const password = field(data, '_password');
	if (password !== field(data, '_confirm')) refuse({ error: 'passwords_differ' });
	return reportFactor(
		event,
		flow,
		(options) => event.locals.grpc.edge(PasswordSignInServiceDefinition).enrolPassword({ flow, password }, options),
		// INVALID_ARGUMENT carries the password rule app-server refused it by.
		(e, wait) =>
			enrolRefusal(e, wait, event.cookies, {
				error: 'invalid',
				detail: e instanceof ClientError ? e.details : undefined
			})
	);
});

/** Begin enrolling a passkey: the options for `navigator.credentials.create()`. */
export const enrolPasskeyOptions = command(() => {
	const event = getRequestEvent();
	return passkeyStep(async () => {
		const flow = enrolmentFlow(event.cookies);
		const wait = new RetryAfter();
		try {
			const { options } = await event.locals.grpc
				.edge(PasskeySignInServiceDefinition)
				.startPasskeyEnrolment({ flow }, wait.options);
			return { options };
		} catch (e) {
			enrolRefusal(e, wait, event.cookies, { error: 'passkey_failed' });
		}
	});
});

/** Finish enrolling the passkey with the browser's credential, and go on. */
export const enrolPasskey = command('unchecked', (credential: string) => {
	const event = getRequestEvent();
	return passkeyStep(async () => {
		const flow = enrolmentFlow(event.cookies);
		const created = textArg(credential);
		if (created === '') refuse({ error: 'passkey_failed' });
		return reportFactor(
			event,
			flow,
			(options) =>
				event.locals.grpc
					.edge(PasskeySignInServiceDefinition)
					.finishPasskeyEnrolment({ flow, name: m.enrol_passkey_name(), credential: created }, options),
			(e, wait) => enrolRefusal(e, wait, event.cookies, { error: 'passkey_failed' })
		);
	});
});

/** Send the browser to the chosen upstream provider, to enrol with its account. */
export const enrolUpstream = form('unchecked', async (data: { provider: string }) => {
	const event = getRequestEvent();
	return upstreamBegin(event, enrolmentFlow(event.cookies), field(data, 'provider'));
});

/** Use the enrolment link `token` up and begin enrolling the member it was issued for. */
export const startEnrolmentFromLink = form('unchecked', async (data: { token: string }) => {
	const { cookies, locals } = getRequestEvent();
	const wait = new RetryAfter();
	let flow: string;
	try {
		({ flow } = await locals.grpc
			.edge(SignInServiceDefinition)
			.startEnrolmentFromLink({ link: field(data, 'token'), returnTo: '/home' }, wait.options));
	} catch (e) {
		switch (statusOf(e)) {
			case Status.NOT_FOUND:
			case Status.INVALID_ARGUMENT:
				error(404, m.enrolment_link_unavailable());
			case Status.RESOURCE_EXHAUSTED:
				refuse({ error: 'rate_limited', retryAfter: wait.seconds });
			default:
				throw e;
		}
	}
	setFlow(cookies, flow);
	redirect(303, ENROL_PAGE);
});

/**
 * The invitation `token`. Showing it only inspects the invitation: a public
 * one creates a member on every redeem, so only accepting redeems it.
 */
export const invitation = query('unchecked', async (token: string) => {
	const { locals } = getRequestEvent();
	const wait = new RetryAfter();
	let invitation: InspectInvitationResponse;
	try {
		invitation = await locals.grpc
			.edge(InvitationServiceDefinition)
			.inspectInvitation({ token: textArg(token) }, wait.options);
	} catch (e) {
		switch (statusOf(e)) {
			case Status.NOT_FOUND:
				error(404, m.invitation_unavailable());
			case Status.RESOURCE_EXHAUSTED:
				error(429, formErrorMessage({ error: 'rate_limited', retryAfter: wait.seconds }));
			default:
				throw e;
		}
	}
	return {
		public: invitation.kind === InvitationKind.PUBLIC,
		inviterName: invitation.inviterName ?? null,
		groupName: invitation.groupName ?? null,
		username: invitation.username ?? null,
		displayName: invitation.displayName ?? null,
		expiresAt: invitation.expiresAt?.toISOString() ?? null,
		signedInAs: locals.member === null ? null : locals.member.displayName || locals.member.username || ''
	};
});

/** Redeem the invitation `token`, and enrol the member it hands over. */
export const acceptInvitation = form('unchecked', async (data: { token: string }) => {
	const { cookies, locals } = getRequestEvent();
	const wait = new RetryAfter();
	let flow: string;
	try {
		const { memberId } = await locals.grpc
			.edge(InvitationServiceDefinition)
			.redeemInvitation({ token: field(data, 'token') }, wait.options);
		({ flow } = await locals.grpc
			.edge(SignInServiceDefinition)
			.startEnrolment({ memberId, returnTo: '/home' }, wait.options));
	} catch (e) {
		switch (statusOf(e)) {
			case Status.NOT_FOUND:
			case Status.INVALID_ARGUMENT:
				error(404, m.invitation_unavailable());
			case Status.RESOURCE_EXHAUSTED:
				refuse({ error: 'rate_limited', retryAfter: wait.seconds });
			default:
				throw e;
		}
	}
	setFlow(cookies, flow);
	redirect(303, ENROL_PAGE);
});
