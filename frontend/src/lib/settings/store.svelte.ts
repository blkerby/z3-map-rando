import version from '$build/version.txt?raw';
import buildId from '$build/build-id?raw';
import { untrack } from 'svelte';
import { processDocument, type SettingsIssue, type SettingsKind } from './processing';
import { SearchState } from './search.svelte';
import { cloneTree, getAt, isSameValue, isTree, leafPaths, pathKey, setAt, startsWith, type Path, type Tree, type Value } from './tree';

/**
 * Settings and presets, following docs/reference/data-formats/settings.md:
 *
 * - The root scope has built-in presets (complete settings) and the player's own presets. Child scopes
 *   (e.g. `skill`) have built-in presets only, each complete over its subtree.
 * - A settings document holds the `randomizer_version` that wrote it, the built-in root `preset`, a
 *   `preset` selection inside each child scope object that differs from what the root preset selects,
 *   and tweaks: values that differ from that baseline. A user preset is a name plus such a document.
 * - Two comparisons: unsaved changes are differences from the selected preset as applied (with its tweaks);
 *   tweaks are differences between that and the same baseline without the preset's tweaks.
 * - A generated game's values can also differ from its presets because presets or settings changed after it was
 *   generated. These differences are its drift, kept apart from the tweaks its creator made.
 * - A child scope either takes what the selected root preset chooses for it ("Hard + 2 tweaks"), or has a
 *   preset picked by hand, which it takes plainly; the pick itself is an unsaved change.
 *
 * The store knows settings only by path. Labels and value formatting come from the controls on the page,
 * which register themselves while mounted (see `register`).
 *
 * Every document the store holds is either a result of server processing or was stored by this browser
 * with the current build ID (see `processing.ts`), so it is read without further checks.
 */

export interface ScopePreset {
	id: string;
	label: string;
	/** Complete values of the scope's subtree. */
	settings: Tree;
}

export interface RootPreset {
	id: string;
	label: string;
	/** Complete values of every setting, including authored tweaks to selected child presets. */
	settings: Tree;
	/** Scope id -> built-in preset of that scope. Scopes left out take their first preset. */
	scopes: Record<string, string>;
}

/** A child scope: the settings under `settings[id]`. */
export interface Scope {
	id: string;
	label: string;
	presets: ScopePreset[];
}

export interface SettingsModel {
	kind: SettingsKind;
	/** Built-in root presets; the first is the default. */
	rootPresets: RootPreset[];
	scopes: Scope[];
}

export interface UserPreset {
	id: string;
	name: string;
	/** A settings document. Until processed, it is kept as stored. */
	document: Tree;
	/** The build ID the document was processed under; another build needs to process it before use. */
	buildId: string | null;
}

/** The stored editor state: the current settings and selections. */
export interface Draft {
	selected: string;
	/** Whether a loaded seed's document is the selected preset (see `seedDocument`). */
	seedSelected: boolean;
	picks: Record<string, string | null>;
	document: Tree;
}

/** A generated game's settings, as read by `readSeedDocument`. */
export interface SeedSettings {
	/** Its preset selections and the values that differ from what those give now. */
	document: Tree;
	/** Path keys of the values in `document` that are drift rather than its creator's tweaks. */
	driftPaths: string[];
	/** Ids of the scopes whose preset selection is drift: the game predates them. */
	driftScopes: string[];
}

/** What server processing changed in one document, shown to the player once. */
export interface NoticeGroup {
	/** The document, e.g. "Preset “Mine”". */
	source: string;
	issues: SettingsIssue[];
}

/** What a mounted control tells the store about its setting. */
export interface ControlInfo {
	path: Path;
	label: string;
	notes?: string;
	/** The subsection it is shown in. */
	subsectionId?: string;
	/** Path key of the setting it is nested under, if any. */
	parentKey?: string;
	/** Text for a value, for summaries and chips. */
	format: (value: Value) => string;
}

export interface SubsectionInfo {
	id: string;
	title: string;
	icon?: string;
	collapsed?: boolean;
}

/**
 * A preset's name with what a document changes in it, e.g. "Default (older version) + 2 tweaks" (short:
 * "Default (older) + 2"). `drifted` marks a seed's drift.
 */
function formatLabel(name: string, drifted: boolean, tweakCount: number, short: boolean): string {
	const older = short ? ' (older)' : ' (older version)';
	const base = drifted ? name + older : name;
	if (!tweakCount) return base;
	return short ? `${base} + ${tweakCount}` : `${base} + ${tweakCount} tweak${tweakCount === 1 ? '' : 's'}`;
}

export class SettingsStore {
	readonly model: SettingsModel;
	/** Prefix for element ids, so two stores on one page don't collide. */
	readonly idPrefix: string;
	readonly search: SearchState;
	/** Every setting's path, in the default preset's order. */
	readonly leaves: Path[];

	values = $state<Tree>({});
	/** The selected root preset: built-in or one of the player's own. */
	selectedId = $state('');
	/** A generated game's settings document while it takes the place of the selected preset (see `seed`). */
	seedDocument = $state<Tree | null>(null);
	/**
	 * A generated game's settings, kept for the page even after another root preset replaces its document, so
	 * the replacement shows as a change from the seed.
	 */
	seed = $state.raw<SeedSettings | null>(null);
	/** Child scope id -> preset picked by hand, or null when it takes what the root preset chooses. */
	scopePicks = $state<Record<string, string | null>>({});
	userPresets = $state<UserPreset[]>([]);
	/** Why the settings are read-only (shown when a locked control is pressed), or null when editable. */
	lockReason = $state<string | null>(null);
	get locked() {
		return this.lockReason !== null;
	}
	/** Subsections folded or unfolded by hand, by subsection id. */
	opened = $state<Record<string, boolean>>({});
	/** Set when the player's presets couldn't be saved in this browser. */
	storageFailed = $state(false);
	/** Changes server processing made to loaded documents, until dismissed. */
	notices = $state<NoticeGroup[]>([]);
	/** Mounted controls, by path key. */
	controls = $state.raw<Record<string, ControlInfo>>({});
	/** Mounted subsections, in page order. */
	subsections = $state.raw<SubsectionInfo[]>([]);

	/** The loaded seed's built-in preset, values, own tweaks, and drift, whatever is selected now. */
	readonly seedLayers = $derived.by(() => {
		if (!this.seed) return null;
		const { document: seed, driftPaths, driftScopes } = this.seed;
		const values = this.resolve(seed, {}, true);
		const plain = this.resolve(seed, {}, false);
		const tweaks = { paths: [] as Path[], scopes: [] as Scope[] };
		const drift = { paths: [] as Path[], scopes: [] as Scope[] };
		for (const path of this.leaves) {
			if (isSameValue(getAt(values, path), getAt(plain, path))) continue;
			(driftPaths.includes(pathKey(path)) ? drift : tweaks).paths.push(path);
		}
		// Scopes whose preset the seed chooses apart from what its built-in base chooses, with that preset's label.
		const base = { preset: this.rootOf(seed).id };
		const scopeLabels: Record<string, string> = {};
		for (const scope of this.model.scopes) {
			const id = this.chosenFor(seed, scope);
			if (id === this.chosenFor(base, scope)) continue;
			(driftScopes.includes(scope.id) ? drift : tweaks).scopes.push(scope);
			scopeLabels[scope.id] = this.scopePreset(scope, id)!.label;
		}
		return { baseLabel: this.rootOf(seed).label, values, tweaks, drift, scopeLabels };
	});

	private readonly layers = $derived.by(() => {
		const doc = this.selectedDocument;
		return {
			applied: this.resolve(doc, this.scopePicks, true),
			plain: this.resolve(doc, this.scopePicks, false),
			// The same with no scope picked by hand, for what the scopes would inherit.
			inherited: this.resolve(doc, {}, true),
			inheritedPlain: this.resolve(doc, {}, false)
		};
	});

	constructor(model: SettingsModel, idPrefix: string, search: SearchState = new SearchState()) {
		this.model = model;
		this.idPrefix = idPrefix;
		this.search = search;
		this.leaves = leafPaths(model.rootPresets[0].settings);
		this.selectedId = model.rootPresets[0].id;
		for (const scope of model.scopes) this.scopePicks[scope.id] = null;
		this.values = this.resolve(this.selectedDocument, {}, true);
	}

	get query(): string {
		return this.search.query;
	}

	// ---- Presets and their baselines ---------------------------------------------

	get rootPresets(): RootPreset[] {
		return this.model.rootPresets;
	}

	builtIn(id: unknown): RootPreset | undefined {
		return this.model.rootPresets.find((p) => p.id === id);
	}

	userPreset(id: unknown): UserPreset | undefined {
		return this.userPresets.find((p) => p.id === id);
	}

	isUser(id: string): boolean {
		return this.userPreset(id) !== undefined;
	}

	/** The selected root preset's name. */
	get presetName(): string {
		return this.userPreset(this.selectedId)?.name ?? this.builtIn(this.selectedId)?.label ?? '';
	}

	/** The selected root preset as a settings document (the seed's document, if one is loaded). */
	get selectedDocument(): Tree {
		if (this.seedDocument) return this.seedDocument;
		return this.userPreset(this.selectedId)?.document ?? { preset: this.selectedId };
	}

	/** The built-in root preset behind a document. */
	private rootOf(doc: Tree): RootPreset {
		return this.builtIn(doc.preset) ?? this.model.rootPresets[0];
	}

	/** The built-in root preset behind the selected one: itself if built-in. */
	get basePreset(): RootPreset {
		return this.rootOf(this.selectedDocument);
	}

	scopePreset(scope: Scope, id: unknown): ScopePreset | undefined {
		return scope.presets.find((p) => p.id === id);
	}

	/** The preset a document chooses for a scope: its own selection, else its root preset's. */
	private chosenFor(doc: Tree, scope: Scope): string {
		const own = getAt(doc, [scope.id, 'preset']);
		if (this.scopePreset(scope, own)) return own as string;
		return this.rootOf(doc).scopes[scope.id] ?? scope.presets[0].id;
	}

	/** The preset the selected root preset chooses for a scope. */
	impliedScopePreset(scope: Scope): ScopePreset {
		return this.scopePreset(scope, this.chosenFor(this.selectedDocument, scope))!;
	}

	/** The preset a scope takes: picked by hand, otherwise the one chosen for it. */
	selectedScopePreset(scope: Scope): ScopePreset {
		return this.scopePreset(scope, this.scopePicks[scope.id]) ?? this.impliedScopePreset(scope);
	}

	/**
	 * The values a document gives: its root preset, the scope presets it chooses (or `picks`), and with
	 * `tweaks` its values on top, except inside picked scopes, which take their preset plainly.
	 */
	resolve(doc: Tree, picks: Record<string, string | null>, tweaks: boolean): Tree {
		const out = cloneTree(this.rootOf(doc).settings);
		const picked: Path[] = [];
		for (const scope of this.model.scopes) {
			const pick = this.scopePreset(scope, picks[scope.id]);
			if (pick) picked.push([scope.id]);
			const preset = pick ?? this.scopePreset(scope, this.chosenFor(doc, scope))!;
			if (pick || getAt(doc, [scope.id, 'preset']) !== undefined || !tweaks) {
				out[scope.id] = cloneTree(preset.settings);
			}
		}
		if (tweaks) {
			for (const path of this.leaves) {
				if (picked.some((p) => startsWith(path, p))) continue;
				const v = getAt(doc, path);
				if (v !== undefined) setAt(out, path, v as Value);
			}
		}
		return out;
	}

	/** The values the selected presets give. Differences from these are unsaved changes. */
	get applied(): Tree {
		return this.layers.applied;
	}

	/** The values the selected presets give without the root preset's tweaks. */
	get plain(): Tree {
		return this.layers.plain;
	}

	// ---- Values -----------------------------------------------------------------

	get(path: Path): Value {
		return getAt(this.values, path) as Value;
	}

	set(path: Path, value: Value) {
		if (this.locked) return;
		setAt(this.values, path, value);
	}

	/** Does this setting differ from what the selected presets give? */
	isChanged(path: Path): boolean {
		return !isSameValue(getAt(this.values, path), getAt(this.applied, path));
	}

	/** Is this setting one of the selected root preset's tweaks (and not changed since)? */
	isTweaked(path: Path): boolean {
		return !this.isChanged(path) && !isSameValue(getAt(this.applied, path), getAt(this.plain, path)) && !this.isDriftPath(path);
	}

	/** Is this setting part of the selected seed's drift (and not changed since)? */
	isDrifted(path: Path): boolean {
		return !this.isChanged(path) && !isSameValue(getAt(this.applied, path), getAt(this.plain, path)) && this.isDriftPath(path);
	}

	/** Does the selected document's value for this setting, if it has one, come from a seed's drift? */
	private isDriftPath(path: Path): boolean {
		return this.seedDocument !== null && this.seed!.driftPaths.includes(pathKey(path));
	}

	get changedPaths(): Path[] {
		return this.leaves.filter((p) => this.isChanged(p));
	}

	get tweakedPaths(): Path[] {
		return this.leaves.filter((p) => this.isTweaked(p));
	}

	/** How many tweaks the loaded seed's creator made (0 when no seed is loaded). */
	get seedTweakCount(): number {
		return this.seedLayers ? this.seedLayers.tweaks.paths.length + this.seedLayers.tweaks.scopes.length : 0;
	}

	/** How many differences the loaded seed's drift makes (0 when no seed is loaded). */
	get seedDriftCount(): number {
		return this.seedLayers ? this.seedLayers.drift.paths.length + this.seedLayers.drift.scopes.length : 0;
	}

	/** The loaded seed's settings as a preset name, e.g. "Default (older version) + 2 tweaks". */
	seedLabel(short = false): string {
		return formatLabel(this.seedLayers?.baseLabel ?? '', this.seedDriftCount > 0, this.seedTweakCount, short);
	}

	/** The loaded seed's built-in preset, marked when the seed has drift, e.g. "Default (older version)". */
	get seedPresetLabel(): string {
		return formatLabel(this.seedLayers?.baseLabel ?? '', this.seedDriftCount > 0, 0, false);
	}

	/** Are there unsaved changes, or has another root preset replaced the loaded seed's document? */
	get isModified(): boolean {
		return this.changeCount > 0 || this.isSeedReplaced;
	}

	/** Has another root preset replaced the loaded seed's document? */
	get isSeedReplaced(): boolean {
		return this.seed !== null && this.seedDocument === null;
	}

	/** The child scope a setting is in, if any. */
	scopeOf(path: Path): Scope | undefined {
		return this.model.scopes.find((s) => s.id === path[0]);
	}

	isScopePicked(scope: Scope): boolean {
		return this.scopePicks[scope.id] !== null;
	}

	/** Scopes with a preset picked by hand (each is an unsaved change). */
	get pickedScopes(): Scope[] {
		return this.model.scopes.filter((s) => this.isScopePicked(s));
	}

	/** How many settings in a scope the root preset's tweaks and drift change, when it isn't picked by hand. */
	inheritedCounts(scope: Scope): { tweaks: number; drift: number } {
		const { inherited, inheritedPlain } = this.layers;
		const counts = { tweaks: 0, drift: 0 };
		for (const p of this.leaves) {
			if (p[0] !== scope.id || isSameValue(getAt(inherited, p), getAt(inheritedPlain, p))) continue;
			if (this.isDriftPath(p)) counts.drift++;
			else counts.tweaks++;
		}
		return counts;
	}

	/** When a scope isn't picked by hand, does it take exactly the values of the preset chosen for it? */
	inheritsPlainPreset(scope: Scope): boolean {
		const { tweaks, drift } = this.inheritedCounts(scope);
		return tweaks + drift === 0;
	}

	/** Does the selected document choose a different scope preset from its built-in base? */
	private isScopePresetReplaced(scope: Scope): boolean {
		return this.impliedScopePreset(scope).id !== this.chosenFor({ preset: this.basePreset.id }, scope);
	}

	/** Is a scope that isn't picked by hand part of the selected seed's drift, in its preset or its settings? */
	isScopeDrifted(scope: Scope): boolean {
		if (this.isScopePicked(scope) || this.seedDocument === null) return false;
		if (this.seed!.driftScopes.includes(scope.id) && this.isScopePresetReplaced(scope)) return true;
		return this.inheritedCounts(scope).drift > 0;
	}

	/** Does a scope that isn't picked by hand take something other than the built-in base would give it, besides drift? */
	isScopeTweaked(scope: Scope): boolean {
		if (this.isScopePicked(scope)) return false;
		if (this.inheritedCounts(scope).tweaks > 0) return true;
		if (this.isScopeDrifted(scope)) return this.isScopePresetReplaced(scope) && !this.seed!.driftScopes.includes(scope.id);
		if (this.isScopePresetReplaced(scope)) return true;
		for (const path of this.leaves) {
			if (path[0] === scope.id && !isSameValue(getAt(this.layers.inherited, path), getAt(this.basePreset.settings, path))) return true;
		}
		return false;
	}

	/** What a scope takes when it isn't picked by hand, e.g. "Hard + 2 tweaks" (short: "Hard + 2"). */
	inheritedScopeLabel(scope: Scope, short = false): string {
		const { tweaks, drift } = this.inheritedCounts(scope);
		return formatLabel(this.impliedScopePreset(scope).label, drift > 0, tweaks, short);
	}

	/** What a scope takes: "Expert" when picked by hand, else e.g. "Hard + 2 tweaks" (short: "Hard + 2"). */
	scopeLabel(scope: Scope, short = false): string {
		return this.isScopePicked(scope) ? this.selectedScopePreset(scope).label : this.inheritedScopeLabel(scope, short);
	}

	/** How many settings in a scope differ from what the selected presets give (not counting its pick). */
	countScopeChanges(scope: Scope): number {
		let n = 0;
		for (const p of this.leaves) if (p[0] === scope.id && this.isChanged(p)) n++;
		return n;
	}

	/** Unsaved changes: changed settings and picked scopes. */
	get changeCount(): number {
		return this.changedPaths.length + this.pickedScopes.length;
	}

	reset(path: Path) {
		if (this.locked) return;
		setAt(this.values, path, getAt(this.applied, path) as Value);
	}

	/** Undo the unsaved changes in a subsection: its settings, and the pick of its scope. */
	resetSubsection(subsectionId: string, scope?: Scope) {
		if (this.locked) return;
		if (scope) this.scopePicks[scope.id] = null;
		for (const c of Object.values(this.controls)) if (c.subsectionId === subsectionId) this.reset(c.path);
	}

	/** How many unsaved changes a subsection holds (its scope's pick included). */
	countSubsectionChanges(subsectionId: string, scope?: Scope): number {
		let n = scope && this.isScopePicked(scope) ? 1 : 0;
		for (const c of Object.values(this.controls)) if (c.subsectionId === subsectionId && this.isChanged(c.path)) n++;
		return n;
	}

	resetAll() {
		if (this.locked) return;
		if (this.isSeedReplaced) {
			this.loadSeed(this.seed!);
			return;
		}
		for (const scope of this.model.scopes) this.scopePicks[scope.id] = null;
		this.values = cloneTree(this.applied);
	}

	/**
	 * Select a root preset and take its values. With a seed loaded, this replaces the seed's document, except
	 * that choosing the seed's built-in preset when the seed differs from it in nothing selects the seed again.
	 */
	applyPreset(id: string) {
		if (this.locked || (!this.builtIn(id) && !this.isUser(id))) return;
		if (this.seed && id === this.rootOf(this.seed.document).id && this.seedTweakCount + this.seedDriftCount === 0) {
			this.loadSeed(this.seed);
			return;
		}
		this.seedDocument = null;
		this.selectedId = id;
		for (const scope of this.model.scopes) this.scopePicks[scope.id] = null;
		this.values = cloneTree(this.applied);
	}

	/** Select the loaded seed's document again, taking its values. */
	selectSeed() {
		if (this.locked || !this.seed) return;
		this.loadSeed(this.seed);
	}

	/** Select another root preset, keeping the current values: where they differ, they become unsaved changes. */
	switchPreset(id: string) {
		if (this.builtIn(id) || this.isUser(id)) {
			this.seedDocument = null;
			this.selectedId = id;
		}
	}

	/**
	 * Pick a preset for a scope and take its values. '' means taking what the root preset chooses, as does
	 * picking that same preset when the root preset changes nothing in it.
	 */
	pickScopePreset(scope: Scope, id: string) {
		if (this.locked || (id !== '' && !this.scopePreset(scope, id))) return;
		const inherit = id === '' || (id === this.impliedScopePreset(scope).id && this.inheritsPlainPreset(scope));
		this.scopePicks[scope.id] = inherit ? null : id;
		const applied = this.applied;
		for (const p of this.leaves) if (p[0] === scope.id) setAt(this.values, p, getAt(applied, p) as Value);
	}

	// ---- Settings documents -------------------------------------------------------

	/**
	 * The current settings as a document based on the built-in behind the selected preset, so it never refers
	 * to the player's own presets: the scope selections that differ from that built-in's, and the values that
	 * differ from what those give.
	 */
	capture(): Tree {
		const base = this.basePreset;
		const doc: Tree = { randomizer_version: version, preset: base.id };
		for (const scope of this.model.scopes) {
			const id = this.selectedScopePreset(scope).id;
			if (id !== this.chosenFor({ preset: base.id }, scope) || this.isScopePicked(scope)
				|| getAt(this.selectedDocument, [scope.id, 'preset']) !== undefined) {
				doc[scope.id] = { preset: id };
			}
		}
		this.addTweaks(doc, this.values);
		return doc;
	}

	/** Add to a document of preset selections the values that differ from what those selections give. */
	private addTweaks(doc: Tree, values: Tree) {
		const given = this.resolve(doc, {}, true);
		for (const path of this.leaves) {
			const v = getAt(values, path) as Value;
			if (!isSameValue(v, getAt(given, path))) setAt(doc, path, v);
		}
	}

	/** A document of this randomizer version holding only the preset selections of a processed document. */
	private readSelections(raw: unknown): Tree {
		const doc: Tree = {
			randomizer_version: version,
			preset: this.builtIn(getAt(raw, ['preset']))?.id ?? this.model.rootPresets[0].id
		};
		for (const scope of this.model.scopes) {
			const preset = this.scopePreset(scope, getAt(raw, [scope.id, 'preset']));
			if (preset) doc[scope.id] = { preset: preset.id };
		}
		return doc;
	}

	/**
	 * Read a processed settings document into the form the store holds: its preset selections and the values
	 * at the settings' paths, as a document of this randomizer version.
	 */
	readDocument(raw: unknown): Tree {
		const doc = this.readSelections(raw);
		for (const path of this.leaves) {
			const v = getAt(raw, path);
			if (v !== undefined) setAt(doc, path, v as Value);
		}
		return doc;
	}

	/**
	 * Read a generated game's settings, as served migrated to the current representation, into a document
	 * for `loadSeed`. Its resolved values are authoritative: the document keeps only the preset selections of
	 * the seed's saved document, plus the values that differ from what those selections give under the
	 * current built-in presets. Those the saved document lacks are drift, as are the preset selections of
	 * `addedScopes`, which migration supplied.
	 */
	readSeedDocument(raw: unknown, values: Tree, addedScopes: string[]): SeedSettings {
		const doc = this.readSelections(raw);
		this.addTweaks(doc, values);
		const driftPaths: string[] = [];
		for (const path of this.leaves) {
			if (getAt(doc, path) !== undefined && getAt(raw, path) === undefined) driftPaths.push(pathKey(path));
		}
		return { document: doc, driftPaths, driftScopes: addedScopes };
	}

	/**
	 * Take the values a document gives, with its built-in preset selected. Its scope selections become picks
	 * and its tweaks unsaved changes.
	 */
	loadDocument(doc: Tree) {
		this.selectedId = this.rootOf(doc).id;
		for (const scope of this.model.scopes) {
			const id = this.chosenFor(doc, scope);
			const own = getAt(doc, [scope.id, 'preset']) !== undefined;
			this.scopePicks[scope.id] = id !== this.chosenFor({ preset: this.selectedId }, scope)
				|| (own && !this.inheritsPlainPreset(scope)) ? id : null;
		}
		this.values = this.resolve(doc, {}, true);
	}

	/**
	 * Take a generated game's settings document as the selected preset, so its differences from its built-in
	 * preset show as tweaks or drift rather than unsaved changes.
	 */
	loadSeed(seed: SeedSettings) {
		const doc = seed.document;
		this.seed = seed;
		this.seedDocument = doc;
		this.selectedId = this.rootOf(doc).id;
		for (const scope of this.model.scopes) this.scopePicks[scope.id] = null;
		this.values = this.resolve(doc, {}, true);
	}

	/** Stop treating the seed's document as the selected preset: its scope selections become picks and its tweaks unsaved changes. */
	releaseSeed() {
		const doc = this.capture();
		this.seed = null;
		this.seedDocument = null;
		this.loadDocument(doc);
	}

	/**
	 * The current settings and selections, for keeping a draft in this browser, with the build ID its
	 * document was processed under (null when it needs processing before use).
	 */
	serializeDraft(processedUnder: string | null = buildId): string {
		const draft: Draft = {
			selected: this.selectedId,
			seedSelected: this.seedDocument !== null,
			picks: this.scopePicks,
			document: this.capture()
		};
		return JSON.stringify({ buildId: processedUnder, ...draft });
	}

	/** Take a draft's settings and selections. Its document and its selected user preset must be processed. */
	loadDraft(draft: Draft) {
		this.loadDocument(this.readDocument(draft.document));
		this.switchPreset(draft.selected);
		for (const scope of this.model.scopes) {
			this.scopePicks[scope.id] = this.scopePreset(scope, draft.picks[scope.id])?.id ?? null;
		}
	}

	/**
	 * Take a draft kept on a seed page over the loaded seed: its values, its scope picks, and its selected preset
	 * unless the seed's document was selected (or the preset is gone). Its document and its selected user preset
	 * must be processed.
	 */
	loadSeedDraft(draft: Draft) {
		if (!draft.seedSelected) this.switchPreset(draft.selected);
		for (const scope of this.model.scopes) {
			this.scopePicks[scope.id] = this.scopePreset(scope, draft.picks[scope.id])?.id ?? null;
		}
		this.values = this.resolve(this.readDocument(draft.document), {}, true);
	}

	// ---- User presets -----------------------------------------------------------

	/** Would saving into the selected preset (one of the player's own) change it? */
	get canUpdate(): boolean {
		const preset = this.userPreset(this.selectedId);
		return preset !== undefined && JSON.stringify(this.capture()) !== JSON.stringify(preset.document);
	}

	/** Add one of the player's presets, holding a processed document. */
	addPreset(name: string, document: Tree): UserPreset {
		const preset = { id: newPresetId(), name, document, buildId };
		this.userPresets.push(preset);
		return this.userPresets[this.userPresets.length - 1];
	}

	/** Save the current settings into one of the player's presets and select it. */
	updatePreset(id: string) {
		const preset = this.userPreset(id);
		if (!preset) return;
		preset.document = this.capture();
		preset.buildId = buildId;
		if (!this.locked) this.seedDocument = null;
		this.selectedId = id;
		for (const scope of this.model.scopes) this.scopePicks[scope.id] = null;
	}

	renamePreset(id: string, name: string) {
		const preset = this.userPreset(id);
		if (preset) preset.name = name;
	}

	/** Delete one of the player's presets. If it is selected, its built-in base is selected, keeping the current values. */
	deletePreset(id: string) {
		if (this.selectedId === id) this.selectedId = this.basePreset.id;
		this.userPresets = this.userPresets.filter((p) => p.id !== id);
	}

	/** Does one of the player's presets need processing before use? */
	isStale(id: string): boolean {
		const preset = this.userPreset(id);
		return preset !== undefined && preset.buildId !== buildId;
	}

	/**
	 * Process one of the player's presets on the server and keep the result, so it can be used. Its notices
	 * are shown with the others. Throws when the request fails (see `processDocument`).
	 */
	async processPreset(id: string): Promise<'processed' | 'unrecoverable'> {
		const preset = this.userPreset(id);
		if (!preset) return 'processed';
		const result = await processDocument(this.model.kind, preset.document);
		if (result.status === 'unrecoverable') return 'unrecoverable';
		preset.document = this.readDocument(result.document);
		preset.buildId = buildId;
		if (result.notices.length) this.notices.push({ source: `Preset “${preset.name}”`, issues: result.notices });
		return 'processed';
	}

	/** Take stored presets, as saved by `saveUserPresets`. */
	loadUserPresets(data: unknown) {
		this.userPresets = this.readPresets(getAt(data, ['presets']));
	}

	/** Store the player's presets. */
	saveUserPresets(key: string) {
		try {
			localStorage.setItem(key, JSON.stringify({ presets: this.userPresets }));
			this.storageFailed = false;
		} catch {
			this.storageFailed = true;
		}
	}

	/** Read stored presets back, discarding anything malformed. Documents are kept as stored until processed. */
	private readPresets(raw: unknown): UserPreset[] {
		const out: UserPreset[] = [];
		if (!Array.isArray(raw)) return out;
		for (const item of raw) {
			if (!isTree(item) || typeof item.name !== 'string' || !isTree(item.document)) continue;
			const id = typeof item.id === 'string' && /^user-[a-z0-9]{4,32}$/.test(item.id) && !out.some((p) => p.id === item.id) ? item.id : newPresetId();
			const processedUnder = typeof item.buildId === 'string' ? item.buildId : null;
			out.push({ id, name: item.name, document: processedUnder === buildId ? this.readDocument(item.document) : item.document, buildId: processedUnder });
		}
		return out;
	}

	// ---- Controls, subsections and search -----------------------------------------------

	/** Called by a control while it is mounted. Returns the function that unregisters it. */
	register(info: ControlInfo): () => void {
		const key = pathKey(info.path);
		this.controls = untrack(() => ({ ...this.controls, [key]: info }));
		return () => {
			if (this.controls[key] !== info) return;
			const { [key]: _, ...rest } = this.controls;
			void _;
			this.controls = rest;
		};
	}

	registerSubsection(subsection: SubsectionInfo): () => void {
		this.subsections = untrack(() => [...this.subsections, subsection]);
		return () => (this.subsections = this.subsections.filter((s) => s !== subsection));
	}

	/** A setting's label, from its control. */
	label(path: Path): string {
		return this.controls[pathKey(path)]?.label ?? pathKey(path);
	}

	/** A setting's value as text, from its control: its current value unless another is given. */
	display(path: Path, v: Value = this.get(path)): string {
		return this.controls[pathKey(path)]?.format(v) ?? String(v);
	}

	elementId(path: Path): string {
		return this.idPrefix + pathKey(path);
	}

	/** Does a control match the search box? */
	matches(info: ControlInfo): boolean {
		const q = this.query.trim().toLowerCase();
		if (!q) return true;
		return [info.label, info.notes ?? '', pathKey(info.path)].some((s) => s.toLowerCase().includes(q));
	}

	/** Does a control nested (at any depth) under this setting match the search box? */
	matchesNested(path: Path): boolean {
		const key = pathKey(path);
		for (const c of Object.values(this.controls)) if (c.parentKey === key && (this.matches(c) || this.matchesNested(c.path))) return true;
		return false;
	}

	/** How many controls (in one subsection, if given) match the search box. */
	countMatches(subsectionId?: string): number {
		let n = 0;
		for (const c of Object.values(this.controls)) if ((subsectionId === undefined || c.subsectionId === subsectionId) && this.matches(c)) n++;
		return n;
	}

	/** Is this subsection unfolded (by hand, by default, or because the search box is in use)? */
	isOpen(subsection: SubsectionInfo): boolean {
		if (this.query.trim()) return true;
		return this.opened[subsection.id] ?? !subsection.collapsed;
	}
}

function newPresetId(): string {
	const alphabet = 'abcdefghijklmnopqrstuvwxyz0123456789';
	const bytes = crypto.getRandomValues(new Uint8Array(10));
	return 'user-' + Array.from(bytes, (b) => alphabet[b % alphabet.length]).join('');
}
