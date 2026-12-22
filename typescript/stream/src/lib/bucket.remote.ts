import { form, getRequestEvent, query } from '$app/server';
import { BucketServiceDefinition } from 'app-protobuf/stream/api/bucket';
import { attempt, required } from '#lib/server/calls.js';
import { checked, field, optional } from '#lib/server/form.js';

/**
 * The platform's own bucket, where the videos, subtitles and covers are kept and
 * browsers fetch the videos from. BucketService takes `stream.manage` for
 * every call.
 */

const buckets = () => getRequestEvent().locals.grpc.api(BucketServiceDefinition);

/** The platform bucket, without its secret key. */
export const bucket = query(async () => {
	const reply = await required(buckets().getBucket({}));
	return {
		configured: reply.configured,
		endpoint: reply.endpoint,
		region: reply.region,
		bucket: reply.bucket,
		pathStyle: reply.pathStyle,
		accessKeyId: reply.accessKeyId
	};
});

/**
 * Save the bucket once app-server has written, read and deleted a probe
 * object in it; an empty secret key keeps the stored one. The secret's
 * field starts with `_`, so a refused form never sends it back.
 */
export const setBucket = form(
	'unchecked',
	async (data: {
		endpoint: string;
		region: string;
		bucket: string;
		path_style: boolean;
		access_key_id: string;
		_secret_access_key: string;
	}) => {
		await attempt(() =>
			buckets().setBucket({
				endpoint: field(data, 'endpoint').trim(),
				region: field(data, 'region').trim(),
				bucket: field(data, 'bucket').trim(),
				pathStyle: checked(data, 'path_style'),
				accessKeyId: field(data, 'access_key_id').trim(),
				secretAccessKey: optional(data, '_secret_access_key')
			})
		);
		return { done: 'bucket_saved' as const };
	}
);
