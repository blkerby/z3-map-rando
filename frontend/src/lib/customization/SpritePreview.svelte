<script lang="ts">
	import type { SpriteOption } from './linkSprites.svelte';

	// A sprite standing, or walking while the mouse is over the button that contains it.
	let {
		sprite,
		scale
	}: {
		sprite: SpriteOption;
		/** Screen pixels per pixel of the sprite. */
		scale: number;
	} = $props();
</script>

<span class="preview" style:--scale="{scale}px" aria-hidden="true">
	{#if sprite.previews}
		<span
			class="frame"
			style:background-image="url({sprite.previews})"
			style:--columns={sprite.columns}
			style:--column={sprite.column}
			style:--row={sprite.row}
		></span>
	{:else}
		<i class="bi bi-person"></i>
	{/if}
</span>

<style>
	/* The size of a frame. A preview is a row of 8 frames: standing, then the distinct poses of walking. */
	.preview {
		--width: calc(16 * var(--scale));
		--height: calc(26 * var(--scale));
		display: flex;
		flex: none;
		align-items: center;
		justify-content: center;
		width: var(--width);
		height: var(--height);
		font-size: 1.25rem;
	}

	.frame {
		--frame: 0;
		width: 100%;
		height: 100%;
		background-position: calc(-1 * (var(--column) * 8 + var(--frame)) * var(--width))
			calc(-1 * var(--row) * var(--height));
		background-size: calc(var(--columns) * 8 * var(--width)) auto;
		image-rendering: pixelated;
	}

	/* The game's walk lasts 17 frames of 1/60 second. It plays at half speed here, since at full speed it is
	   hard to make out in place. */
	@media (hover: hover) {
		:global(button:hover) .frame {
			animation: walk calc(2 * 17s / 60) step-end infinite;
		}
	}

	/* The 8 poses last 2, 3, 2, 2, 2, 3, 2, and 1 game frames. The fifth repeats the first. */
	@keyframes walk {
		0% {
			--frame: 1;
		}
		11.76% {
			--frame: 2;
		}
		29.41% {
			--frame: 3;
		}
		41.18% {
			--frame: 4;
		}
		52.94% {
			--frame: 1;
		}
		64.71% {
			--frame: 5;
		}
		82.35% {
			--frame: 6;
		}
		94.12% {
			--frame: 7;
		}
	}
</style>
