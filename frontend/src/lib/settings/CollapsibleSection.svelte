<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		id,
		title,
		icon,
		badge,
		badgeIcon,
		badgeTooltip,
		badgeVariant = 'secondary',
		onbadgeclick,
		open = $bindable(false),
		changed = false,
		actions,
		children
	}: {
		id: string;
		title: string;
		icon?: string;
		/** Small label next to the title, e.g. "Locked". */
		badge?: string;
		badgeIcon?: string;
		badgeTooltip?: string;
		badgeVariant?: 'secondary' | 'warning';
		/** Makes the badge clickable without toggling the section's open state. */
		onbadgeclick?: () => void;
		open?: boolean;
		/** Shades the header like a changed setting row, for the unsaved changes in the section's preset. */
		changed?: boolean;
		/** Controls shown at the end of the header, so they stay visible while the section is collapsed. */
		actions?: Snippet;
		children: Snippet;
	} = $props();

	let headerHeight = $state(0);
</script>

<!-- The header height is exposed so the subsections' headers can stick just beneath this one. -->
<section {id} class="section" style:--section-header-height="{headerHeight}px">
	<div class="section-top" class:changed bind:offsetHeight={headerHeight}>
		<div class="section-heading">
			<h2 class="section-title" class:has-badge={!!badge}>
				<button
					type="button"
					class="section-header"
					aria-expanded={open}
					aria-controls="{id}-body"
					onclick={() => (open = !open)}
				>
					<i class="bi bi-chevron-right chevron" class:open aria-hidden="true"></i>
					{#if icon}<i class="bi bi-{icon}" aria-hidden="true"></i>{/if}
					<span>{title}</span>
				</button>
			</h2>
			{#if badge}
				{#if onbadgeclick}
					<button
						type="button"
						class="badge rounded-pill text-bg-{badgeVariant} fw-normal badge-btn"
						title={badgeTooltip}
						onclick={onbadgeclick}
					>
						{#if badgeIcon}<i class="bi bi-{badgeIcon}" aria-hidden="true"></i>{/if}
						{badge}
					</button>
				{:else}
					<span class="badge rounded-pill text-bg-{badgeVariant} fw-normal" title={badgeTooltip}>
						{#if badgeIcon}<i class="bi bi-{badgeIcon}" aria-hidden="true"></i>{/if}
						{badge}
					</span>
				{/if}
			{/if}
		</div>
		{#if actions}
			<div class="section-actions">{@render actions()}</div>
		{/if}
	</div>
	<!-- Kept mounted (just hidden) so expanders and scroll state survive collapsing. -->
	<div id="{id}-body" class="section-body" hidden={!open}>
		{@render children()}
	</div>
</section>

<style>
	.section {
		margin-bottom: 1.25rem;
	}

	/* Stays in view while scrolling through the section's body. Bled out like a setting row, so its tint
	   spans the same width as the rows'. */
	.section-top {
		padding-inline: 0.5rem;
		margin-inline: -0.5rem;
		position: sticky;
		top: 0;
		z-index: 2;
		/* The tint is translucent, so it is layered over the opaque background. */
		--tint: transparent;
		background: linear-gradient(var(--tint), var(--tint)) var(--bs-body-bg);
		display: flex;
		align-items: center;
		border-bottom: 1px solid var(--bs-border-color);
	}

	/* Each sticky header is its own stacking context, so one with an open menu is raised above the later
	   sections' headers, which the menu may overhang. */
	.section-top:has(:global([aria-haspopup='menu'][aria-expanded='true'])) {
		z-index: 3;
	}

	.section-top.changed {
		--tint: rgba(var(--bs-success-rgb), 0.15);
	}

	/* Hovering the title highlights the whole header, as for a setting row: a layer on top of any tint. */
	.section-top:has(.section-header:hover) {
		background-image:
			linear-gradient(
				rgba(var(--bs-emphasis-color-rgb), 0.05),
				rgba(var(--bs-emphasis-color-rgb), 0.05)
			),
			linear-gradient(var(--tint), var(--tint));
	}

	/* Never squeezed: when the header is out of room, the preset label is cut off instead. */
	.section-heading {
		position: relative;
		flex: 1 0 auto;
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	.section-title {
		flex: 1 0 auto;
		margin: 0;
		font-size: 1.25rem;
		font-weight: 700;
	}

	.section-title.has-badge {
		flex: 0 0 auto;
	}

	/* Shrinkable, so a long label is cut off rather than overflowing the header. */
	.section-actions {
		flex: 0 1 auto;
		min-width: 0;
		padding: 0.3rem 0.75rem;
	}

	.section-header {
		display: flex;
		align-items: center;
		gap: 0.6rem;
		width: 100%;
		padding: 0.6rem 0.5rem 0.6rem 0.25rem;
		border: 0;
		border-radius: 0.35rem;
		background: none;
		color: var(--bs-emphasis-color);
		font: inherit;
		text-align: left;
	}

	/* Stretches the click target across the whole heading row, including the space past the badge. */
	.section-header::after {
		content: '';
		position: absolute;
		inset: 0;
	}

	.chevron {
		font-size: 0.9rem;
		transition: transform 0.15s;
	}

	.chevron.open {
		transform: rotate(90deg);
	}

	/* Raised above the header's stretched click target. */
	.badge {
		position: relative;
		z-index: 1;
		font-size: 0.75rem;
	}

	.badge-btn {
		border: 0;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		gap: 0.3rem;
		padding: 0.35em 0.7em;
	}

	.badge-btn:hover {
		filter: brightness(1.1);
	}

	.section-body {
		padding-top: 1rem;
	}
</style>
