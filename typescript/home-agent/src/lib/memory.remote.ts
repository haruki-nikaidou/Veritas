import { form, getRequestEvent, query } from '$app/server';
import { MemoryKind, MemoryServiceDefinition } from 'app-protobuf/home_agent/api/memory';
import { MEMORY_KINDS, type MemoryKindName } from '#lib/memory.js';
import { attempt, required } from '#lib/server/calls.js';
import { badValue, checked, field } from '#lib/server/form.js';

const memoryService = () => getRequestEvent().locals.grpc.api(MemoryServiceDefinition);

const KINDS: Record<MemoryKindName, MemoryKind> = {
	profile: MemoryKind.PROFILE,
	preference: MemoryKind.PREFERENCE,
	fact: MemoryKind.FACT,
	note: MemoryKind.NOTE
};

/** Every record the agent keeps about the member, newest first. */
export const memoryList = query(async () => {
	const { memories } = await required(memoryService().listMemories({ kind: MemoryKind.UNSPECIFIED }));
	return memories.flatMap(({ id, kind, key, content, pinned, updatedAt }) => {
		const name = MEMORY_KINDS.find((known) => KINDS[known] === kind);
		return name === undefined ? [] : [{ id, kind: name, key, content, pinned, updatedAt: updatedAt ?? null }];
	});
});

/** Save a record, replacing the one of the same kind and key. */
export const saveMemory = form(
	'unchecked',
	async (data: { kind: string; key: string; content: string; pinned: boolean }) => {
		const kind = MEMORY_KINDS.find((known) => known === field(data, 'kind'));
		if (kind === undefined) badValue();
		await attempt(() =>
			memoryService().saveMemory({
				kind: KINDS[kind],
				key: field(data, 'key').trim(),
				content: field(data, 'content').trim(),
				pinned: checked(data, 'pinned')
			})
		);
		return { done: 'memory_saved' as const };
	}
);

/** Delete the record `deleteMemory.for(id)`. */
export const deleteMemory = form('unchecked', async (data: { id: string }) => {
	await attempt(() => memoryService().deleteMemory({ id: field(data, 'id') }));
	return { done: 'memory_deleted' as const };
});
