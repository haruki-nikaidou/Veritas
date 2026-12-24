import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { BugReportServiceDefinition } from 'app-protobuf/ai_agent/api/bug_report';
import { attempt, PAGE_SIZE, required } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';
import { markdownHtml } from '#lib/server/markdown.js';

/**
 * What agents reported about Veritas's tools, for the admin console's bug
 * report pages. BugReportService takes `ai_agent.use` to read and
 * `ai_agent.manage` to delete; only an agent files or edits a report.
 */

const reports = () => getRequestEvent().locals.grpc.api(BugReportServiceDefinition);

/** One page (`pageToken`, the URL's `page`) of the reports, newest first. */
export const bugReports = query('unchecked', async (pageToken: string) => {
	if (typeof pageToken !== 'string') error(400, 'Bad request');
	const listed = await required(reports().listBugReports({ page: { pageSize: PAGE_SIZE, pageToken } }));
	return {
		reports: listed.reports.map(({ id, title, createdAt }) => ({ id, title, createdAt: createdAt ?? null })),
		nextPage: listed.nextPageToken || null
	};
});

/** The report `id`, its body as the Markdown the agent wrote and as HTML. */
export const bugReport = query('unchecked', async (id: string) => {
	if (typeof id !== 'string') error(400, 'Bad request');
	const { title, body, createdAt } = await required(reports().getBugReport({ id }));
	return { title, body, bodyHtml: await markdownHtml(body), createdAt: createdAt ?? null };
});

/** Delete the report `deleteBugReport.for(id)`. */
export const deleteBugReport = form('unchecked', async (data: { id: string }) => {
	await attempt(() => reports().deleteBugReport({ id: field(data, 'id') }));
	redirect(303, '/admin/ai-agent/bug-reports');
});
