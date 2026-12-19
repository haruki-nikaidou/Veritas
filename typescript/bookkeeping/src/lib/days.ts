/** Arithmetic on calendar days `YYYY-MM-DD`, for the server and the pages. */

const at = (day: string) => new Date(`${day}T00:00:00Z`);

/** `day` moved by `n` days. */
export function addDays(day: string, n: number): string {
	const date = at(day);
	date.setUTCDate(date.getUTCDate() + n);
	return date.toISOString().slice(0, 10);
}

/** The days from `from` to `to`; negative when `to` is earlier, `null` when either is not a day. */
export function daysBetween(from: string, to: string): number | null {
	const days = Math.round((at(to).getTime() - at(from).getTime()) / 86_400_000);
	return Number.isFinite(days) ? days : null;
}
