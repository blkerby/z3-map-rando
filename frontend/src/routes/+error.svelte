<script lang="ts">
	import { page } from '$app/state';
</script>

<!-- Errors other than a missing page are typically a navigation whose page code couldn't be downloaded. -->
<main class="container my-4">
	{#if page.status === 404}
		<div class="alert alert-warning" role="alert">There is no page at this address.</div>
	{:else}
		<div class="alert alert-danger d-flex align-items-center gap-3" role="alert">
			<span class="me-auto">Couldn't load this page. The server or network may be unavailable.</span>
			<button type="button" class="btn btn-outline-danger btn-sm" onclick={() => location.reload()}>Retry</button>
		</div>
	{/if}
</main>
