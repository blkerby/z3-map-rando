<script lang="ts" module>
	import type { RouteTarget } from '$lib/seed';

	/** A search result: a route target, or a record of something without a route. */
	export interface SearchRecord {
		/** Icon URL; null for none, or for a flag's icon. */
		icon: string | null;
		/** Whether the record is a flag, shown with a flag icon when it has no icon of its own. */
		flag: boolean;
		/** The item or flag, shown on top. */
		title: string;
		/** The location or kind, shown beneath. */
		detail: string;
		/** The target's name for the route dialog. */
		name: string;
		/** The row label, such as "Sphere 3", "No route", or empty. */
		row: string;
		/** The route target, or null when there is no route. */
		target: RouteTarget | null;
		/** Lowercase text that the search matches. */
		text: string;
	}
</script>

<script lang="ts">
	let {
		records,
		onselect
	}: {
		/** Every record, in the order results are listed. */
		records: SearchRecord[];
		onselect: (target: RouteTarget, name: string) => void;
	} = $props();

	let query = $state('');
	let open = $state(false);
	/** The result highlighted by the mouse or the arrow keys. */
	let active = $state(0);
	let list = $state<HTMLDivElement>();

	/** Records containing every word of the query. */
	const results = $derived.by(() => {
		const words = query
			.toLowerCase()
			.split(/\s+/)
			.filter((word) => word);
		const result: SearchRecord[] = [];
		if (words.length === 0) return result;
		for (const record of records) {
			if (words.every((word) => record.text.includes(word))) result.push(record);
		}
		return result;
	});

	function select(record: SearchRecord) {
		if (!record.target) return;
		open = false;
		onselect(record.target, record.name);
	}

	function moveActive(next: number) {
		active = Math.max(0, Math.min(results.length - 1, next));
		list?.children[active]?.scrollIntoView({ block: 'nearest' });
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') moveActive(active + 1);
		else if (event.key === 'ArrowUp') moveActive(active - 1);
		else if (event.key === 'Enter' && open && results[active]) select(results[active]);
		else if (event.key === 'Escape' && open) open = false;
		else return;
		event.preventDefault();
	}
</script>

<!-- The list closes when focus leaves the search box; its options keep focus in the box when clicked. -->
<div
	class="search mb-2"
	onfocusout={(event) => {
		if (!event.currentTarget.contains(event.relatedTarget as Node | null)) open = false;
	}}
>
	<input
		type="search"
		class="form-control form-control-sm"
		placeholder="Search locations, items, and flags"
		aria-label="Search for a route to a location, item, or flag"
		role="combobox"
		aria-autocomplete="list"
		aria-controls="spoiler-search-results"
		aria-expanded={open && results.length > 0}
		aria-activedescendant={open && results[active] ? `spoiler-search-${active}` : undefined}
		bind:value={query}
		oninput={() => {
			open = true;
			active = 0;
		}}
		onfocus={() => (open = true)}
		{onkeydown}
	/>
	{#if open && query.trim()}
		<div
			bind:this={list}
			id="spoiler-search-results"
			class="dropdown-menu show w-100 py-1"
			role="listbox"
			aria-label="Search results"
		>
			{#each results as record, index (index)}
				<!-- Options are chosen from the search box's keyboard handling. -->
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<div
					id="spoiler-search-{index}"
					role="option"
					tabindex="-1"
					aria-selected={index === active}
					aria-disabled={!record.target}
					class="dropdown-item d-flex align-items-center gap-2"
					class:highlighted={index === active}
					class:unavailable={!record.target}
					onmousedown={(event) => event.preventDefault()}
					onmousemove={() => (active = index)}
					onclick={() => select(record)}
				>
					<span class="icon">
						{#if record.icon}
							<img src={record.icon} alt="" />
						{:else if record.flag}
							<i class="bi bi-flag" aria-hidden="true"></i>
						{/if}
					</span>
					<span class="flex-grow-1 text-truncate">
						{record.title}
						<span class="d-block small text-body-secondary text-truncate">{record.detail}</span>
					</span>
					<span class="small text-body-secondary text-nowrap">{record.row}</span>
				</div>
			{:else}
				<div class="dropdown-item-text text-body-secondary">No matches</div>
			{/each}
		</div>
	{/if}
</div>

<style>
	.search {
		position: relative;
		max-width: 36rem;
	}

	/* About ten results are visible; the rest scroll. */
	.dropdown-menu {
		max-height: 27rem;
		overflow-y: auto;
	}

	.dropdown-item {
		cursor: pointer;
	}

	.dropdown-item.highlighted {
		background: var(--bs-tertiary-bg);
	}

	.dropdown-item.unavailable {
		cursor: default;
		opacity: 0.55;
	}

	.dropdown-item.unavailable img {
		filter: grayscale(1);
	}

	.icon {
		display: flex;
		flex: none;
		align-items: center;
		justify-content: center;
		width: 24px;
		height: 24px;
	}

	.icon img {
		width: 24px;
		height: 24px;
		image-rendering: pixelated;
	}
</style>
