// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
import type { GetSiteMetadataResponse } from 'app-protobuf/base/edge/site';
import type { Member } from 'app-protobuf/membership/api/member';
import type { Clients } from 'grpc-client';
import type { Can } from '#lib/stream.js';

declare global {
	namespace App {
		// interface Error {}
		interface Locals {
			/** The site's metadata; the dashboard is on its `webOrigin`. */
			site: GetSiteMetadataResponse;
			/** The signed-in member: `handleSession` lets no request through signed out. */
			member: Member;
			/** Clients that call app-server for this request's end user. */
			grpc: Clients;
		}
		/** The root layout's data, which every page has. */
		interface PageData {
			site: { name: string; webOrigin: string };
			memberName: string;
			/** The member's avatar: an absolute URL, usually on another origin. */
			memberAvatar: string | null;
			can: Can;
		}
		// interface PageState {}
		// interface Platform {}
	}
	interface Window {
		/** Read by video.js when it loads: without it, it injects a `<style>` the CSP refuses. */
		VIDEOJS_NO_DYNAMIC_STYLE?: boolean;
	}
}

export {};
