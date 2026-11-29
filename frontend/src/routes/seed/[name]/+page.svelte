<script lang="ts">
	import SeedPage from '$lib/SeedPage.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>Seed {data.seed} - LttP Map Rando</title>
</svelte:head>

<SeedPage seed={data.seed} />
