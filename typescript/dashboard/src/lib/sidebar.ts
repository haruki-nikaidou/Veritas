/**
 * The cookie that keeps the side navigation open or closed on wide screens:
 * the frame writes it when the member toggles the navigation, and the
 * server reads it so the next page renders the same way.
 */
export const SIDEBAR_COOKIE_NAME = 'sidebar_state';

/** A week, in seconds. */
export const SIDEBAR_COOKIE_MAX_AGE = 60 * 60 * 24 * 7;
