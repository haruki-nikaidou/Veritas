import { m } from '#lib/paraglide/messages.js';

/** The kinds of record the agent keeps, in the order the pages list them. */
export const MEMORY_KINDS = ['profile', 'preference', 'fact', 'note'] as const;

export type MemoryKindName = (typeof MEMORY_KINDS)[number];

/** A kind's name for the reader. */
export function memoryKindLabel(kind: MemoryKindName): string {
	switch (kind) {
		case 'profile':
			return m.memory_kind_profile();
		case 'preference':
			return m.memory_kind_preference();
		case 'fact':
			return m.memory_kind_fact();
		case 'note':
			return m.memory_kind_note();
	}
}

/** What a kind is for. */
export function memoryKindDescription(kind: MemoryKindName): string {
	switch (kind) {
		case 'profile':
			return m.memory_kind_profile_description();
		case 'preference':
			return m.memory_kind_preference_description();
		case 'fact':
			return m.memory_kind_fact_description();
		case 'note':
			return m.memory_kind_note_description();
	}
}
