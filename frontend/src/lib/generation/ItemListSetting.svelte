<script lang="ts">
	import type { Snippet } from 'svelte';
	import SettingRow from '$lib/settings/SettingRow.svelte';
	import { getStore } from '$lib/settings/context';
	import type { Path, Value } from '$lib/settings/tree';
	import { ITEM_LABELS, getItemIcon, type ItemRecord } from './data';

	// A setting holding a list of different items, chosen from a searchable dropdown.
	let {
		path,
		label,
		help,
		items
	}: {
		path: Path;
		label: string;
		help?: Snippet;
		/** The items to choose from. The setting's list keeps their order. */
		items: ItemRecord[];
	} = $props();

	const store = getStore();
	const chosen = $derived(store.get(path) as string[]);
	const listId = $derived(`${store.elementId(path)}-list`);

	let query = $state('');
	let open = $state(false);
	/** The option highlighted by the mouse or the arrow keys. */
	let active = $state(0);
	let list = $state<HTMLDivElement>();

	/** Items not chosen yet whose label contains every word of the query. */
	const options = $derived.by(() => {
		const words = query.toLowerCase().split(/\s+/);
		return items.filter(
			(item) =>
				!chosen.includes(item.name) &&
				words.every((word) => item.label.toLowerCase().includes(word))
		);
	});

	function format(value: Value): string {
		return (value as string[]).map((name) => ITEM_LABELS[name]).join(', ') || 'None';
	}

	function add(name: string) {
		const names: string[] = [];
		for (const item of items)
			if (item.name === name || chosen.includes(item.name)) names.push(item.name);
		store.set(path, names);
		query = '';
		active = 0;
	}

	function remove(name: string) {
		store.set(
			path,
			chosen.filter((n) => n !== name)
		);
	}

	function moveActive(next: number) {
		open = true;
		active = Math.max(0, Math.min(options.length - 1, next));
		list?.children[active]?.scrollIntoView({ block: 'nearest' });
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') moveActive(open ? active + 1 : 0);
		else if (event.key === 'ArrowUp') moveActive(active - 1);
		else if (event.key === 'Enter' && open && options[active]) add(options[active].name);
		else if (event.key === 'Escape' && open) open = false;
		else return;
		event.preventDefault();
	}
</script>

<SettingRow {path} {label} {help} {format} wrap>
	{#snippet control()}
		<div class="items">
			{#each chosen as name (name)}
				{@const icon = getItemIcon(name)}
				<span class="item">
					{#if icon}<img src={icon} alt="" />{/if}
					{ITEM_LABELS[name]}
					<button
						type="button"
						class="remove"
						aria-label="Remove {ITEM_LABELS[name]}"
						disabled={store.locked}
						onclick={() => remove(name)}
					>
						<i class="bi bi-x-lg"></i>
					</button>
				</span>
			{/each}
			<!-- The list closes when focus leaves the box; its options keep focus in the box when clicked. -->
			<div class="search" onfocusout={() => (open = false)}>
				<input
					type="text"
					class="form-control form-control-sm"
					placeholder="Add item"
					aria-label={label}
					autocomplete="off"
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
					}}
					onclick={() => (open = true)}
					onfocus={() => (open = true)}
					{onkeydown}
				/>
				{#if open}
					<div
						bind:this={list}
						id={listId}
						class="dropdown-menu show w-100 py-1"
						role="listbox"
						aria-label={label}
					>
						{#each options as item, index (item.name)}
							{@const icon = getItemIcon(item.name)}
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
								onclick={() => add(item.name)}
							>
								<span class="icon"
									>{#if icon}<img src={icon} alt="" />{/if}</span
								>
								<span class="text-truncate">{item.label}</span>
							</div>
						{:else}
							<div class="dropdown-item-text px-2 text-body-secondary">No matches</div>
						{/each}
					</div>
				{/if}
			</div>
		</div>
	{/snippet}
</SettingRow>

<style>
	.items {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		align-items: center;
		gap: 0.6rem 0.4rem;
	}

	.item {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		padding: 0 0.5rem;
		border: 1px solid var(--bs-border-color);
		border-radius: 0.9rem;
		background: var(--bs-body-bg);
		font-size: 0.875rem;
	}

	img {
		width: 24px;
		height: 24px;
		image-rendering: pixelated;
	}

	.remove {
		padding: 0;
		border: 0;
		background: none;
		color: inherit;
		font-size: 0.7rem;
		opacity: 0.6;
	}

	.remove:hover:enabled,
	.remove:focus-visible {
		opacity: 1;
	}

	.remove:disabled {
		opacity: 0.3;
	}

	.search {
		position: relative;
		width: 12rem;
	}

	/* About eight options are visible; the rest scroll. */
	.dropdown-menu {
		max-height: 17rem;
		overflow-y: auto;
	}

	.dropdown-item {
		cursor: pointer;
	}

	.dropdown-item.highlighted {
		background: var(--bs-tertiary-bg);
	}

	.icon {
		display: flex;
		flex: none;
		width: 24px;
		height: 24px;
	}
</style>
