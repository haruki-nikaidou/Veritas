import { m } from '#lib/paraglide/messages.js';

/** Why a form was refused, as the page explains it. */
export type FormErrorCode = 'denied' | 'not_found' | 'conflict' | 'invalid' | 'unavailable' | 'refused';

/** Why a form was refused (`refuse(FormError)` in `#lib/server/form.js`). */
export type FormError = {
	error: FormErrorCode;
	/** For `refused` and `unavailable`, the code app-server gave (`modules/stream/src/error.rs`). */
	detail?: string;
};

/**
 * The sentence for a code app-server refuses a call with (the gRPC
 * status's message); `undefined` for a code this app does not know.
 */
export function detailMessage(code: string | undefined): string | undefined {
	switch (code) {
		case 'bucket_not_configured':
			return m.error_bucket_not_configured();
		case 'title_name_taken':
			return m.error_title_name_taken();
		case 'episode_number_taken':
			return m.error_episode_number_taken();
		case 'episode_has_video':
			return m.error_episode_has_video();
		case 'being_processed':
			return m.error_being_processed();
		case 'no_video':
			return m.error_no_video();
		case 'too_large':
			return m.error_too_large();
		case 'subtitle_extension':
			return m.error_subtitle_extension();
		case 'subtitle_not_utf8':
			return m.error_subtitle_not_utf8();
		case 'subtitle_not_webvtt':
			return m.error_subtitle_not_webvtt();
		case 'subtitle_no_dialogue':
			return m.error_subtitle_no_dialogue();
		case 'cover_not_image':
			return m.error_cover_not_image();
		case 'metadata_not_configured':
			return m.error_metadata_not_configured();
		case 'metadata_unavailable':
			return m.error_metadata_unavailable();
		default:
			return undefined;
	}
}

/** The sentence a page shows for `e`. */
export function formErrorMessage(e: FormError): string {
	switch (e.error) {
		case 'denied':
			return m.error_denied();
		case 'not_found':
			return m.error_not_found();
		case 'conflict':
			return m.error_conflict();
		case 'invalid':
			return m.error_invalid();
		case 'unavailable':
			return detailMessage(e.detail) ?? m.error_bucket_unavailable();
		case 'refused':
			return detailMessage(e.detail) ?? m.error_refused();
	}
}
