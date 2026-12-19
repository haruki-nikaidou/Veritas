import { error, redirect } from '@sveltejs/kit';
import { SignInServiceDefinition, SignInStepKind, type Enrolment } from 'app-protobuf/auth/edge/sign_in';
import { Status } from 'grpc-client';
import { m } from '#lib/paraglide/messages.js';
import { COMPLETE_PAGE, enrolmentFlow, methodNames, offered, statusOf } from '#lib/server/sign-in.js';
import type { PageServerLoad } from './$types';

/**
 * The enrolment the browser's flow is at. A load, not a query: without a
 * flow, or with one that is complete, the visitor goes on elsewhere before
 * the page renders.
 */
export const load: PageServerLoad = async (event) => {
	const flow = enrolmentFlow(event.cookies);
	let enrolment: Enrolment;
	try {
		enrolment = await event.locals.grpc.edge(SignInServiceDefinition).getEnrolment({ flow });
	} catch (e) {
		switch (statusOf(e)) {
			case Status.NOT_FOUND:
				error(410, m.enrol_expired());
			case Status.INVALID_ARGUMENT:
				redirect(303, '/sign-in');
			default:
				throw e;
		}
	}
	if (enrolment.step?.kind === SignInStepKind.COMPLETE) redirect(303, COMPLETE_PAGE);
	return {
		username: enrolment.username ?? '',
		usernameFixed: enrolment.usernameFixed,
		displayName: enrolment.displayName ?? '',
		...(await offered(event, methodNames(enrolment.step?.methods ?? [])))
	};
};
