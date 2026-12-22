<script lang="ts">
	import AdminSidebar from '#lib/components/admin-sidebar.svelte';
	import * as Sidebar from 'ui-shadcn/sidebar';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();
</script>

<!-- On a narrow screen the sidebar is a sheet, which the bar's button opens. -->
<Sidebar.Provider class="h-svh">
	<AdminSidebar {data} />
	<Sidebar.Inset class="min-h-0 min-w-0">
		<header class="flex h-12 shrink-0 items-center border-b px-3">
			<Sidebar.Trigger class="-ms-1" />
		</header>
		{@render children()}
	</Sidebar.Inset>
</Sidebar.Provider>
