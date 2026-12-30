<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { loadBrowser } from '$lib/browser';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import CustomizationSettings from '$lib/customization/CustomizationSettings.svelte';
	import { localSprite } from '$lib/customization/linkSprites.svelte';
	import { customizationModel } from '$lib/customization/model';
	import GenerationSettings from '$lib/generation/GenerationSettings.svelte';
	import { ITEM_LABELS, GENERATION_PRESETS_KEY, countPool, countStartingItems, generationModel, listMissingFirstStepItems } from '$lib/generation/data';
	import CollapsibleSection from '$lib/settings/CollapsibleSection.svelte';
	import CustomizationPanel from '$lib/settings/CustomizationPanel.svelte';
	import PresetManager from '$lib/settings/PresetManager.svelte';
	import SettingsProvider from '$lib/settings/SettingsProvider.svelte';
	import SummaryPanel from '$lib/settings/SummaryPanel.svelte';
	import SpoilerList from '$lib/spoiler/SpoilerList.svelte';
	import { SearchState } from '$lib/settings/search.svelte';
	import { StaleError, fetchApi } from '$lib/api';
	import { REVISION, processDocument, type SettingsIssue } from '$lib/settings/processing';
	import { SettingsStore, type Draft, type SeedSettings } from '$lib/settings/store.svelte';
	import { cloneTree, pathKey, type Path, type Tree } from '$lib/settings/tree';
	import { downloadRom, generateGame, type SeedMetadata } from '$lib/seed';
	import { useRomStore } from '$lib/rom/store.svelte';
	import Toast from '$lib/Toast.svelte';
	import buildId from '$build/build-id?raw';

	let {
		seed = null
	}: {
		/** The generated game to show (settings locked), or null to configure a new one. */
		seed?: string | null;
	} = $props();


	// The top-level preset controls, which the side panels' Save buttons go through.
	let generationPresets = $state<PresetManager>();
	let customizationPresets = $state<PresetManager>();

	// One search box filters both stores.
	const search = new SearchState();
	const generationStore = new SettingsStore(generationModel, 'gen-', search);
	const customizationStore = new SettingsStore(customizationModel, 'custom-', search);

	/** Reasons the current settings can't be generated. */
	const problems = $derived.by(() => {
		const problems: string[] = [];
		const pool = countPool(generationStore);
		if (pool.scaledItems > pool.locations)
			problems.push(`Item pool: ${pool.items} items is more than the ${pool.locations} item locations. Lower some counts.`);
		if (pool.scaledItems < pool.locations)
			problems.push(`Item pool: ${pool.items} items is fewer than the ${pool.locations} item locations. Raise some counts.`);
		if (generationStore.get(['item_pool', 'deduct_starting_items'])) {
			for (const [name, starting] of Object.entries(countStartingItems(generationStore))) {
				const available = generationStore.get(['item_pool', 'items', name]) as number;
				if (starting > available)
					problems.push(`Item pool: the starting state deducts ${starting} ${ITEM_LABELS[name]}, but the pool has only ${available}.`);
			}
		}
		return problems;
	});

	/** Settings combinations that can be generated but don't have their intended effect. */
	const warnings = $derived.by(() => {
		const warnings: string[] = [];
		const dungeon = generationStore.values.dungeon_items as Tree;
		if (dungeon.loose_keys === 'shuffled' && dungeon.small_keys === 'fixed' && dungeon.big_keys === 'fixed')
			// REVIEW:
			warnings.push('Shuffling loose keys has no effect when both Small Keys and Big Keys are fixed.');
		for (const name of listMissingFirstStepItems(generationStore)) {
			warnings.push(`First step items: ${ITEM_LABELS[name]} is not in the item pool, so it is skipped.`);
		}
		return warnings;
	});

	// ---- Modes --------------------------------------------------------------
	// /generate: no game yet, settings are editable, Generate section is open.
	// /seed/<name>: a game exists, its settings are locked, Customize section is open.
	type Section = 'generate' | 'customize' | 'spoiler';

	const generated = $derived(seed !== null);
	const GENERATED_LOCK = 'Generation settings are locked. Click “Locked” next to Generate to unlock them.';
	const LOCKED_TOOLTIP = 'Generation settings are locked. Click to unlock.';
	const UNLOCKED_TOOLTIP = 'Generation settings are unlocked locally. Click to revert changes and lock again.';
	const GENERATING_LOCK = 'Settings are locked while the game is generating.';
	let unlocked = $state(false);
	let seedBytes = $state.raw<Uint8Array | null>(null);
	let seedMetadata = $state.raw<SeedMetadata | null>(null);
	let seedOriginalSettings = $state.raw<SeedSettings | null>(null);
	let seedOriginalValues = $state.raw<Tree | null>(null);
	let lockDialog = $state<HTMLDialogElement>();
	let lockDialogMode = $state<'unlock' | 'lock' | null>(null);
	let generating = $state(false);
	let error = $state<string | null>(null);
	/** Passed along by `generate` when it navigates to the seed, so they show only right after generating. */
	const generationNotices = $derived(page.state.notices ?? []);

	// svelte-ignore state_referenced_locally
	let generateOpen = $state(!generated);
	// svelte-ignore state_referenced_locally
	let customizeOpen = $state(generated);
	let spoilerOpen = $state(false);

	// ---- Storage ------------------------------------------------------------
	// The draft holds the /generate settings. It is kept after generating, so returning to
	// /generate continues from the settings last used there.
	const GENERATION_DRAFT_KEY = 'alttp-maprando:draft';
	// A seed's draft holds its unlocked generation settings, kept in this tab only, so they survive reloads while
	// the seed opened in another tab shows its own settings.
	const seedDraftKey = $derived(`alttp-maprando:seed-draft:${seed}`);
	// Customization is personal: saved in this browser only, never part of the seed link, never locked.
	const CUSTOMIZATION_DRAFT_KEY = 'alttp-maprando:customization';
	const CUSTOMIZATION_PRESETS_KEY = 'alttp-maprando:presets:customization';

	function saveDraft(revision?: string | null) {
		try {
			sessionStorage.setItem(GENERATION_DRAFT_KEY, generationStore.serializeDraft(revision));
		} catch {
			/* ignore */
		}
	}

	// ---- Loading --------------------------------------------------------------
	// Nothing below the navbar is shown until the stored settings are loaded, so defaults never show in their
	// place. Stored documents saved under another settings revision are processed on the server first, and
	// written back once loading completes; until then, autosave is off and storage is left untouched.

	type LoadState =
		| { status: 'loading' }
		| { status: 'ready' }
		/** The request failed, possibly temporarily. */
		| { status: 'failed'; message: string }
		/** No seed of this name. */
		| { status: 'missing' };

	let load = $state<LoadState>({ status: 'loading' });
	/** Loading is taking long enough to show that it is happening. */
	let slow = $state(false);
	/** Stored settings the server couldn't read, which are discarded once the player has seen them. */
	let unreadable = $state<{ name: string; raw: string }[]>([]);
	const ready = $derived(load.status === 'ready' && unreadable.length === 0);

	/** A stored JSON value: null when absent or storage is unavailable, `raw` text when it isn't valid JSON. */
	function readStored(storage: () => Storage, key: string): { value: unknown } | { raw: string } | null {
		let raw: string | null;
		try {
			raw = storage().getItem(key);
		} catch {
			return null;
		}
		if (raw === null) return null;
		try {
			return { value: JSON.parse(raw) };
		} catch {
			return { raw };
		}
	}

	interface Restored {
		/** What couldn't be read, which is left out. */
		unreadable: { name: string; raw: string }[];
		/** The processed draft, for the caller to load. */
		draft: Draft | null;
	}

	/**
	 * Restore a store's presets and read its draft, if given. The draft and the user preset it selects (which
	 * the editor compares it with) are processed on the server if stored under another revision; other presets
	 * are processed when selected.
	 */
	async function restore(
		settings: SettingsStore,
		noun: string,
		presetsKey: string,
		draft: { storage: () => Storage; key: string } | null
	): Promise<Restored> {
		const out: Restored = { unreadable: [], draft: null };
		settings.notices = [];
		const presets = readStored(() => localStorage, presetsKey);
		if (presets && 'raw' in presets) out.unreadable.push({ name: `Your saved ${noun} presets`, raw: presets.raw });
		settings.loadUserPresets(presets && 'value' in presets ? presets.value : null);
		if (!draft) return out;
		const stored = readStored(draft.storage, draft.key);
		if (!stored) return out;
		if ('raw' in stored) {
			out.unreadable.push({ name: `Your current ${noun}`, raw: stored.raw });
			return out;
		}
		const saved = stored.value as Draft & { revision: string | null };
		const [presetOutcome, result] = await Promise.all([
			settings.isStale(saved.selected) ? settings.processPreset(saved.selected) : 'processed',
			saved.revision === REVISION ? null : processDocument(settings.model.kind, saved.document)
		]);
		if (presetOutcome === 'unrecoverable') {
			const preset = settings.userPreset(saved.selected)!;
			out.unreadable.push({ name: `Preset “${preset.name}”`, raw: JSON.stringify(preset.document) });
			settings.deletePreset(preset.id);
		}
		if (result?.status === 'unrecoverable') {
			out.unreadable.push({ name: `Your current ${noun}`, raw: JSON.stringify(saved.document) });
			return out;
		}
		if (result?.notices.length) settings.notices.push({ source: `Your current ${noun}`, issues: result.notices });
		out.draft = result ? { ...saved, document: result.document } : saved;
		return out;
	}

	/** Load the seed's settings into the (locked) store. Returns false if there is no such seed. */
	async function loadSeed(name: string): Promise<boolean> {
		const response = await fetchApi(`/api/seed/${encodeURIComponent(name)}`);
		if (response.status === 404) return false;
		if (!response.ok) throw new Error(`Couldn't load the seed (server error ${response.status}).`);
		const bytes = new Uint8Array(await response.arrayBuffer());
		const data = JSON.parse(new TextDecoder().decode(bytes));
		const settings = generationStore.readSeedDocument(data.settings_document, data.settings, data.added_scopes ?? []);
		seedBytes = bytes;
		seedMetadata = data.metadata;
		seedOriginalSettings = settings;
		generationStore.loadSeed(settings);
		seedOriginalValues = cloneTree($state.snapshot(generationStore.values));
		unlocked = false;
		generationStore.lockReason = GENERATED_LOCK;
		return true;
	}

	/** Settings read by the ROM patcher, serialized for change detection. */
	function getRomSignature(values: Tree): string {
		const itemPool = values.item_pool as Tree;
		const dungeon = values.dungeon_items as Tree;
		return JSON.stringify({
			cross_room_dash: values.cross_room_dash,
			fixed_small_keys: dungeon.small_keys === 'fixed',
			fixed_loose_keys: dungeon.loose_keys === 'fixed',
			fixed_big_keys: dungeon.big_keys === 'fixed',
			starting_state: values.starting_state,
			bomb_upgrade_size: itemPool.bomb_upgrade_size,
			arrow_upgrade_size: itemPool.arrow_upgrade_size,
			fortune_teller: values.fortune_teller,
			endgame: values.endgame
		});
	}

	/** Settings read by spoiler logic, serialized for change detection. */
	function getLogicSignature(values: Tree): string {
		const itemPool = values.item_pool as Tree;
		const starting = values.starting_state as Tree;
		const resources = starting.resources as Tree;
		let bottles = 0;
		for (const key of ['bottle_1', 'bottle_2', 'bottle_3', 'bottle_4']) {
			if (resources[key] !== 'none') bottles++;
		}
		return JSON.stringify({
			skill: values.skill,
			equipment: starting.equipment,
			heart_capacity: resources.heart_capacity,
			bomb_capacity: resources.bomb_capacity,
			arrow_capacity: resources.arrow_capacity,
			bottles,
			bomb_upgrade_size: itemPool.bomb_upgrade_size,
			arrow_upgrade_size: itemPool.arrow_upgrade_size,
			endgame: values.endgame
		});
	}

	const hasSeedChanges = $derived(
		unlocked &&
			seedOriginalValues !== null &&
			JSON.stringify(generationStore.values) !== JSON.stringify(seedOriginalValues)
	);
	const romModified = $derived(
		unlocked &&
			seedOriginalValues !== null &&
			getRomSignature(generationStore.values) !== getRomSignature(seedOriginalValues)
	);
	const logicModified = $derived(
		unlocked &&
			seedOriginalValues !== null &&
			getLogicSignature(generationStore.values) !== getLogicSignature(seedOriginalValues)
	);
	const spoilerLogicKey = $derived(logicModified ? getLogicSignature(generationStore.values) : '');
	const spoilerSettings = $derived(logicModified ? $state.snapshot(generationStore.values) : null);

	function openLockDialog() {
		lockDialogMode = unlocked ? 'lock' : 'unlock';
		lockDialog?.showModal();
	}

	function closeLockDialog() {
		lockDialogMode = null;
		if (lockDialog?.open) lockDialog.close();
	}

	function confirmUnlock() {
		unlocked = true;
		generationStore.lockReason = null;
		generateOpen = true;
		closeLockDialog();
	}

	function confirmLock() {
		if (seedOriginalSettings) generationStore.loadSeed(seedOriginalSettings);
		generationStore.lockReason = GENERATED_LOCK;
		unlocked = false;
		closeLockDialog();
	}

	async function loadPage() {
		load = { status: 'loading' };
		slow = false;
		const timer = setTimeout(() => (slow = true), 300);
		try {
			const [found, generation, customization] = await Promise.all([
				seed === null || loadSeed(seed),
				restore(generationStore, 'generation settings', GENERATION_PRESETS_KEY, {
					storage: () => sessionStorage,
					key: seed === null ? GENERATION_DRAFT_KEY : seedDraftKey
				}),
				restore(customizationStore, 'customization', CUSTOMIZATION_PRESETS_KEY, { storage: () => localStorage, key: CUSTOMIZATION_DRAFT_KEY }),
				localSprite.load()
			]);
			if (generation.draft && seed === null) generationStore.loadDraft(generation.draft);
			if (generation.draft && seed !== null && found) {
				generationStore.loadSeedDraft(generation.draft);
				unlocked = true;
				generationStore.lockReason = null;
			}
			if (customization.draft) customizationStore.loadDraft(customization.draft);
			unreadable = [...generation.unreadable, ...customization.unreadable];
			load = found ? { status: 'ready' } : { status: 'missing' };
			if (found) resumeAfterReload();
		} catch (e) {
			if (e instanceof StaleError) reloadStale();
			else load = { status: 'failed', message: e instanceof Error ? e.message : "Couldn't load your settings." };
		} finally {
			clearTimeout(timer);
		}
	}

	/** The server runs another build than this page, which must be reloaded. Autosave stops meanwhile. */
	let stale = $state(false);
	let staleDialog = $state<HTMLDialogElement>();
	const autosave = $derived(ready && !stale);
	/** Holds the build ID of the last page reloaded for being stale. */
	const STALE_RELOAD_KEY = 'alttp-maprando:stale-reload';

	/** Ask the player to reload the stale page, with nothing else they can do. */
	function showStale() {
		stale = true;
		staleDialog?.showModal();
	}

	/**
	 * Reload a page found stale while loading, which shows nothing to lose yet. Reloads once per build, so a
	 * server that keeps returning the same stale page gets the dialog rather than a reload loop.
	 */
	function reloadStale() {
		try {
			if (sessionStorage.getItem(STALE_RELOAD_KEY) !== buildId) {
				sessionStorage.setItem(STALE_RELOAD_KEY, buildId);
				location.reload();
				return;
			}
		} catch {
			/* without storage, fall back to the dialog */
		}
		showStale();
	}

	async function copyUnreadable() {
		const text = unreadable.map((item) => `${item.name}:\n${item.raw}`).join('\n\n');
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			/* nothing to fall back to */
		}
	}

	/** A notice line: the setting's label, if it has a control, and what happened. */
	function noticeText(settings: SettingsStore, issue: SettingsIssue): string {
		return issue.path.length ? `${settings.label(issue.path)}: ${issue.message}` : issue.message;
	}

	$effect(() => {
		const draft = generationStore.serializeDraft(); // tracked: re-runs on any change
		// A seed released on leaving for /generate (see `useSettingsForNewGame`) keeps its seed draft as it was.
		if (!autosave || (generated && generationStore.seed === null)) return;
		try {
			if (!generated) sessionStorage.setItem(GENERATION_DRAFT_KEY, draft);
			else if (unlocked) sessionStorage.setItem(seedDraftKey, draft);
			else sessionStorage.removeItem(seedDraftKey);
		} catch {
			/* ignore */
		}
	});

	$effect(() => {
		const draft = customizationStore.serializeDraft(); // tracked: re-runs on any change
		if (!autosave) return;
		try {
			localStorage.setItem(CUSTOMIZATION_DRAFT_KEY, draft);
		} catch {
			/* ignore */
		}
	});

	$effect(() => {
		JSON.stringify(generationStore.userPresets); // tracked: re-runs when any preset changes
		if (autosave) generationStore.saveUserPresets(GENERATION_PRESETS_KEY);
	});

	$effect(() => {
		JSON.stringify(customizationStore.userPresets); // tracked: re-runs when any preset changes
		if (autosave) customizationStore.saveUserPresets(CUSTOMIZATION_PRESETS_KEY);
	});

	onMount(() => {
		void loadBrowser().catch((e) => {
			if (e instanceof StaleError) reloadStale();
			else error = e instanceof Error ? e.message : 'Could not load browser settings support.';
		});
		void loadPage();
	});

	// ---- Actions ------------------------------------------------------------
	async function generate() {
		if (generating || generated) return;
		if (problems.length) return; // the button is disabled too; this covers any other caller
		generating = true;
		error = null;
		generationStore.lockReason = GENERATING_LOCK; // freeze the settings while the server works
		try {
			const result = await generateGame(generationStore.capture());
			await goto(resolve('/seed/[name]', { name: result.seed }), { state: { notices: result.notices } });
		} catch (e) {
			generationStore.lockReason = null;
			if (e instanceof StaleError) reloadToResume('generate');
			else error = e instanceof Error ? e.message : 'Something went wrong generating the game. Please try again.';
		} finally {
			generating = false;
		}
	}

	const customizationProblem = $derived.by(() => {
		if (customizationStore.get(['link_sprite']) === 'custom' && !localSprite.sprite)
			return 'Custom Link file could not be found. Choose the file or another sprite.';
		if (
			customizationStore.get(['item_selection', 'straight_horizontal_wrap']) &&
			!customizationStore.get(['item_selection', 'navigate_empty_slots'])
		)
			return '“Straight horizontal wrap” requires “Navigate empty slots”.';
		return null;
	});

	const rom = useRomStore();
	let downloading = $state(false);
	let romError = $state<string | null>(null);

	async function download() {
		if (!seed || !seedBytes || downloading || customizationProblem) return;
		if (!(await rom.require())) return;
		downloading = true;
		romError = null;
		try {
			await downloadRom({
				seed,
				seedBytes,
				generationSettings: romModified ? $state.snapshot(generationStore.values) : null,
				modified: romModified,
				rom: rom.bytes!,
				customizationSettings: $state.snapshot(customizationStore.values)
			});
		} catch (e) {
			if (e instanceof StaleError) {
				if (romModified) showStale();
				else reloadToResume('save-rom');
			}
			else romError = e instanceof Error ? e.message : 'Could not download the ROM.';
		} finally {
			downloading = false;
		}
	}

	// ---- Resuming across updates -------------------------------------------------
	// When Generate or Save ROM finds the server running another build, the server rejects the request before it
	// takes effect, and the page reloads and repeats it. Save ROM on a modified seed asks the player to reload
	// instead, since its settings may need their attention.
	/** Holds `{ action, seed, from }`: what to repeat once reloaded, and the build ID of the page that reloaded. */
	const RESUME_KEY = 'alttp-maprando:resume';

	function reloadToResume(action: 'generate' | 'save-rom') {
		try {
			sessionStorage.setItem(RESUME_KEY, JSON.stringify({ action, seed, from: buildId }));
			location.reload();
			return;
		} catch {
			/* without storage, fall back to the dialog */
		}
		showStale();
	}

	/**
	 * Repeat the action the page was reloaded for. A reload that brought the same build (e.g. a stale cached
	 * page) asks the player to reload instead, and one whose loading needs the player's attention leaves the
	 * action to them.
	 */
	function resumeAfterReload() {
		let resume: { action?: unknown; seed?: unknown; from?: unknown } | null;
		try {
			const raw = sessionStorage.getItem(RESUME_KEY);
			sessionStorage.removeItem(RESUME_KEY);
			resume = raw === null ? null : JSON.parse(raw);
		} catch {
			return;
		}
		if (!resume || resume.seed !== seed) return;
		if (resume.from === buildId) {
			showStale();
			return;
		}
		showToast('arrow-clockwise', 'Updated to latest randomizer version.');
		if (unreadable.length || generationStore.notices.length || customizationStore.notices.length) return;
		if (resume.action === 'generate' && problems.length === 0) void generate();
		if (resume.action === 'save-rom' && !romModified) void download();
	}

	/**
	 * Make this seed's settings (including any local unlocked edits) the /generate draft, so the player can
	 * tweak them and generate again. They are saved without a revision so Generate processes them on load.
	 */
	function useSettingsForNewGame() {
		if (generationStore.seed) generationStore.releaseSeed();
		saveDraft(null);
		goto(resolve('/generate'));
	}

	// ---- Search (covers both sections) --------------------------------------
	const searching = $derived(search.query.trim().length > 0);
	const generateMatches = $derived(generationStore.countMatches());
	const customMatches = $derived(customizationStore.countMatches());

	// Open any section that has results. Only re-runs when the query or the results change,
	// so collapsing a section by hand while searching sticks until the next keystroke.
	$effect(() => {
		if (!searching) return;
		if (generateMatches > 0) generateOpen = true;
		if (customMatches > 0) customizeOpen = true;
	});

	// ---- Navigation ---------------------------------------------------------
	let activeId = $state('');

	function openSection(section: Section) {
		if (section === 'generate') generateOpen = true;
		else if (section === 'customize') customizeOpen = true;
		else spoilerOpen = true;
	}

	// Buttons instead of #anchors, so the URL stays a clean seed link.
	async function goTo(section: Section, elementId: string) {
		openSection(section);
		activeId = elementId;
		await tick(); // the section may have been collapsed
		document.getElementById(elementId)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
	}

	function scrollToTop() {
		activeId = '';
		window.scrollTo({ top: 0, behavior: 'smooth' });
	}

	/** Clear the search, open a subsection and scroll to it. */
	function jumpToSubsection(settings: SettingsStore, section: Section, subsectionId: string) {
		search.query = '';
		settings.opened[subsectionId] = true;
		goTo(section, `${settings.idPrefix}subsection-${subsectionId}`);
	}

	/** From a summary chip: clear the search so the setting is visible, open its subsection, scroll to it. */
	async function jumpToSetting(settings: SettingsStore, section: Section, path: Path) {
		search.query = '';
		openSection(section);
		const subsectionId = settings.controls[pathKey(path)]?.subsectionId;
		if (subsectionId) settings.opened[subsectionId] = true;
		await tick();
		document.getElementById(settings.elementId(path))?.scrollIntoView({ behavior: 'smooth', block: 'center' });
	}

	// ---- Toast --------------------------------------------------------------
	let toast = $state<{ icon: string; text: string } | null>(null);
	let toastTimer: ReturnType<typeof setTimeout> | undefined;

	/** Show a message in a toast for a few seconds. */
	function showToast(icon: string, text: string) {
		toast = { icon, text };
		clearTimeout(toastTimer);
		toastTimer = setTimeout(() => (toast = null), 3000);
	}

	// Pressing a control that the lock disables (marked `data-lockable`, directly or on a wrapper) shows
	// the lock reason in a toast. The nearest marker decides, so `data-lockable="false"` exempts a part (e.g. a
	// help button) of a larger lockable area. Only the Generate section's controls lock; the Customize ones
	// carry the same marker but stay editable. Pointerdown rather than click, since browsers don't fire click on
	// disabled controls.
	function onWindowPointerDown(e: PointerEvent) {
		const marked = (e.target as Element).closest<HTMLElement>('#generate [data-lockable]');
		if (!generationStore.locked || !marked || marked.dataset.lockable === 'false') return;
		showToast('lock-fill', generationStore.lockReason!);
	}
</script>

<svelte:window onpointerdown={onWindowPointerDown} />

<!-- Links to a store's subsections. -->
{#snippet navLinks(settings: SettingsStore, page: Section)}
	{#each settings.subsections as subsection (subsection.id)}
		{#if !searching || settings.countMatches(subsection.id)}
			<button
				type="button"
				class="nav-link-btn sub"
				class:active={activeId === `${settings.idPrefix}subsection-${subsection.id}`}
				onclick={() => jumpToSubsection(settings, page, subsection.id)}
			>
				{#if subsection.icon}<i class="bi bi-{subsection.icon}"></i>{/if}
				{subsection.title}
			</button>
		{/if}
	{/each}
{/snippet}

{#if !ready}
	<main class="container my-4">
		{#if load.status === 'loading'}
			{#if slow}
				<div class="d-flex align-items-center gap-2 text-body-secondary" role="status">
					<span class="spinner-border spinner-border-sm" aria-hidden="true"></span>
					Loading your settings…
				</div>
			{/if}
		{:else if load.status === 'failed'}
			<div class="alert alert-danger d-flex align-items-center gap-3" role="alert">
				<span class="me-auto">{load.message}</span>
				<button type="button" class="btn btn-outline-danger btn-sm" onclick={loadPage}>Retry</button>
			</div>
		{:else if load.status === 'missing'}
			<div class="alert alert-warning" role="alert">There is no seed called “{seed}”.</div>
		{:else}
			<div class="card p-4 unreadable" role="alert">
				<h2 class="h5 fw-bold mb-2">Some saved settings can’t be read</h2>
				<p class="small mb-2">
					This is a bug. These will be discarded; copying them first lets you include them in a report.
					Please let us know in the <a href="https://discord.gg/Mxb5zYZeVj" target="_blank" rel="noopener">Discord</a>.
				</p>
				<ul class="small">
					{#each unreadable as item (item.name)}
						<li>{item.name}</li>
					{/each}
				</ul>
				<div class="d-flex gap-2">
					<button type="button" class="btn btn-outline-secondary btn-sm me-auto" onclick={copyUnreadable}>
						<i class="bi bi-clipboard"></i> Copy settings
					</button>
					<button type="button" class="btn btn-primary btn-sm" onclick={() => (unreadable = [])}>Discard and continue</button>
				</div>
			</div>
		{/if}
	</main>
{:else}
<main class="container my-4">
	{#each [generationStore, customizationStore] as settings (settings.idPrefix)}
		{#if settings.notices.length}
			<div class="alert alert-info small py-2 px-3 d-flex align-items-start" role="status">
				<div class="me-auto">
					<div class="fw-semibold">Some saved settings were updated for this version of the randomizer.</div>
					{#each settings.notices as group, i (i)}
						<div class="mt-1">{group.source}:</div>
						<ul class="mb-0">
							{#each group.issues as issue, j (j)}
								<li>{noticeText(settings, issue)}</li>
							{/each}
						</ul>
					{/each}
				</div>
				<button type="button" class="btn-close btn-sm" aria-label="Dismiss" onclick={() => (settings.notices = [])}></button>
			</div>
		{/if}
	{/each}

	{#if generationNotices.length}
		<div class="alert alert-warning small py-2 px-3" role="status">
			{#each generationNotices as notice}
				<div>{notice}</div>
			{/each}
		</div>
	{/if}

	<div class="searchbar mb-3">
		<input
			type="search"
			class="form-control search"
			placeholder="Search all settings…"
			aria-label="Search settings"
			bind:value={search.query}
		/>
		{#if searching}
			<span class="small text-body-secondary" role="status">
				{generateMatches} in Generate · {customMatches} in Customize
			</span>
		{/if}
	</div>

	<div class="layout">
		<nav class="page-nav" aria-label="Page sections">
			<button type="button" class="nav-link-btn top-link" onclick={scrollToTop}>
				<i class="bi bi-arrow-up"></i>
				Top
			</button>

			<button
				type="button"
				class="nav-link-btn section-link"
				class:active={activeId === 'generate'}
				onclick={() => goTo('generate', 'generate')}
			>
				Generate
			</button>
			{@render navLinks(generationStore, 'generate')}

			<button
				type="button"
				class="nav-link-btn section-link"
				class:active={activeId === 'customize'}
				onclick={() => goTo('customize', 'customize')}
			>
				Customize
			</button>
			{@render navLinks(customizationStore, 'customize')}

			{#if seed}
				<button
					type="button"
					class="nav-link-btn section-link"
					class:active={activeId === 'spoiler'}
					onclick={() => goTo('spoiler', 'spoiler')}
				>
					Spoiler
				</button>
			{/if}
		</nav>

		<div class="content">
			<CollapsibleSection
				id="generate"
				title="Generate"
				badge={generated ? (unlocked ? 'Unlocked' : 'Locked') : undefined}
				badgeIcon={unlocked ? 'unlock-fill' : 'lock-fill'}
				badgeVariant={unlocked ? 'warning' : 'secondary'}
				badgeTooltip={unlocked ? UNLOCKED_TOOLTIP : LOCKED_TOOLTIP}
				onbadgeclick={generated ? openLockDialog : undefined}
				changed={generationStore.isModified}
				bind:open={generateOpen}
			>
				{#snippet actions()}
					<PresetManager bind:this={generationPresets} store={generationStore} kind="settings" selectId="preset" onstale={showStale} />
				{/snippet}
				<SettingsProvider store={generationStore}><GenerationSettings /></SettingsProvider>
				{#if !generateMatches}
					<p class="text-body-secondary">No settings match “{search.query}”.</p>
				{/if}
				{#if error}
					<div class="alert alert-danger small py-2 px-3 mt-3" role="alert">{error}</div>
				{/if}
				{#if !generated}
					{#each problems as problem (problem)}
						<div class="alert alert-warning small py-2 px-3 mt-3" role="alert">{problem}</div>
					{/each}
					{#each warnings as warning (warning)}
						<div class="alert alert-warning small py-2 px-3 mt-3" role="status">{warning}</div>
					{/each}
					<button type="button" class="btn btn-primary px-4 py-2 my-3" disabled={generating || problems.length > 0} onclick={generate}>
						{#if generating}
							<span class="spinner-border spinner-border-sm me-1" aria-hidden="true"></span>
							Generating…
						{:else}
							<i class="bi bi-dice-5"></i> Generate game
						{/if}
					</button>
				{/if}
			</CollapsibleSection>

			<CollapsibleSection id="customize" title="Customize" changed={customizationStore.isModified} bind:open={customizeOpen}>
				{#snippet actions()}
					<PresetManager bind:this={customizationPresets} store={customizationStore} kind="customization" selectId="custom-preset" onstale={showStale} />
				{/snippet}
				<SettingsProvider store={customizationStore}><CustomizationSettings /></SettingsProvider>
				{#if !customMatches}
					<p class="text-body-secondary">No customization options match “{search.query}”.</p>
				{/if}
				{#if customizationProblem || romError}
					<div class="alert alert-danger small py-2 px-3" role="alert">{customizationProblem ?? romError}</div>
				{/if}
				<span class="d-inline-block mt-3" title={generated ? undefined : 'Generate a game first, before a ROM can be saved.'}>
					<button type="button" class="btn btn-primary px-4 py-2" disabled={!generated || downloading || !!customizationProblem} onclick={download}>
						{#if downloading}
							<span class="spinner-border spinner-border-sm me-1" aria-hidden="true"></span>
							Preparing…
						{:else}
							<i class="bi bi-download"></i> Save ROM
						{/if}
					</button>
				</span>
			</CollapsibleSection>

			{#if seed && seedBytes}
				<CollapsibleSection id="spoiler" title="Spoiler" bind:open={spoilerOpen}>
					<SpoilerList
						{seed}
						{seedBytes}
						active={spoilerOpen}
						startingCounts={countStartingItems(generationStore)}
						logicKey={spoilerLogicKey}
						settings={spoilerSettings}
						onstale={showStale}
					/>
				</CollapsibleSection>
			{/if}
		</div>

		<!-- Shared by both sections: stays in view while you scroll through either. -->
		<div class="side">
			<SummaryPanel
				store={generationStore}
				{generated}
				{seed}
				{seedMetadata}
				{warnings}
				onreuse={useSettingsForNewGame}
				onjump={(path) => jumpToSetting(generationStore, 'generate', path)}
				onsave={() => generationPresets?.save()}
				onjumpsubsection={(id) => jumpToSubsection(generationStore, 'generate', id)}
			/>
			<CustomizationPanel
				store={customizationStore}
				problem={customizationProblem}
				onjumpsubsection={(id) => jumpToSubsection(customizationStore, 'customize', id)}
				onjump={(path) => jumpToSetting(customizationStore, 'customize', path)}
				onsave={() => customizationPresets?.save()}
			/>
		</div>
	</div>
</main>
{/if}

<!-- Closing it any way (e.g. Escape) reloads too, so reloading is the only way on. -->
<dialog bind:this={staleDialog} class="stale-dialog" aria-labelledby="stale-title" onclose={() => location.reload()}>
	<div class="p-4">
		<h2 id="stale-title" class="h5 fw-bold mb-2">New version available</h2>
		<p class="mb-3">The randomizer has been updated. Reload the page to continue.</p>
		<div class="d-flex justify-content-end">
			<button type="button" class="btn btn-primary" onclick={() => location.reload()}>Reload</button>
		</div>
	</div>
</dialog>

<dialog
	bind:this={lockDialog}
	class="stale-dialog lock-dialog"
	aria-labelledby="lock-dialog-title"
	oncancel={(e) => {
		e.preventDefault();
		closeLockDialog();
	}}
	onclick={(e) => {
		if (e.target === lockDialog) closeLockDialog();
	}}
>
	<div class="p-4">
		{#if lockDialogMode === 'unlock'}
			<h2 id="lock-dialog-title" class="h5 fw-bold mb-2">Unlock generation settings?</h2>
			<p class="small mb-2">
				You are about to adjust settings on an already-generated seed. This is unusual and may have surprising effects:
			</p>
			<ul class="small lock-list ps-3 mb-3">
				<li>
					This only applies to your local view, won’t affect the shared seed link, and changes are kept only in
					this browser tab.
				</li>
				<li>
					The seed’s map layout and item placements are unchangeable. Adjusting settings whose
					effects were baked in at generation time (such as map layout and item pool counts) won’t do
					anything.
				</li>
				<li>
					Changes to gameplay settings (such as starting state and capacity upgrade sizes) will be applied in the saved ROM without regard for logic. They might make the game unbeatable.
				</li>
				<li>
					Changes to skill assumptions will affect the spoiler view: using lower skill assumptions may cause
					items to appear in the spoiler as unreachable.
				</li>
			</ul>
			<div class="d-flex justify-content-end gap-2">
				<button type="button" class="btn btn-outline-secondary btn-sm" onclick={closeLockDialog}>Cancel</button>
				<button type="button" class="btn btn-primary btn-sm" onclick={confirmUnlock}>Unlock</button>
			</div>
		{:else if lockDialogMode === 'lock'}
			<h2 id="lock-dialog-title" class="h5 fw-bold mb-2">Lock generation settings?</h2>
			{#if hasSeedChanges}
				<p class="small mb-3">
					Returning to the locked state will discard your local changes and restore this seed’s original
					settings.
				</p>
			{:else}
				<p class="small mb-3">
					Lock this seed’s generation settings again? You can unlock them again at any time.
				</p>
			{/if}
			<div class="d-flex justify-content-end gap-2">
				<button type="button" class="btn btn-outline-secondary btn-sm" onclick={closeLockDialog}>Cancel</button>
				<button
					type="button"
					class="btn btn-sm"
					class:btn-danger={hasSeedChanges}
					class:btn-primary={!hasSeedChanges}
					onclick={confirmLock}
				>
					{hasSeedChanges ? 'Discard changes and lock' : 'Lock'}
				</button>
			</div>
		{/if}
	</div>
</dialog>

{#if toast}
	<Toast icon={toast.icon} text={toast.text} />
{/if}

<style>
	/* Same look as the ROM dialog. */
	.stale-dialog {
		width: min(28rem, calc(100vw - 2rem));
		padding: 0;
		border: 1px solid var(--bs-border-color);
		border-radius: 0.6rem;
		background: var(--bs-body-bg);
		color: var(--bs-body-color);
	}

	.stale-dialog::backdrop {
		background: rgb(0 0 0 / 0.55);
	}

	.lock-dialog {
		width: min(32rem, calc(100vw - 2rem));
	}

	.lock-list {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		line-height: 1.45;
	}

	.unreadable {
		max-width: 36rem;
	}

	.searchbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 1rem;
	}

	.search {
		max-width: 26rem;
	}

	.layout {
		display: grid;
		grid-template-columns: 10.5rem minmax(0, 1fr) 20rem;
		gap: 1.25rem;
		align-items: start;
	}

	.page-nav {
		position: sticky;
		top: 1rem;
		max-height: calc(100vh - 2rem);
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 0.1rem;
	}

	.nav-link-btn {
		display: block;
		width: 100%;
		padding: 0.35rem 0.6rem;
		border: 0;
		border-radius: 0.4rem;
		background: none;
		color: var(--bs-body-color);
		font: inherit;
		text-align: left;
	}

	.nav-link-btn:hover,
	.nav-link-btn.active {
		background: var(--bs-tertiary-bg);
	}

	.top-link {
		margin-bottom: 0.4rem;
		border-bottom: 1px solid var(--bs-border-color);
		border-radius: 0.4rem 0.4rem 0 0;
		opacity: 0.8;
	}

	.section-link {
		margin-top: 0.6rem;
		font-weight: 600;
		color: var(--bs-emphasis-color);
	}

	.sub {
		font-size: 0.92rem;
	}

	/* Both panels stick together: Generation settings on top, Customization settings beneath. */
	.side {
		position: sticky;
		top: 1rem;
		max-height: calc(100vh - 2rem);
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}

	:global(#generate),
	:global(#customize) {
		scroll-margin-top: 1rem;
	}

	/* Below this, the middle column would be too narrow for two columns in its setting grids (see
	   Group.svelte). */
	@media (max-width: 1200px) {
		/* Capped so setting controls stay near their labels. */
		main.container {
			max-width: 44rem;
		}

		.layout {
			grid-template-columns: minmax(0, 1fr);
		}

		.page-nav {
			display: none;
		}

		.side {
			position: static;
			max-height: none;
			overflow: visible;
		}
	}
</style>
