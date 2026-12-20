import { page } from '$app/state';

/**
 * The path a link of this page leads to. `resolve` gives a path relative to
 * the page while it renders on the server and hydrates, so a link is compared
 * with `page.url.pathname` through this.
 */
export function linkPath(href: string): string {
	return new URL(href, page.url.href).pathname;
}
