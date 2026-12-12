<script lang="ts">
	let { data } = $props();
</script>

<svelte:head>
	<title>Releases - LttP Map Rando</title>
</svelte:head>

<main class="container content-width my-4">
	<h1 class="h2 mb-3">Releases</h1>
	<!-- eslint-disable-next-line svelte/no-at-html-tags -- The changelog is the repository's own Markdown. -->
	<div class="changelog">{@html data.notes}</div>
</main>

<style>
	.changelog :global(h2) {
		font-size: 1.25rem;
	}
</style>
