/** Calendar days as the API takes them: `YYYY-MM-DD`. */

export const DAY = /^\d{4}-\d{2}-\d{2}$/;
export const MONTH = /^\d{4}-\d{2}$/;

const pad = (n: number, width = 2) => String(n).padStart(width, '0');

/** The server's local calendar day. */
export function today(): string {
	const now = new Date();
	return `${pad(now.getFullYear(), 4)}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** `day` moved by `n` days. */
export function addDays(day: string, n: number): string {
	const date = new Date(`${day}T00:00:00Z`);
	date.setUTCDate(date.getUTCDate() + n);
	return date.toISOString().slice(0, 10);
}

/** `month` (`YYYY-MM`) moved by `n` months. */
export function addMonths(month: string, n: number): string {
	const [year, m] = month.split('-').map(Number);
	const index = year * 12 + (m - 1) + n;
	return `${pad(Math.floor(index / 12), 4)}-${pad((index % 12) + 1)}`;
}

/** The last day of `month` (`YYYY-MM`). */
export function lastDayOf(month: string): string {
	return addDays(`${addMonths(month, 1)}-01`, -1);
}

/** Whether `text` is a real calendar day `YYYY-MM-DD`. */
export function isDay(text: string): boolean {
	return DAY.test(text) && new Date(`${text}T00:00:00Z`).toISOString().slice(0, 10) === text;
}
