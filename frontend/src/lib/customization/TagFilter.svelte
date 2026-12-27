<script lang="ts">
	// A searchable dropdown to filter by one tag.
	let {
		tags,
		value = $bindable()
	}: {
		/** Every tag with how many sprites have it, in the order listed. */
		tags: [tag: string, count: number][];
		/** The chosen tag, or null for all. */
		value: string | null;
	} = $props();

	const listId = 'link-sprite-tags';
	const label = 'Filter by tag';
	const all = 'Filter by tag';

	let query = $state('');
	let open = $state(false);
	/** The tag highlighted by the mouse or the arrow keys. */
	let active = $state(0);
	let list = $state<HTMLDivElement>();

	const options = $derived.by(() => {
		const text = query.trim().toLowerCase();
		return tags.filter(([tag]) => tag.toLowerCase().includes(text));
	});

	function close() {
		open = false;
		query = '';
		active = 0;
	}

	function choose(tag: string) {
		value = tag;
		close();
	}

	function moveActive(next: number) {
		open = true;
		active = Math.max(0, Math.min(options.length - 1, next));
		list?.children[active]?.scrollIntoView({ block: 'nearest' });
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') moveActive(open ? active + 1 : 0);
		else if (event.key === 'ArrowUp') moveActive(active - 1);
		else if (event.key === 'Enter' && open && options[active]) choose(options[active][0]);
		else if (event.key === 'Escape' && open) close();
		else return;
		event.preventDefault();
	}
</script>

<!-- The list closes when focus leaves the box; its options keep focus in the box when clicked. -->
<div class="filter" onfocusout={close}>
	<!-- Holds only the search for a tag; the chosen tag is its placeholder. -->
	<input
		type="text"
		class="form-control form-control-sm"
		class:chosen={value && !open}
		placeholder={value ?? all}
		aria-label="{label}: {value ?? all}"
		autocomplete="off"
		spellcheck="false"
		role="combobox"
		aria-autocomplete="list"
		aria-controls={listId}
		aria-expanded={open}
		aria-activedescendant={open && options[active] ? `${listId}-${active}` : undefined}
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
	{#if value}
		<button type="button" class="clear" aria-label="Clear tag" onclick={() => (value = null)}>
			<i class="bi bi-x-lg"></i>
		</button>
	{:else}
		<i class="arrow bi bi-chevron-down" aria-hidden="true"></i>
	{/if}
	{#if open}
		<div
			bind:this={list}
			id={listId}
			class="dropdown-menu show w-100 py-1"
			role="listbox"
			aria-label={label}
		>
			{#each options as [tag, count], index (tag)}
				<!-- Options are chosen from the box's keyboard handling. -->
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<div
					id="{listId}-{index}"
					role="option"
					tabindex="-1"
					aria-selected={index === active}
					class="dropdown-item px-2"
					class:highlighted={index === active}
					onmousedown={(event) => event.preventDefault()}
					onmousemove={() => (active = index)}
					onclick={() => choose(tag)}
				>
					{tag} <span class="text-body-secondary">({count})</span>
				</div>
			{:else}
				<div class="dropdown-item-text px-2 text-body-secondary">No matches</div>
			{/each}
		</div>
	{/if}
</div>

<style>
	.filter {
		position: relative;
	}

	input {
		padding-right: 1.75rem;
		text-overflow: ellipsis;
	}

	/* The chosen tag reads as the box's text until the list opens. */
	input.chosen::placeholder {
		color: var(--bs-body-color);
		opacity: 1;
	}

	.clear,
	.arrow {
		position: absolute;
		top: 0;
		right: 0;
		display: flex;
		align-items: center;
		height: 100%;
		padding: 0 0.6rem;
		font-size: 0.7rem;
	}

	.clear {
		border: 0;
		background: none;
		color: inherit;
	}

	.arrow {
		pointer-events: none;
	}

	.dropdown-menu {
		max-height: min(17rem, 50vh);
		overflow-y: auto;
		overscroll-behavior-x: none; /* no sideways bounce */
	}

	.dropdown-item {
		cursor: pointer;
		white-space: normal;
	}

	.dropdown-item.highlighted {
		background: var(--bs-secondary-bg);
	}
</style>
