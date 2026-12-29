import type { Tree } from '$lib/settings/tree';
import { loadBrowser } from '$lib/browser';
import { localSprite, spriteUrls } from '$lib/customization/linkSprites.svelte';
import { settingsData } from '$lib/generation/data';
import logicCatalogUrl from '$build/logic_catalog.bin?url';
import patchCatalogUrl from '$build/patch_catalog.bin?url';
import { fetchApi, rethrowAssetError } from '$lib/api';

export interface SeedMetadata {
	generated_at: string;
	generator_version: string;
	generator_commit: string | null;
}

export interface GenerateResult {
	seed: string;
	notices: string[];
}

/** Submit a scoped settings document; the response identifies the stored seed. */
export async function generateGame(generationSettings: Tree): Promise<GenerateResult> {
	const response = await fetchApi('/api/generate', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({ settings: generationSettings })
	});
	if (!response.ok) {
		const text = await response.text();
		let message = text;
		try {
			message = JSON.parse(text).error ?? text;
		} catch {
			/* Non-JSON HTTP error. */
		}
		throw new Error(message || `Generation failed (${response.status}).`);
	}
	return await response.json();
}

export interface RomRequest {
	seed: string;
	/** Raw saved seed JSON bytes. */
	seedBytes: Uint8Array;
	/** Override generation settings, or null to use the seed's recorded settings. */
	generationSettings: Tree | null;
	/** Whether the patched ROM reflects modified gameplay settings. */
	modified: boolean;
	/** The player's vanilla ROM. */
	rom: Uint8Array;
	/** The player's cosmetic choices (never part of the seed link). A `custom` Link sprite uses `localSprite`. */
	customizationSettings: Tree;
}

/** Download one of this build's static assets. Throws `StaleError` if a newer build has replaced it. */
export async function fetchBytes(url: string): Promise<Uint8Array> {
	try {
		const response = await fetch(url);
		if (!response.ok) throw new Error(`Could not download ${url} (${response.status}).`);
		return new Uint8Array(await response.arrayBuffer());
	} catch (error) {
		return await rethrowAssetError(error);
	}
}

/** Download a seed's retiling catalog. Throws `StaleError` if the server runs another build. */
async function fetchRetiling(seedUrl: string): Promise<Uint8Array> {
	const url = `${seedUrl}/retiling`;
	const response = await fetchApi(url);
	if (!response.ok) throw new Error(`Could not download ${url} (${response.status}).`);
	return new Uint8Array(await response.arrayBuffer());
}

/** The ZSPR file of a Link sprite, by the setting's value. Empty for the vanilla sprite. */
async function loadLinkSprite(id: string): Promise<Uint8Array> {
	if (id === 'default') return new Uint8Array();
	if (id === 'custom') return localSprite.sprite!.bytes;
	const [browser, data] = await Promise.all([loadBrowser(), fetchBytes(spriteUrls[id])]);
	return browser.decompress_link_sprite(data);
}

function encodeOptionalJson(value: Tree | null): Uint8Array {
	return value === null ? new Uint8Array() : new TextEncoder().encode(JSON.stringify(value));
}

/** Patch the player's ROM in the browser with the saved seed, and save the result. */
export async function downloadRom(request: RomRequest): Promise<void> {
	const seedUrl = `/api/seed/${encodeURIComponent(request.seed)}`;
	const [browser, linkSprite, retiling, patches] = await Promise.all([
		loadBrowser(),
		loadLinkSprite(request.customizationSettings.link_sprite as string),
		fetchRetiling(seedUrl),
		fetchBytes(patchCatalogUrl)
	]);
	const generationSettings = encodeOptionalJson(request.generationSettings);
	const customizationSettings = new TextEncoder().encode(JSON.stringify(request.customizationSettings));
	const output = browser.patch_rom(
		request.rom,
		request.seedBytes,
		generationSettings,
		customizationSettings,
		linkSprite,
		retiling,
		patches
	);
	const url = URL.createObjectURL(
		new Blob([output as Uint8Array<ArrayBuffer>], { type: 'application/octet-stream' })
	);
	const a = document.createElement('a');
	a.href = url;
	a.download = request.modified
		? `z3-map-rando-${request.seed}-modified.sfc`
		: `z3-map-rando-${request.seed}.sfc`;
	document.body.append(a);
	a.click();
	a.remove();
	setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export interface SpoilerEntry {
	/** Catalog item location index, for route queries. */
	location_idx: number;
	location: string;
	/** Item kind token, or null for a location without a saved item. */
	item: string | null;
	/** For a Small Key, its name, giving its dungeon, number, and door. */
	key_name: string | null;
	/** For a dungeon Map, Compass, or Big Key, its dungeon, and for an overworld Map or Compass, its world. */
	dungeon: string | null;
}

/**
 * How the spoiler groups locations into rows: the seed's progression steps, spheres in which keys and prizes take
 * effect within the sphere that collects them, or classic spheres.
 */
export type SpoilerGrouping = 'progression' | 'collapsed_spheres' | 'spheres';

export interface Spoiler {
	/** Locations first collectible in each sphere, in catalog order, or the seed's progression steps. */
	rows: SpoilerEntry[][];
	/** Locations the current logic never reaches. */
	unreachable: SpoilerEntry[];
	/** Location indices of the seed's progression, whatever the grouping; empty if the seed has none. */
	needed: number[];
	/** The flag of defeating Ganon, as a route target. */
	goal_flag: number;
	/**
	 * The row in which Ganon can first be defeated with enough crystals, which may be one past the last row, and is
	 * always so for progression steps; null if never.
	 */
	goal_row: number | null;
	/** Every item location, in catalog order, for search. */
	locations: SearchLocation[];
	/** Every flag, in catalog order, for search. */
	flags: SearchNamedDiscovery[];
	/** The Ocarina activation, for search. */
	ocarina: SearchDiscovery;
	/** Magic, bombs, arrows, Red Potion, Green Potion, Fairy, and Blue Potion, for search. */
	refills: SearchNamedDiscovery[];
}

export interface SearchLocation extends SpoilerEntry {
	/** Whether the location has a route. */
	routable: boolean;
}

export interface SearchDiscovery {
	/** Whether it has a route; progress held from the start has none. */
	routable: boolean;
	/**
	 * For sphere groupings, the first row at whose start it is set, which may be one past the last row; null if never,
	 * and for progression steps.
	 */
	row: number | null;
}

export interface SearchNamedDiscovery extends SearchDiscovery {
	/** Catalog flag index or refill index, for route queries. */
	index: number;
	name: string;
}

/** Local state after a route row's step; usage is counted from the start of the route. */
export interface RouteState {
	form: string;
	/** Eighths of a heart consumed, or remaining after a Fairy revival; exactly one is set. */
	health_used: number | null;
	health_remaining: number | null;
	/** Base magic points; a full meter holds 128. */
	magic_used: number;
	bombs_used: number;
	arrows_used: number;
	bottles_used: number;
	/** Whether the world flag mismatches the world of the current area. */
	fake_world: boolean;
	/** Followers that may be present; having none is always possible. */
	followers: string[];
}

/** What a route leads to: collecting an item location, or a permanent discovery. */
export type RouteTarget =
	| { kind: 'location' | 'flag' | 'door' | 'refill'; index: number }
	| { kind: 'ocarina'; index?: undefined };

export interface RouteDependency {
	name: string;
	/** The route to follow for it, or null for progress held from the start. */
	target: RouteTarget | null;
}

export interface Route {
	/** Items held throughout the route, in display order. */
	held_items: HeldItem[];
	/** Location indices of the items collected before the route, including those not held items. */
	collected: number[];
	rows: RouteRow[];
}

export interface HeldItem {
	/** Item kind token. */
	item: string;
	/**
	 * Level of a progressive item, 1 for a unique item, and otherwise the total: hearts in eighths, including Pieces of
	 * Heart, and capacities for bombs and arrows.
	 */
	amount: number;
}

export interface RouteRow {
	/**
	 * For a step entering a room or changing world, the connection and the room entered, such as "West to Swamp Ruins"
	 * or "Portal to Ice Lake"; such a step starts a new group of steps.
	 */
	entered: string | null;
	/** The node reached, as "<node ID>: <node name>", so it can be found on the room diagrams. */
	node: string;
	/** Whether the step returns to the node it leaves from, in the same world. */
	stays: boolean;
	/** Whether the node is in the Dark World, or in an interior entered from it. */
	dark_world: boolean;
	/** The strat name, or a name synthesized from the connection kind, such as "Cross West" or "Flute"; null for the start. */
	strat: string | null;
	/** The room ID of the node reached, for the room's logic page. */
	room_id: number;
	/** `[roomId, stratId]` when this step is an authored strat with a logic page. */
	strat_link?: [number, number];
	/** Difficulty of the skills used for the step: an index into the built-in skill presets, or their number if harder. */
	difficulty: number;
	/** Flags, opened doors, and Ocarina activation that the step's requirement reads, and refills that the step uses. */
	dependencies: RouteDependency[];
	state: RouteState;
	/**
	 * Where the step crosses an overworld entrance, or for a map boundary, points just before and after it; then on the
	 * last step, where its target item sits on the overworld. Empty for other steps, or for a door before the world maps
	 * are loaded.
	 */
	points: MapPoint[];
	/** Whether the step is a warp or starts in an interior, so travel since the previous point isn't overworld travel. */
	indirect: boolean;
}

/** A position on the world maps, in pixels of their 320x320 images. */
export interface MapPoint {
	world: 'light' | 'dark';
	x: number;
	y: number;
}

/** A replayed seed held in WebAssembly memory; call `free` when done with it. */
export interface SpoilerSession {
	spoiler: Spoiler;
	/** Recompute rows and routes under new settings (null to use the seed's recorded settings) and grouping. */
	replay(generationSettings: Tree | null, grouping: SpoilerGrouping): Spoiler;
	/** A route from the start to a target, or null if none is found. */
	traceRoute(target: RouteTarget): Route | null;
	/**
	 * Render the Light and Dark World maps from the player's ROM, as PNG object URLs; revoke them when done. Routes
	 * traced afterward include entrance points.
	 */
	loadWorldMaps(rom: Uint8Array): Promise<string[]>;
	free(): void;
}

/** Replay the saved seed's logical traversal in the browser to group its items into rows. */
export async function openSpoiler(
	seed: string,
	seedBytes: Uint8Array,
	generationSettings: Tree | null,
	grouping: SpoilerGrouping
): Promise<SpoilerSession> {
	const [browser, logic] = await Promise.all([loadBrowser(), fetchBytes(logicCatalogUrl)]);
	const skillPresets: Tree[] = [];
	for (const preset of settingsData.presets.skill) skillPresets.push(preset.settings);
	const session = new browser.SpoilerSession(
		seedBytes,
		encodeOptionalJson(generationSettings),
		new TextEncoder().encode(JSON.stringify(skillPresets)),
		logic,
		grouping
	);
	return {
		spoiler: JSON.parse(session.get_rows()),
		replay: (nextSettings, nextGrouping) => {
			session.replay(encodeOptionalJson(nextSettings), nextGrouping);
			return JSON.parse(session.get_rows());
		},
		traceRoute: (target) => JSON.parse(session.trace_route(JSON.stringify(target))),
		loadWorldMaps: async (rom) => {
			const seedUrl = `/api/seed/${encodeURIComponent(seed)}`;
			const [retiling, patches] = await Promise.all([
				fetchRetiling(seedUrl),
				fetchBytes(patchCatalogUrl)
			]);
			const urls: string[] = [];
			for (const png of session.load_world_maps(rom, retiling, patches)) {
				const blob = new Blob([png as Uint8Array<ArrayBuffer>], { type: 'image/png' });
				urls.push(URL.createObjectURL(blob));
			}
			return urls;
		},
		free: () => session.free()
	};
}
