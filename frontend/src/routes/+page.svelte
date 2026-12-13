<script lang="ts">
	import OverworldSnippet from '$lib/assets/overworld_snippet.png';
	import { resolve } from '$app/paths';
</script>

<svelte:head>
	<title>Link to the Past Map Rando</title>
</svelte:head>

<main class="container home-width my-4">
	{#if import.meta.env.VITE_DEV_SITE === 'true'}
		<div class="alert alert-warning">
			<strong>Note:</strong>
			This site previews the next release of the randomizer. New features may not yet be well-tested, so bugs are more likely. For the current release, see <a class="alert-link" href="https://z3.maprando.com/">z3.maprando.com</a>.
		</div>
	{/if}
	<div class="card hero-card shadow">
		<div class="row g-0 align-items-stretch">
			<div class="col-lg-8 card-body">
				<h1 class="display-6 fw-bold mb-3">Link to the Past Map Rando</h1>
				<p class="mb-4 fs-5">
					Hyrule has been rearranged, and Link must discover a new way to save the kingdom.
				</p>
				<p class="mb-4 fs-5">
					Can you find the items needed to defeat Ganon and obtain the Triforce?
				</p>
				<a href={resolve('/generate')} class="btn btn-primary btn-lg d-block mx-auto mb-3 generate-btn">Generate Game</a>
			</div>
			<div class="col-lg-4">
				<img src={OverworldSnippet} alt="Sample randomized overworld" class="map-preview" />
			</div>
		</div>
	</div>
	<section class="info-section mt-5">
		<h2 class="h3 fw-bold mb-3">Project status</h2>
		<p>
		This randomizer is still in development. If you encounter bugs, please let us know in the <a href="https://discord.gg/Mxb5zYZeVj" target="_blank" rel="noopener">Discord</a>!
		</p>
	</section>
</main>

<style>
	.home-width {
		max-width: 1000px;
	}

	.hero-card {
		border: 2px solid var(--bs-border-color);
		--bs-card-border-radius: 1rem;
		border-radius: var(--bs-card-border-radius);
		overflow: hidden;
	}

	.map-preview {
		display: block;
		width: 100%;
		height: 100%;
		max-height: 300px;
		object-fit: cover;
		object-position: 75% center;
		image-rendering: crisp-edges;
		image-rendering: pixelated;
	}

	@media (min-width: 992px) {
		.map-preview {
			max-height: none;
		}
	}

	.generate-btn {
	width: fit-content;
	}

	.info-section {
		color: var(--bs-body-color);
	}

	.info-section h2 {
		color: var(--bs-emphasis-color);
	}

	.info-section a {
		color: var(--bs-link-color);
	}

</style>
