<script lang="ts">
	import { resolve } from '$app/paths';
	import type { SeedMetadata } from '$lib/seed';
	import type { Scope, SettingsStore } from './store.svelte';
	import { getAt, type Path, type Value } from './tree';

	let {
		store,
		generated = false,
		seed = null,
		seedMetadata,
		warnings = [],
		onreuse,
		onjump,
		onjumpsubsection,
		onsave
	}: {
		store: SettingsStore;
		/** True once a game exists for these settings (the settings are locked). */
		generated?: boolean;
		seed?: string | null;
		seedMetadata: SeedMetadata | null;
		/** Settings combinations that can be generated but don't have their intended effect. */
		warnings?: string[];
		/** Start a new game from these settings. */
		onreuse: () => void;
		/** Scroll to a setting (the page also clears the search and opens its subsection). */
		onjump: (path: Path) => void;
		/** Scroll to a subsection. */
		onjumpsubsection: (id: string) => void;
		/** Save the settings as a preset (see PresetManager's `save`). */
		onsave: () => void;
	} = $props();

	let copied = $state(false);

	const presetName = $derived(store.presetName);
	/** The selected preset, if it is one of the player's own (saving goes into it). */
	const mine = $derived(store.userPreset(store.selectedId));
	/** Changes from the selected preset, plus a seed's replaced root preset. */
	const changeCount = $derived(store.changeCount + (store.isSeedReplaced ? 1 : 0));
	/** On a seed's page, the seed's own values, tweaks and drift, which their sections list whatever is selected. */
	const seedLayers = $derived(store.seedLayers);

	type Group = { scope?: Scope; title: string; paths: Path[]; showPreset: boolean };

	/**
	 * Settings grouped by scope: the root's own settings (untitled), then each child scope that has settings
	 * here or has a preset selection to show. The root shows its preset when `rootPreset` is set.
	 */
	function groupByScope(paths: Path[], scopesWithPresets: Scope[], rootPreset = false): Group[] {
		const groups: Group[] = [{ title: '', paths: [], showPreset: rootPreset }];
		for (const scope of store.model.scopes) {
			groups.push({ scope, title: `${scope.label}:`, paths: [], showPreset: scopesWithPresets.includes(scope) });
		}
		for (const path of paths) {
			const scope = store.scopeOf(path);
			groups[scope ? store.model.scopes.indexOf(scope) + 1 : 0].paths.push(path);
		}
		const out: Group[] = [];
		for (const g of groups) if (g.paths.length || g.showPreset) out.push(g);
		return out;
	}

	const changeGroups = $derived(groupByScope(store.changedPaths, store.pickedScopes, store.isSeedReplaced));
	const tweakGroups = $derived(
		seedLayers ? groupByScope(seedLayers.tweaks.paths, seedLayers.tweaks.scopes) : groupByScope(store.tweakedPaths, [])
	);
	const driftGroups = $derived(seedLayers ? groupByScope(seedLayers.drift.paths, seedLayers.drift.scopes) : []);
	const tweakCount = $derived(seedLayers ? store.seedTweakCount : store.tweakedPaths.length);

	/** A tweak's value as text: on a seed's page, the seed's own value. */
	function tweakValue(path: Path): string {
		return seedLayers ? store.display(path, getAt(seedLayers.values, path) as Value) : store.display(path);
	}
	/** Folded or unfolded by hand; otherwise open only while there are no unsaved changes, so those stand out. */
	let tweaksOpenByHand = $state<boolean | null>(null);
	const tweaksOpen = $derived(tweaksOpenByHand ?? changeCount === 0);
	let driftOpen = $state(false);

	/** The subsection a scope's preset picker is in. */
	function subsectionOfScope(scopeId: string): string {
		for (const c of Object.values(store.controls)) if (c.path[0] === scopeId && c.subsectionId) return c.subsectionId;
		return scopeId;
	}

	async function copyLink() {
		if (!seed) return;
		await navigator.clipboard.writeText(`${location.origin}${resolve('/seed/[name]', { name: seed })}/`);
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}
</script>

{#snippet tweakChips(groups: Group[])}
	{#each groups as g (g.title)}
		{#if g.title}<div class="tweak-group">{g.title}</div>{/if}
		<div class="chips mb-2">
			{#if g.showPreset && g.scope}
				{@const scope = g.scope}
				<button type="button" class="chip tweak" onclick={() => onjumpsubsection(subsectionOfScope(scope.id))}>
					Preset: <strong>{seedLayers ? seedLayers.scopeLabels[scope.id] : store.selectedScopePreset(scope).label}</strong>
				</button>
			{/if}
			{#each g.paths as path (path.join('/'))}
				<button type="button" class="chip tweak" onclick={() => onjump(path)}>
					{store.label(path)}: <strong>{tweakValue(path)}</strong>
				</button>
			{/each}
		</div>
	{/each}
{/snippet}

<aside id="summary-panel" class="summary card">
	<div class="card-body">
		{#if generated}
			<div class="small mb-2">
				<div><strong>Seed</strong> <code class="seed">{seed}</code></div>
				{#if seedMetadata}
					{@const generatedAt = new Date(seedMetadata.generated_at)}
					<div class="small">
						Generated:
						<time datetime={seedMetadata.generated_at}>
							{generatedAt.toDateString()}
							{generatedAt.toLocaleTimeString('en-US', { hourCycle: 'h23', timeZoneName: 'short' })}
						</time>
					</div>
					<div class="small text-break">
						Version:
						{#if seedMetadata.generator_commit}
							<a
								href="https://github.com/blkerby/z3-map-rando/commit/{seedMetadata.generator_commit}"
								target="_blank"
								rel="noreferrer"
							>
								{seedMetadata.generator_version}
							</a>
						{:else}
							{seedMetadata.generator_version}
						{/if}
					</div>
				{/if}
			</div>
		{:else}
			<h2 class="h6 fw-bold mb-2">Generation settings</h2>
		{/if}

		<div class="small mb-2 text-body-secondary">
			{#if changeCount}
				{#if store.seed}
					{changeCount} change{changeCount === 1 ? '' : 's'} from this seed
				{:else}
					{changeCount} change{changeCount === 1 ? '' : 's'} from <strong>{presetName}</strong>
				{/if}
			{:else if generated && store.seed}
				Based on <strong>{store.seedPresetLabel}</strong>
			{:else}
				Matches <strong>{presetName}</strong>
			{/if}
		</div>

		{#if changeCount}
			{#each changeGroups as g (g.title)}
				{#if g.title}<div class="tweak-group">{g.title}</div>{/if}
				<div class="chips mb-2">
					{#if g.showPreset && g.scope}
						{@const scope = g.scope}
						<button type="button" class="chip" onclick={() => onjumpsubsection(subsectionOfScope(scope.id))}>
							Preset: <strong>{store.selectedScopePreset(scope).label}</strong>
						</button>
					{:else if g.showPreset}
						<span class="chip">Preset: <strong>{presetName}</strong></span>
					{/if}
					{#each g.paths as path (path.join('/'))}
						<button type="button" class="chip" onclick={() => onjump(path)}>
							{store.label(path)}: <strong>{store.display(path)}</strong>
						</button>
					{/each}
				</div>
			{/each}
			<button type="button" class="btn btn-link btn-sm p-0 mb-3" onclick={onsave}>
				<!-- No space after the icon, so the underline starts at the text. -->
				<i class="bi bi-floppy me-2"></i>{mine ? `Save to “${mine.name}”` : 'Save as preset…'}
			</button>
		{/if}

		{#each warnings as warning (warning)}
			<div class="alert alert-warning small py-1 px-2 mb-2" role="status">{warning}</div>
		{/each}

		{#if tweakCount}
			<button type="button" class="tweaks-toggle" aria-expanded={tweaksOpen} onclick={() => (tweaksOpenByHand = !tweaksOpen)}>
				<i class="bi" class:bi-chevron-down={tweaksOpen} class:bi-chevron-right={!tweaksOpen}></i>
				{#if seedLayers && changeCount}
					{tweakCount} seed tweak{tweakCount === 1 ? '' : 's'} from <strong>{seedLayers.baseLabel}</strong>
				{:else}
					{tweakCount} tweak{tweakCount === 1 ? '' : 's'}{#if !store.seed}{' '}from <strong>{store.basePreset.label}</strong>{/if}
				{/if}
			</button>
			{#if tweaksOpen}{@render tweakChips(tweakGroups)}{/if}
		{/if}

		{#if seedLayers && store.seedDriftCount}
			{@const n = store.seedDriftCount}
			<button type="button" class="tweaks-toggle" aria-expanded={driftOpen} onclick={() => (driftOpen = !driftOpen)}>
				<i class="bi" class:bi-chevron-down={driftOpen} class:bi-chevron-right={!driftOpen}></i>
				{n} difference{n === 1 ? '' : 's'} from current <strong>{seedLayers.baseLabel}</strong>
			</button>
			{#if driftOpen}{@render tweakChips(driftGroups)}{/if}
		{/if}

		{#if generated}
			<div class="d-grid gap-2 mt-3">
				<button type="button" class="btn btn-primary" onclick={copyLink}>
					<i class="bi bi-link-45deg"></i>
					{copied ? 'Copied!' : 'Copy seed link'}
				</button>
				<button type="button" class="btn btn-outline-secondary btn-sm" onclick={onreuse}>
					<i class="bi bi-arrow-repeat"></i>
					Use these settings again
				</button>
			</div>
		{/if}
	</div>
</aside>

<style>
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem;
	}

	.chip {
		border: 1px solid var(--bs-border-color);
		/* Buttons center their text; long chips wrap, so keep the lines left-aligned. */
		border-radius: 0.9rem;
		padding: 0.1rem 0.6rem;
		background: var(--bs-body-bg);
		color: var(--bs-body-color);
		font-size: 0.78rem;
		text-align: left;
	}

	.chip:hover {
		border-color: var(--bs-primary);
	}

	/* Fainter than a change, like the tweaked rows. */
	.chip.tweak {
		opacity: 0.8;
		border-style: dashed;
	}

	.tweaks-toggle {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		margin-bottom: 0.4rem;
		padding: 0;
		border: 0;
		background: none;
		color: var(--bs-secondary-color);
		font-size: 0.875rem;
		text-align: left;
	}

	.tweak-group {
		margin-bottom: 0.25rem;
		font-size: 0.78rem;
		color: var(--bs-secondary-color);
	}

	.seed {
		font-size: 0.9rem;
		letter-spacing: 0.05em;
		user-select: all;
	}
</style>
