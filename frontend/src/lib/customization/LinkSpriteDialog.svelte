<script lang="ts">
	import { tick } from 'svelte';
	import SpritePreview from './SpritePreview.svelte';
	import TagFilter from './TagFilter.svelte';
	import { curatedSprites, localSprite, vanillaSprite } from './linkSprites.svelte';

	// A modal with a grid of the sprites to choose from, opened with `show()`.
	let {
		title,
		value,
		onchoose
	}: {
		title: string;
		/** The setting's value. */
		value: string;
		onchoose: (value: string) => void;
	} = $props();

	const titleId = 'link-sprite-dialog-title';

	/** Every tag with how many sprites have it, most common first. */
	const tags: [string, number][] = [];
	const counts: Record<string, number> = {};
	for (const sprite of curatedSprites) {
		for (const tag of sprite.tags) counts[tag] = (counts[tag] ?? 0) + 1;
	}
	for (const entry of Object.entries(counts)) tags.push(entry);
	tags.sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));

	let dialog = $state<HTMLDialogElement>();
	let fileInput = $state<HTMLInputElement>();
	let open = $state(false);
	let query = $state('');
	let tag = $state<string | null>(null);
	/** Whether the grid has scrolled since the mouse last moved. */
	let scrolled = $state(false);
	/** Why the last picked file was rejected. */
	let error = $state<string | null>(null);

	/**
	 * The curated sprites that have the chosen tag and whose name and author contain every word of the
	 * query. Without a tag or query, all of them, after the vanilla sprite.
	 */
	const sprites = $derived.by(() => {
		const words = query.toLowerCase().split(/\s+/);
		const sprites = query.trim() || tag ? [] : [vanillaSprite];
		for (const sprite of curatedSprites) {
			if (tag && !sprite.tags.includes(tag)) continue;
			const text = `${sprite.name} ${sprite.author}`.toLowerCase();
			if (words.every((word) => text.includes(word))) sprites.push(sprite);
		}
		return sprites;
	});

	export async function show() {
		query = '';
		tag = null;
		error = null;
		open = true;
		await tick(); // Render the search input before showModal() sets focus.
		dialog!.showModal();
	}

	function choose(value: string) {
		onchoose(value);
		dialog!.close();
	}

	async function pickFile(input: HTMLInputElement) {
		const file = input.files?.[0];
		input.value = ''; // allow picking the same file again
		if (!file) return;
		error = null;
		try {
			await localSprite.select(file);
			choose('custom');
		} catch (e) {
			error = e instanceof Error ? e.message : 'Couldn’t read that file. Please try again.';
		}
	}

	/** Give text a tooltip if it is cut off. */
	function updateTooltip(event: MouseEvent & { currentTarget: HTMLElement }) {
		const text = event.currentTarget;
		text.title = text.scrollWidth > text.clientWidth ? text.textContent : '';
	}
</script>

<!-- Escape, Close or a click on the backdrop closes it. -->
<dialog
	bind:this={dialog}
	class="sprite-dialog"
	aria-labelledby={titleId}
	onclose={() => (open = false)}
	onclick={(e) => {
		if (e.target === dialog) dialog.close();
	}}
>
	<!-- Only while open, so that the page doesn't load the previews before they are needed. -->
	{#if open}
		<div class="contents">
			<div class="d-flex align-items-center px-3 py-2 border-bottom">
				<h2 id={titleId} class="h5 fw-bold mb-0 me-auto">{title}</h2>
				<button type="button" class="btn-close" aria-label="Close" onclick={() => dialog?.close()}
				></button>
			</div>
			<div class="filters px-3 py-2">
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="search"
					autofocus
					class="form-control form-control-sm"
					placeholder="Search by name or author"
					aria-label="Search by name or author"
					bind:value={query}
				/>
				<TagFilter {tags} bind:value={tag} />
			</div>
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<div
				class="grid px-3 pb-2"
				class:scrolled
				onscroll={() => (scrolled = true)}
				onmousemove={() => (scrolled = false)}
			>
				{#each sprites as sprite (sprite.value)}
					<button
						type="button"
						class="cell"
						class:selected={sprite.value === value}
						aria-pressed={sprite.value === value}
						onclick={() => choose(sprite.value)}
					>
						<SpritePreview {sprite} scale={3} />
						<span class="name">{sprite.name}</span>
						{#if sprite.author}
							<!-- svelte-ignore a11y_no_static_element_interactions -->
							<span class="author text-truncate" onmouseenter={updateTooltip}>{sprite.author}</span>
						{/if}
					</button>
				{:else}
					<div class="none text-body-secondary">No matching sprites.</div>
				{/each}
			</div>
			<div class="d-flex flex-wrap align-items-center gap-2 px-3 py-2 border-top">
				<button
					type="button"
					class="btn btn-outline-secondary btn-sm"
					onclick={() => fileInput!.click()}
				>
					<i class="bi bi-folder2-open me-1"></i>
					Choose my own from file
				</button>
				<input
					bind:this={fileInput}
					type="file"
					accept=".zspr"
					hidden
					onchange={(event) => pickFile(event.currentTarget)}
				/>
				{#if error}
					<span class="small text-danger" role="alert">{error}</span>
				{/if}
			</div>
		</div>
	{/if}
</dialog>

<style>
	/* A fixed height, so that it doesn't jump as filters change the number of rows. */
	.sprite-dialog {
		cursor: auto;
		width: min(54rem, calc(100vw - 2rem));
		max-width: none;
		height: min(52rem, calc(100dvh - 2rem));
		max-height: none;
		padding: 0;
		border: 1px solid var(--bs-border-color);
		border-radius: 0.6rem;
		background: var(--bs-body-bg);
		color: var(--bs-body-color);
		overflow: hidden;
	}

	.sprite-dialog::backdrop {
		background: rgb(0 0 0 / 0.55);
	}

	.contents {
		display: flex;
		flex-direction: column;
		height: 100%;
	}

	.filters {
		display: grid;
		grid-template-columns: 1fr minmax(0, 15rem);
		gap: 0.5rem;
	}

	@media (max-width: 575.98px) {
		.filters {
			grid-template-columns: 1fr;
		}
	}

	.grid {
		flex: 1;
		display: grid;
		/* As many columns as fit, up to 6. */
		grid-template-columns: repeat(auto-fill, minmax(max(6.5rem, 100% / 6.5), 1fr));
		align-content: start;
		overflow-y: auto;
		overscroll-behavior-x: none; /* no sideways bounce */
	}

	.cell {
		display: flex;
		flex-direction: column;
		align-items: center;
		min-width: 0;
		padding: 0.5rem 0.25rem;
		border: 1px solid transparent;
		border-radius: 0.35rem;
		background: none;
		color: inherit;
		line-height: 1.25;
	}

	/* Sprites that scroll under a still mouse are not highlighted and don't walk. */
	.grid:not(.scrolled) .cell:hover {
		background: var(--bs-secondary-bg);
	}

	.grid.scrolled :global(.frame) {
		animation: none;
	}

	.grid .cell.selected,
	.grid .cell.selected:hover {
		border-color: var(--bs-primary);
		background: rgba(var(--bs-primary-rgb), 0.15);
	}

	.name {
		max-width: 100%;
		margin-top: 0.35rem;
		overflow-wrap: anywhere;
	}

	.author {
		max-width: 100%;
		font-size: 0.875rem;
		opacity: 0.65;
	}

	.none {
		grid-column: 1 / -1;
		padding: 0.5rem 0;
	}
</style>
