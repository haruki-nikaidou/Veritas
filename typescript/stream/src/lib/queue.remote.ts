import { form, getRequestEvent, query } from '$app/server';
import { IntakeServiceDefinition } from 'app-protobuf/stream/api/intake';
import { attempt, required } from '#lib/server/calls.js';
import { field } from '#lib/server/form.js';
import { submissionView } from '#lib/server/views.js';
import type { SubmissionView } from '#lib/stream.js';

/**
 * The submitted videos, from their arrival to their end, and whether the
 * stream agent that packages them is connected. IntakeService takes
 * `stream.manage` for every call.
 */

const intake = () => getRequestEvent().locals.grpc.api(IntakeServiceDefinition);

/** The latest submissions, newest first, and whether the stream agent is connected. */
export const submissions = query(async (): Promise<{ submissions: SubmissionView[]; agentOnline: boolean }> => {
	const reply = await required(intake().listSubmissions({}));
	return { submissions: reply.submissions.map(submissionView), agentOnline: reply.agentOnline };
});

/** Forget a refused or failed submission, `dismissSubmission.for(id)`. */
export const dismissSubmission = form('unchecked', async (data: { id: string }) => {
	await attempt(() => intake().dismissSubmission({ id: field(data, 'id') }));
	return { done: 'submission_dismissed' as const };
});
