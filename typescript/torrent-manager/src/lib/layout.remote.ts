import { error } from '@sveltejs/kit';
import { command, getRequestEvent } from '$app/server';
import { LayoutServiceDefinition } from 'app-protobuf/torrent/api/layout';
import { required } from '#lib/server/calls.js';

/**
 * Keep the torrent list's layout for the member of this request: the
 * columns shown, in order, and their widths. LayoutService checks the bounds.
 */
export const saveLayout = command(
	'unchecked',
	async (arg: { columns: string[]; widths: Record<string, number> }): Promise<void> => {
		const { columns, widths } = arg ?? {};
		if (
			!Array.isArray(columns) ||
			!columns.every((key) => typeof key === 'string') ||
			typeof widths !== 'object' ||
			widths === null ||
			!Object.values(widths).every((width) => Number.isInteger(width) && width >= 0)
		) {
			error(400, 'Bad request');
		}
		await required(
			getRequestEvent().locals.grpc.api(LayoutServiceDefinition).setTableLayout({ layout: { columns, widths } })
		);
	}
);
