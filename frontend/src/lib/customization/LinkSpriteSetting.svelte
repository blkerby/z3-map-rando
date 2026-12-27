<script lang="ts">
	import previewsUrl from '$build/link_sprites/previews.png?url&no-inline';
	import linkPreview from '$lib/assets/link_preview.png';
	import SettingRow from '$lib/settings/SettingRow.svelte';
	import { getStore } from '$lib/settings/context';
	import type { Value } from '$lib/settings/tree';
	import { ATLAS_COLUMNS, curatedSprites, localSprite } from './linkSprites.svelte';

	interface SpriteOption {
		/** The setting's value: `default`, a curated sprite's ID, or `custom` for the player's own file. */
		value: string;
		name: string;
		author: string;
		/** Position in the preview atlas, for a curated sprite. */
		position?: string;
	}

	const path = ['link_sprite'];
	const label = 'Link sprite';
	const listId = 'link-sprite-list';

	const DEFAULT: SpriteOption = {
		value: 'default',
		name: 'Link (vanilla)',
		author: ''
	};
	const CHOOSE_FILE: SpriteOption = {
		value: 'custom',
		name: 'Choose my own from file',
		author: ''
	};
	const curated: SpriteOption[] = [];
	for (const [i, sprite] of curatedSprites.entries()) {
		const column = i % ATLAS_COLUMNS;
		const row = Math.floor(i / ATLAS_COLUMNS);
		curated.push({
			value: sprite.id,
			name: sprite.name,
			author: sprite.author,
			position: `calc(${-column} * var(--width)) calc(${-row} * var(--height))`
		});
	}

	const store = getStore();
	const selected = $derived(findSprite(store.get(path)));

	let query = $state('');
	const searching = $derived(query.trim() !== '');
	let open = $state(false);
	/** The option highlighted by the mouse or the arrow keys. */
	let active = $state(0);
	/** Why the last picked file was rejected. */
	let error = $state<string | null>(null);
	let list = $state<HTMLDivElement>();
	let fileInput = $state<HTMLInputElement>();

	/**
	 * The curated sprites whose name and author contain every word of the query. Without a query, all of
	 * them, after the two fixed options.
	 */
	const options = $derived.by(() => {
		const words = query.toLowerCase().split(/\s+/);
		const options = searching ? [] : [DEFAULT, CHOOSE_FILE];
		for (const sprite of curated) {
			const text = `${sprite.name} ${sprite.author}`.toLowerCase();
			if (words.every((word) => text.includes(word))) options.push(sprite);
		}
		return options;
	});

	/** The sprite a value selects, as shown while the list is closed. */
	function findSprite(value: Value): SpriteOption {
		if (value === 'custom') {
			const sprite = localSprite.sprite;
			return {
				value,
				name: sprite ? sprite.name || 'Unnamed sprite' : 'No file chosen',
				author: sprite?.author ?? ''
			};
		}
		return curated.find((sprite) => sprite.value === value) ?? DEFAULT;
	}

	function close() {
		open = false;
		query = '';
		active = 0;
	}

	function choose(option: SpriteOption) {
		close();
		if (option === CHOOSE_FILE) {
			fileInput!.click();
			return;
		}
		error = null;
		store.set(path, option.value);
	}

	async function pickFile(input: HTMLInputElement) {
		const file = input.files?.[0];
		input.value = ''; // allow picking the same file again
		if (!file) return;
		error = null;
		try {
			await localSprite.select(file);
			store.set(path, 'custom');
		} catch (e) {
			error = e instanceof Error ? e.message : 'Couldn’t read that file. Please try again.';
		}
	}

	/** Give a name a tooltip if it is cut off. */
	function updateTooltip(event: MouseEvent & { currentTarget: HTMLElement }) {
		const text = event.currentTarget;
		text.title = text.scrollWidth > text.clientWidth ? text.textContent : '';
	}

	function moveActive(next: number) {
		open = true;
		active = Math.max(0, Math.min(options.length - 1, next));
		list?.children[active]?.scrollIntoView({ block: 'nearest' });
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') moveActive(open ? active + 1 : 0);
		else if (event.key === 'ArrowUp') moveActive(active - 1);
		else if (event.key === 'Enter' && open && options[active]) choose(options[active]);
		else if (event.key === 'Escape' && open) close();
		else return;
		event.preventDefault();
	}
</script>

{#snippet preview(option: SpriteOption)}
	<span class="preview" aria-hidden="true">
		{#if option.position}
			<span
				class="atlas"
				style:background-image="url({previewsUrl})"
				style:background-position={option.position}
				style:background-size="calc({ATLAS_COLUMNS} * var(--width)) auto"
			></span>
		{:else if option === DEFAULT}
			<img src={linkPreview} alt="" />
		{:else if option === CHOOSE_FILE}
			<i class="bi bi-folder2-open"></i>
		{:else if option.value === 'custom' && localSprite.previewUrl}
			<img src={localSprite.previewUrl} alt="" />
		{:else}
			<i class="bi bi-person"></i>
		{/if}
	</span>
{/snippet}

<SettingRow {path} {label} format={(value) => findSprite(value).name} wrap>
	{#snippet help()}
		<p>The sprite used for Link. Search the list by the sprite's name or by its author.</p>
		<p>
			To use a sprite that isn’t listed, select “Choose my own from file” and pick a <code
				>.zspr</code
			> file.
		</p>
	{/snippet}
	{#snippet control()}
		<!-- The list closes when focus leaves the box; its options keep focus in the box when clicked. -->
		<div class="combo" onfocusout={close}>
			<label class="form-control box">
				<!-- A search takes the place of the selected sprite. -->
				{#if searching}
					<span class="preview" aria-hidden="true"><i class="bi bi-search"></i></span>
				{:else}
					{@render preview(selected)}
				{/if}
				<span class="text">
					<!-- Holds only the search, so typing always starts a new one; the selected name is its placeholder. -->
					<input
						type="text"
						class:open
						placeholder={selected.name}
						title={selected.name}
						aria-label="{label}: {selected.name}"
						autocomplete="off"
						spellcheck="false"
						role="combobox"
						aria-autocomplete="list"
						aria-controls={listId}
						aria-expanded={open}
						aria-activedescendant={open && options[active] ? `${listId}-${active}` : undefined}
						disabled={store.locked}
						bind:value={query}
						oninput={() => {
							open = true;
							active = 0;
							list?.scrollTo(0, 0);
						}}
						onclick={() => (open = true)}
						onfocus={() => (open = true)}
						{onkeydown}
					/>
					{#if selected.author && !searching}
						<span class="small text-body-secondary text-truncate">{selected.author}</span>
					{/if}
				</span>
				<i class="bi bi-chevron-down small" aria-hidden="true"></i>
			</label>
			{#if open}
				<div
					bind:this={list}
					id={listId}
					class="dropdown-menu show w-100 py-1"
					role="listbox"
					aria-label={label}
				>
					{#each options as option, index (option.value)}
						<!-- Options are chosen from the box's keyboard handling. -->
						<!-- svelte-ignore a11y_click_events_have_key_events -->
						<div
							id="{listId}-{index}"
							role="option"
							tabindex="-1"
							aria-selected={index === active}
							class="dropdown-item d-flex align-items-center gap-2 px-2"
							class:highlighted={index === active}
							onmousedown={(event) => event.preventDefault()}
							onmousemove={() => (active = index)}
							onclick={() => choose(option)}
						>
							{@render preview(option)}
							<span class="text">
								<!-- svelte-ignore a11y_no_static_element_interactions -->
								<span class="text-truncate" onmouseenter={updateTooltip}>{option.name}</span>
								{#if option.author}
									<span class="small text-body-secondary text-truncate">{option.author}</span>
								{/if}
							</span>
						</div>
					{:else}
						<!-- DRAFT: -->
						<div class="dropdown-item-text px-2 text-body-secondary">No matches</div>
					{/each}
				</div>
			{/if}
		</div>
		<input
			bind:this={fileInput}
			type="file"
			accept=".zspr"
			hidden
			onchange={(event) => pickFile(event.currentTarget)}
		/>
		{#if error}
			<div class="error small text-danger mt-1" role="alert">{error}</div>
		{/if}
	{/snippet}
</SettingRow>

<style>
	/* The width of the heart color picker beneath. */
	.combo {
		position: relative;
		width: 306px;
		max-width: 100%;
	}

	.box {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		padding: 0.25rem 0.5rem;
	}

	.box:focus-within {
		border-color: var(--bs-primary);
		box-shadow: 0 0 0 0.25rem rgba(var(--bs-primary-rgb), 0.25);
	}

	.text {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-width: 0;
		line-height: 1.3;
	}

	input {
		width: 100%;
		padding: 0;
		border: 0;
		outline: 0;
		background: none;
		color: inherit;
		text-overflow: ellipsis;
	}

	/* The selected name reads as the box's text until the list opens for a search. */
	input::placeholder {
		color: inherit;
		opacity: 1;
	}

	input.open::placeholder {
		opacity: 0.5;
	}

	/* Twice the previews' size of 16x24 pixels. */
	.preview {
		--width: 32px;
		--height: 48px;
		display: flex;
		flex: none;
		align-items: center;
		justify-content: center;
		width: var(--width);
		height: var(--height);
		font-size: 1.25rem;
	}

	.atlas,
	.preview img {
		width: 100%;
		height: 100%;
		image-rendering: pixelated;
	}

	/* About seven options are visible; the rest scroll. */
	.dropdown-menu {
		max-height: 25rem;
		overflow-y: auto;
	}

	.dropdown-item {
		cursor: pointer;
	}

	.dropdown-item.highlighted {
		background: var(--bs-tertiary-bg);
	}

	.error {
		max-width: 306px;
	}
</style>
