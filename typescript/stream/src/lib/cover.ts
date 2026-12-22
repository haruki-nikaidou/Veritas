/** The FNV-1a hash of `text`'s UTF-8 bytes, 32 bits. */
function hash(text: string): number {
	let value = 0x811c9dc5;
	for (const byte of new TextEncoder().encode(text)) {
		value = Math.imul(value ^ byte, 0x01000193) >>> 0;
	}
	return value;
}

/** The background of a title without a cover: two hues and an angle its name alone decides. */
export function coverGradient(name: string): string {
	const seed = hash(name);
	const from = seed % 360;
	const to = (from + 40 + ((seed >>> 9) % 80)) % 360;
	const angle = (seed >>> 17) % 360;
	return `linear-gradient(${angle}deg, oklch(0.58 0.15 ${from}), oklch(0.36 0.11 ${to}))`;
}
