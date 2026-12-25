<script lang="ts">
	import type { Snippet } from 'svelte';
	import HelpDialog from './HelpDialog.svelte';
	import { getParentKey, getStore, getSubsectionId, setParentKey } from './context';
	import { narrow } from './narrow';
	import { getAt, pathKey, type Path, type Value } from './tree';

	// The frame shared by every setting component: label, help, reset, shading, and registration with the
	// store (which is how the summary panel and search know about the setting).
	let {
		path,
		label,
		help,
		notes,
		badge,
		icon,
		format,
		labelFor,
		control,
		nested,
		wrap = false,
		onreset = () => store.reset(path)
	}: {
		path: Path;
		label: string;
		/** Longer explanation (any markup), shown in a modal opened from the info button. */
		help?: Snippet;
		/** Short descriptor shown in small text under the label. Searchable. */
		notes?: string;
		/** Small tag next to the label, e.g. a difficulty. */
		badge?: string;
		/** URL of a 16×16 pixel-art icon shown before the label; null holds its place empty, keeping labels aligned. */
		icon?: string | null;
		format: (value: Value) => string;
		/** Id of a switch the label toggles. */
		labelFor?: string;
		control: Snippet;
		/** Rows shown indented underneath (e.g. options of a toggle), outside this row's shading and hover. */
		nested?: Snippet;
		/** Put the control beneath the label when they don't fit side by side. */
		wrap?: boolean;
		/** Reset the setting to the value the selected presets give. */
		onreset?: () => void;
	} = $props();

	const store = getStore();
	const subsectionId = getSubsectionId();
	const parentKey = getParentKey();
	// svelte-ignore state_referenced_locally
	setParentKey(pathKey(path));

	const info = $derived({ path, label, notes, subsectionId, parentKey, format });
	$effect(() => store.register(info));

	const changed = $derived(store.isChanged(path));
	/** One of the selected preset's tweaks (shaded cyan, unlike the green of an unsaved change). */
	const tweaked = $derived(store.isTweaked(path));
	/** Differs from the preset only because presets or settings changed since the seed was generated (shaded gray). */
	const drifted = $derived(store.isDrifted(path));

	let helpDialog = $state<HelpDialog>();
</script>

<!-- A switch's row is one big target for it: a click anywhere that isn't on another control (or on
     the label or switch, which handle themselves) toggles it. Keyboard users have the switch itself. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
	class="setting-row"
	id={store.elementId(path)}
	class:changed
	class:tweaked
	class:drifted
	class:wrap
	class:clickable={labelFor && !store.locked}
	class:locked={labelFor && store.locked}
	hidden={!store.matches(info) && !store.matchesNested(path)}
	data-lockable={labelFor ? '' : undefined}
	onclick={(e) => {
		if (labelFor && (e.target as Element).closest('[data-lockable]') === e.currentTarget) document.getElementById(labelFor)?.click();
	}}
>
	<div class="left">
		<div class="label-col">
			{#if help}
				<button type="button" class="btn btn-link btn-sm p-0 help" data-lockable="false" aria-label="Help: {label}" onclick={() => helpDialog?.show()}>
					<i class="bi bi-info-circle"></i>
				</button>
			{/if}
			{#if icon !== undefined}
				<span class="icon">{#if icon !== null}<img src={icon} alt="" />{/if}</span>
			{/if}
			<label class="label" for={labelFor} data-lockable={labelFor ? '' : undefined}>{label}</label>
			<!-- Left out on narrow screens for room: the setting's own control can put it back. -->
			{#if changed && !store.locked && !narrow.current}
				<button
					type="button"
					class="btn btn-link btn-sm p-0 reset"
					title={`Reset to ${format(getAt(store.applied, path) as Value)}`}
					aria-label="Reset {label}"
					onclick={onreset}
				>
					<i class="bi bi-arrow-counterclockwise"></i>
				</button>
			{/if}
		</div>
		<!-- The name needs the room, so the tag goes on a small second line. -->
		{#if badge}<div class="badge-sub">{badge}</div>{/if}
		{#if notes}<div class="notes">{notes}</div>{/if}
	</div>

	<div class="control-col">
		<div data-lockable class:switch-wrap={labelFor}>{@render control()}</div>
	</div>

	{#if help}
		<HelpDialog bind:this={helpDialog} id="{store.elementId(path)}-help-title" title={label}>{@render help()}</HelpDialog>
	{/if}
</div>
{#if nested}
	<div class="nested">{@render nested()}</div>
{/if}

<style>
	/* Label on the left, control on the right. */
	.setting-row {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		align-items: start;
		gap: 0.5rem;
		--pad-y: 0.45rem;
		padding: var(--pad-y) 0.5rem;
		/* Bleed out by the padding so the tint doesn't hug the text and the layout doesn't shift. */
		margin-inline: -0.5rem;
		position: relative;
		cursor: default;
	}

	.setting-row.clickable {
		cursor: pointer;
	}

	.setting-row.locked {
		cursor: not-allowed;
	}

	.setting-row[hidden] {
		display: none;
	}

	.setting-row.changed {
		background-color: rgba(var(--bs-success-rgb), 0.15);
	}

	/* Cyan rather than green, so it reads as distinct from a change rather than a fainter one. */
	.setting-row.tweaked {
		background-color: rgba(var(--bs-info-rgb), 0.15);
	}

	.setting-row.drifted {
		background-color: rgba(var(--bs-secondary-rgb), 0.15);
	}

	/* Hover highlight, connecting the label with its control (for switch rows, also showing the row is one
	   big click target), as an image layer so it stacks on top of any change/tweak shading. */
	.setting-row:hover {
		background-image: linear-gradient(rgba(var(--bs-emphasis-color-rgb), 0.05), rgba(var(--bs-emphasis-color-rgb), 0.05));
	}

	/* The control sits beside the label if both fit at full width, else beneath it, shrinking to fit. */
	.setting-row.wrap {
		display: flex;
		flex-wrap: wrap;
	}

	.wrap .left {
		flex: 1 0 auto;
	}

	/* Center Bootstrap's small controls (1.5em at 0.875rem, plus 0.5rem padding and borders) on the 1.5rem
	   label line. They stay within the row's padding, so rows keep their spacing. The button group is
	   inline, so it is also taken off the text baseline. */
	.control-col :global(:is(.form-control-sm, .form-select-sm, .btn-group)) {
		margin-block: calc(-0.15625rem - var(--bs-border-width));
		vertical-align: top;
	}

	.label-col {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		min-width: 0;
	}

	/* Never cut a name off: long ones wrap (or, for one unbroken word, break) inside their cell. */
	.label {
		font-weight: 500;
		overflow-wrap: anywhere;
	}

	/* 2.25 times the art's size. The negative margin keeps the row's height set by its label, so the icon
	   extends into the row's padding. */
	.icon {
		flex: none;
		width: 36px;
		height: 36px;
		margin-block: -6px;
	}

	.icon img {
		display: block;
		width: 100%;
		height: 100%;
		image-rendering: pixelated;
	}

	/* The containing block for the help button's click area, full height so that area can span the row. */
	.left {
		position: relative;
		min-width: 0;
		align-self: stretch;
	}

	.notes {
		font-size: 0.78rem;
		line-height: 1.25;
		opacity: 0.7;
	}

	.badge-sub {
		font-size: 0.7rem;
		line-height: 1.1;
		opacity: 0.65;
	}

	/* Borderless, so the button is just its 1em icon (which the click area's width relies on). */
	.help {
		border: 0;
		opacity: 0.5;
		font-size: 0.85rem;
		line-height: 1;
		color: inherit;
	}

	/* The help button's click area: the whole strip left of the label, from the row's left edge to the label,
	   and from the row's top to its bottom. */
	.help::before {
		content: '';
		position: absolute;
		top: calc(-1 * var(--pad-y));
		bottom: calc(-1 * var(--pad-y));
		left: -0.5rem;
		width: calc(0.5rem + 1em + 0.4rem);
	}

	.help:hover,
	.help:focus-visible {
		opacity: 0.9;
	}

	.reset {
		margin-left: 0.25rem;
		text-decoration: none;
	}

	.control-col {
		min-width: 0;
	}

	/* Only as wide as the switch, so the space beside it is part of the row's click target. */
	.switch-wrap {
		width: fit-content;
	}

	/* A rule down the left, beneath the start of the label after the help button (as for an open
	   subsection), marks the rows that belong to this one. */
	.nested {
		margin-left: calc(0.85rem + 0.4rem + 0.25rem);
		padding-left: 0.75rem;
		border-left: 1px solid var(--bs-border-color);
	}

	/* Hidden when it shows no rows: a toggle's hidden options, or rows the search box hid. */
	.nested:not(:has(.setting-row:not([hidden], [hidden] *))) {
		display: none;
	}
</style>
