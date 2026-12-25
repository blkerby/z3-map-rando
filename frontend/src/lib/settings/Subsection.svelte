<script lang="ts">
	import type { Snippet } from 'svelte';
	import HelpDialog from './HelpDialog.svelte';
	import ScopePicker from './ScopePicker.svelte';
	import { getStore, setSubsectionId } from './context';
	import { narrow } from './narrow';
	import type { Scope } from './store.svelte';

	// A subsection of settings, laid out like a setting row whose control is the scope's preset picker and
	// which holds further settings beneath it. Registers itself with the store for page navigation, and its
	// settings register as being in it, for its change count, search and jumping to a setting.
	let {
		id,
		title,
		icon,
		collapsible = false,
		collapsed = false,
		scope,
		help,
		children
	}: {
		id: string;
		title: string;
		/** bootstrap-icons suffix, e.g. "map". */
		icon?: string;
		collapsible?: boolean;
		/** A collapsible subsection starts folded. */
		collapsed?: boolean;
		/** The child scope whose preset is picked in this subsection's header. */
		scope?: Scope;
		/** Explanation of the subsection (any markup), shown in a modal opened from the info button. */
		help?: Snippet;
		children: Snippet;
	} = $props();

	const store = getStore();
	// svelte-ignore state_referenced_locally
	setSubsectionId(id);
	// svelte-ignore state_referenced_locally
	const subsection = { id, title, icon, collapsed: collapsible && collapsed };
	$effect(() => store.registerSubsection(subsection));

	const open = $derived(store.isOpen(subsection));
	// Only a collapsible subsection's header sums up its settings' state (shading, reset, change count): an
	// uncollapsible one always shows the settings themselves.
	const changes = $derived(collapsible ? store.countSubsectionChanges(id, scope) : 0);
	/** Shaded like a setting row: green for unsaved changes, else cyan for the selected preset's tweaks, else gray for a seed's drift. */
	const tweaked = $derived(collapsible && !changes && scope !== undefined && store.isScopeTweaked(scope));
	const drifted = $derived(collapsible && !changes && !tweaked && scope !== undefined && store.isScopeDrifted(scope));
	const hidden = $derived(store.query.trim() !== '' && store.countMatches(id) === 0);

	let helpDialog = $state<HelpDialog>();
</script>

<section id="{store.idPrefix}subsection-{id}" class:has-help={help} {hidden}>
	<header class:changed={changes > 0} class:tweaked class:drifted>
		{#if help}
			<button
				type="button"
				class="btn btn-link btn-sm p-0 help"
				aria-label="Help: {title}"
				onclick={() => helpDialog?.show()}
			>
				<i class="bi bi-info-circle"></i>
			</button>
		{/if}
		<h3 class="title">
			{#if collapsible}
				<button
					type="button"
					class="toggle"
					aria-expanded={open}
					aria-controls="{store.idPrefix}body-{id}"
					onclick={() => (store.opened[id] = !open)}
				>
					<i class="bi" class:bi-chevron-down={open} class:bi-chevron-right={!open}></i>
					<span>{title}</span>
					<!-- A scope's preset dropdown already shows its unsaved changes. -->
					{#if !open && changes && !scope}<span class="changes">{changes} changed</span>{/if}
				</button>
			{:else}
				{title}
			{/if}
		</h3>
		<!-- Left out on narrow screens for room: choosing the inherited preset in the dropdown does the same. -->
		{#if changes && !narrow.current}
			<!-- Bootstrap's disabled buttons ignore the pointer, so the marker goes on a wrapper. -->
			<span class="reset" data-lockable>
				<button
					type="button"
					class="btn btn-link btn-sm p-0"
					disabled={store.locked}
					title={`Undo the changes in ${title}. The other subsections are not touched.`}
					aria-label="Reset {title}"
					onclick={() => store.resetSubsection(id, scope)}
				>
					<i class="bi bi-arrow-counterclockwise"></i>
				</button>
			</span>
		{/if}
		{#if scope}
			<!-- In the header, so the preset can be seen and changed while the subsection is folded. -->
			<div class="presets">
				<ScopePicker {store} {scope} selectId="{store.idPrefix}preset-{id}" />
			</div>
		{/if}
	</header>
	<!-- Kept mounted while folded, so its settings stay known to the summary and search. -->
	<div class="content" id="{store.idPrefix}body-{id}" hidden={!open}>
		{@render children()}
	</div>
	{#if help}
		<HelpDialog bind:this={helpDialog} id="{store.idPrefix}help-{id}" {title}
			>{@render help()}</HelpDialog
		>
	{/if}
</section>

<style>
	/* Lands beneath the stuck section header. */
	section {
		scroll-margin-top: calc(var(--section-header-height, 0px) + 0.5rem);
		/* Where the toggle's chevron starts: after the help button (its 0.85rem icon) and the gap. */
		--chevron-x: 0rem;
	}

	section.has-help {
		--chevron-x: calc(0.85rem + 0.4rem);
	}

	/* Spaced and bled out like a setting row, so the help buttons and controls line up with the rows'.
	   Stays in view while scrolling through the subsection, beneath the stuck section header; the page
	   background only hides the content scrolling beneath it. */
	header {
		position: sticky;
		top: var(--section-header-height, 0px);
		z-index: 1;
		display: flex;
		align-items: center;
		gap: 0.4rem;
		padding: 0.45rem 0.5rem;
		margin-inline: -0.5rem;
		/* The tint is translucent, so it is layered over the opaque background. */
		--tint: transparent;
		background: linear-gradient(var(--tint), var(--tint)) var(--bs-body-bg);
	}

	header.changed {
		--tint: rgba(var(--bs-success-rgb), 0.15);
	}

	header.tweaked {
		--tint: rgba(var(--bs-info-rgb), 0.15);
	}

	header.drifted {
		--tint: rgba(var(--bs-secondary-rgb), 0.15);
	}

	/* Hovering the toggle (stretched over the header) highlights the whole header, as for a setting row: a
	   layer on top of any tint. */
	header:has(.toggle:hover) {
		background-image:
			linear-gradient(
				rgba(var(--bs-emphasis-color-rgb), 0.05),
				rgba(var(--bs-emphasis-color-rgb), 0.05)
			),
			linear-gradient(var(--tint), var(--tint));
	}

	/* Raised above the toggle's stretched click target. */
	.help,
	.reset,
	.presets {
		position: relative;
		z-index: 1;
	}

	/* As in a setting row: borderless, so the button is just its 1em icon. */
	.help {
		flex: none;
		border: 0;
		opacity: 0.5;
		font-size: 0.85rem;
		line-height: 1;
		color: inherit;
	}

	/* The help button's click area: the strip left of the chevron, over the header's full height. */
	.help::before {
		content: '';
		position: absolute;
		top: -0.45rem;
		bottom: -0.45rem;
		left: -0.5rem;
		width: calc(0.5rem + 1em + 0.2rem);
	}

	.help:hover,
	.help:focus-visible {
		opacity: 0.9;
	}

	/* Like a setting's label. Never squeezed: when the header is out of room, the preset label is cut off
	   instead. */
	.title {
		flex: none;
		margin: 0;
		font-size: 1rem;
		font-weight: 500;
		line-height: 1.5;
	}

	.toggle {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		padding: 0;
		border: 0;
		background: none;
		color: inherit;
		font: inherit;
		text-align: left;
	}

	/* Stretches the click target across the whole header, including the space past the title. */
	.toggle::after {
		content: '';
		position: absolute;
		inset: 0;
	}

	.changes {
		font-size: 0.75rem;
		font-weight: 400;
		opacity: 0.7;
	}

	.reset {
		flex: none;
		margin-left: 0.25rem;
	}

	.reset .btn {
		text-decoration: none;
	}

	/* At the right end, like a row's control. Shrinkable, so a long label is cut off rather than
	   overflowing the header. */
	.presets {
		flex: 0 1 auto;
		min-width: 0;
		margin-left: auto;
	}

	/* As in a setting row: the small dropdown centered on the 1.5rem title line, within the header's padding. */
	.presets :global(.form-select-sm) {
		margin-block: calc(-0.15625rem - var(--bs-border-width));
	}

	/* A rule down the left, beneath the toggle's chevron, marks the extent of an open subsection. */
	.content {
		margin-left: calc(var(--chevron-x) + 0.25rem);
		padding-left: 0.75rem;
		border-left: 1px solid var(--bs-border-color);
	}
</style>
