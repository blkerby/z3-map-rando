<script lang="ts">
	import TechLogic from '$lib/logic/TechLogic.svelte';

	let { data } = $props();
</script>

<svelte:head>
	<title>{data.tech.name} {data.tech.tier} - Logic - LttP Map Rando</title>
</svelte:head>

<TechLogic tech={data.tech} />
