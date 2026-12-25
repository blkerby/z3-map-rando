<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import ganonIcon from '$lib/assets/ganon.png';
	import linkHead from '$lib/assets/link_head.png';
	import { ITEM_LABELS, getItemLevelIcon, items, settingsData } from '$lib/generation/data';
	import SpoilerSearch, { type SearchRecord } from './SpoilerSearch.svelte';
	import { getDifficultyClass } from '$lib/logic/difficulty';
	import { StaleError } from '$lib/api';
	import { useRomStore } from '$lib/rom/store.svelte';
	import type { Tree } from '$lib/settings/tree';
	import {
		openSpoiler,
		type HeldItem,
		type MapPoint,
		type RouteRow,
		type RouteState,
		type RouteTarget,
		type Spoiler,
		type SpoilerEntry,
		type SpoilerGrouping,
		type SpoilerSession
	} from '$lib/seed';

	let {
		seed,
		seedBytes,
		active,
		startingCounts,
		logicKey,
		settings,
		onstale
	}: {
		seed: string;
		seedBytes: Uint8Array;
		/** Whether the list is visible; the replay runs the first time it is. */
		active: boolean;
		/** Starting copies of each item, so progressive items show the level each pickup reaches. */
		startingCounts: Record<string, number>;
		/** Changes whenever logic-affecting settings change. */
		logicKey: string;
		/** Override generation settings, or null to use the seed's recorded settings. */
		settings: Tree | null;
		/** The server runs another build than this page, which must be reloaded. */
		onstale: () => void;
	} = $props();

	interface Tile {
		icon: string | null;
		/** Item label, including a Small Key's door or a dungeon item's dungeon. */
		item: string;
		/** Level that a progressive item reaches with this copy, or likewise the number of copies of any other item. */
		level: number;
		location: string;
		/** What a click shows the route to. */
		target: RouteTarget;
	}

	interface Row {
		/** Position among all rows, so revealing is unaffected by which rows are shown. */
		index: number;
		title: string;
		tiles: Tile[];
	}

	/** Display order within a row: the order item kinds appear in items.json. */
	function getRank(name: string): number {
		const rank = items.findIndex((item) => item.name === name);
		return rank < 0 ? items.length : rank;
	}

	let spoiler = $state<Spoiler | null>(null);
	let session: SpoilerSession | null = null;
	let destroyed = false;
	let error = $state('');
	let started = false;

	interface Route {
		target: RouteTarget;
		/** The target item, or null for a route to a discovery. */
		tile: Tile | null;
		/** The target item's label or the discovery's name. */
		name: string;
		title: string;
		subtitle: string;
		/** Null if no route was found. */
		steps: RouteRow[] | null;
		heldItems: HeldItem[];
		/** Location indices of the items collected before the route. */
		collected: number[];
	}

	const TARGET_KINDS: Record<RouteTarget['kind'], string> = {
		location: 'Item',
		flag: 'Flag',
		door: 'Door',
		ocarina: 'Ocarina',
		refill: 'Refill'
	};

	/** Icons of the refills, by index. */
	const REFILL_ICONS = [
		'resource_magic',
		'resource_bomb',
		'arrow',
		'bottle',
		'bottle',
		'bottle',
		'bottle'
	];

	let route = $state<Route | null>(null);
	let routeDialog = $state<HTMLDialogElement>();
	let routeList = $state<HTMLDivElement>();
	/** Number of rows shown, from the top; the rest show question marks until revealed. */
	let revealed = $state(0);
	type Mode = 'simple_spheres' | 'full_spheres' | 'hint_steps';
	/** The views of the spoiler: how rows are grouped, and whether they show only the progression's items. */
	const MODES: { value: Mode; label: string; grouping: SpoilerGrouping; needed: boolean }[] = [
		{
			value: 'simple_spheres',
			label: 'Simple spheres',
			grouping: 'collapsed_spheres',
			needed: true
		},
		{ value: 'full_spheres', label: 'Full spheres', grouping: 'spheres', needed: false },
		{ value: 'hint_steps', label: 'Hint steps', grouping: 'progression', needed: true }
	];
	/** The selected view. Remembered across sessions. */
	let mode = $state<Mode>('simple_spheres');
	const MODE_KEY = 'spoilerMode';
	const modeInfo = $derived(MODES.find((m) => m.value === mode)!);
	let modeHelpDialog = $state<HTMLDialogElement>();

	onMount(() => {
		const stored = localStorage.getItem(MODE_KEY);
		if (MODES.some((m) => m.value === stored)) mode = stored as Mode;
	});

	let appliedLogicKey = '';
	let appliedGrouping: SpoilerGrouping | null = null;
	let wasActive = false;

	function replayCurrent() {
		if (!session) return;
		try {
			spoiler = session.replay(settings, modeInfo.grouping);
			error = '';
			appliedLogicKey = logicKey;
			appliedGrouping = modeInfo.grouping;
			if (revealed !== Infinity) revealed = 0;
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		}
	}

	/** Select a view, replaying the seed if its rows are grouped differently. */
	function selectMode(next: Mode) {
		mode = next;
		localStorage.setItem(MODE_KEY, next);
		if (modeInfo.grouping !== appliedGrouping) replayCurrent();
	}

	$effect(() => {
		if (!active || started) return;
		started = true;
		const initialKey = logicKey;
		const initialSettings = settings;
		const initialGrouping = modeInfo.grouping;
		openSpoiler(seed, seedBytes, initialSettings, initialGrouping)
			.then((result) => {
				if (destroyed) {
					result.free();
					return;
				}
				session = result;
				appliedLogicKey = initialKey;
				appliedGrouping = initialGrouping;
				spoiler = result.spoiler;
				// A seed without a saved progression can only be shown by spheres.
				if (spoiler.needed.length === 0 && modeInfo.needed) mode = 'full_spheres';
				if (logicKey !== appliedLogicKey || modeInfo.grouping !== appliedGrouping) replayCurrent();
			})
			.catch((e) => {
				if (e instanceof StaleError) onstale();
				else error = e instanceof Error ? e.message : String(e);
			});
	});

	$effect(() => {
		const isOpen = active;
		const currentKey = logicKey;
		const openedNow = isOpen && !wasActive;
		wasActive = isOpen;
		if (!isOpen || !session || currentKey === appliedLogicKey) return;
		if (openedNow) {
			replayCurrent();
			return;
		}
		const timer = setTimeout(() => {
			if (!destroyed && active && session && logicKey !== appliedLogicKey) {
				replayCurrent();
			}
		}, 150);
		return () => clearTimeout(timer);
	});

	onDestroy(() => {
		destroyed = true;
		session?.free();
		for (const url of worldMaps ?? []) URL.revokeObjectURL(url);
	});

	const rom = useRomStore();
	/** PNG object URLs for the Light and Dark World maps, rendered once from the player's ROM. */
	let worldMaps = $state<string[] | null>(null);
	let mapError = $state('');
	/** Whether rendering has started; the map renders the first time a route is shown, if a ROM is saved. */
	let mapStarted = $state(false);
	/**
	 * The route row whose progress the map shows: the last hovered or focused, which stays active so the mouse can move
	 * to the map, or the row passing a point clicked on the map. A heading's index is its group's first step. The
	 * progress ends at the clicked point, or else where the row's progress ends (see `findProgressEnd` and
	 * `findEntryEnd`).
	 */
	let activeRow = $state<{ index: number; heading: boolean; point: number | null } | null>(null);
	/** The index in `routePoints` of the point where the active progress ends. */
	const activeEnd = $derived(
		activeRow
			? (activeRow.point ??
					(activeRow.heading ? findEntryEnd(activeRow.index) : findProgressEnd(activeRow.index)))
			: null
	);
	/** The active step's world, or with none, the route target's. */
	const mapWorld = $derived(
		route?.steps?.[activeRow?.index ?? route.steps.length - 1]?.dark_world ? 'dark' : 'light'
	);

	function renderMaps() {
		mapStarted = true;
		session!
			.loadWorldMaps(rom.bytes!)
			.then((urls) => {
				if (destroyed) {
					for (const url of urls) URL.revokeObjectURL(url);
					return;
				}
				worldMaps = urls;
				// Trace the shown route again, now with entrance points.
				if (route) route.steps = session!.traceRoute(route.target)?.rows ?? null;
			})
			.catch((e) => {
				if (e instanceof StaleError) onstale();
				else mapError = e instanceof Error ? e.message : String(e);
			});
	}

	/** Render the map from a saved ROM, without asking for one. */
	async function startMaps() {
		await rom.loadStored();
		if (rom.bytes && !mapStarted) renderMaps();
	}

	/** Ask for a ROM if none is saved, then render the map. */
	async function loadRomForMaps() {
		if ((await rom.require()) && !mapStarted) renderMaps();
	}

	/** Show a route in the dialog, replacing any route already shown. */
	function showRoute(target: RouteTarget, name: string) {
		if (!session || !routeDialog) return;
		let tile: Tile | null = null;
		if (target.kind === 'location') tile = tiles[target.index] ?? null;
		else if (target.kind === 'flag' && target.index === spoiler?.goal_flag) tile = ganonTile;
		activeRow = null;
		hoveredPoint = null;
		const traced = session.traceRoute(target);
		route = {
			target,
			tile,
			name: tile ? tile.item : name,
			title: `Route to ${tile ? tile.item : name}`,
			subtitle: tile ? tile.location : TARGET_KINDS[target.kind],
			steps: traced?.rows ?? null,
			heldItems: traced?.held_items ?? [],
			collected: traced?.collected ?? []
		};
		if (routeDialog.open) routeList?.scrollTo(0, 0);
		else routeDialog.showModal();
		if (!mapStarted) void startMaps();
	}

	/** The routes shown before the current one, through the dependencies followed from them, most recent last. */
	let routeHistory = $state<{ target: RouteTarget; name: string }[]>([]);

	/** Show a dependency's route, keeping the current route to go back to. */
	function followDependency(target: RouteTarget, name: string) {
		routeHistory.push({ target: route!.target, name: route!.name });
		showRoute(target, name);
	}

	/** Show the route the current one was followed from. */
	function goBack() {
		const previous = routeHistory.pop()!;
		showRoute(previous.target, previous.name);
	}

	/** Expand or collapse every group of the shown route. */
	function setGroupsOpen(open: boolean) {
		for (const group of routeList!.querySelectorAll('details')) group.open = open;
	}

	interface RouteGroup {
		/** The connection and room entered, such as "Cross West to Swamp Ruins". */
		title: string;
		/** Steps with their positions in the route, so each state is compared with the previous step's. */
		steps: { step: RouteRow; index: number }[];
	}

	/** The shown route's steps, grouped into runs within one room and world. */
	const routeGroups = $derived.by(() => {
		const groups: RouteGroup[] = [];
		for (const [index, step] of (route?.steps ?? []).entries()) {
			if (step.entered !== null) {
				groups.push({ title: step.entered, steps: [] });
			}
			groups.at(-1)?.steps.push({ step, index });
		}
		return groups;
	});

	interface RoutePoint {
		point: MapPoint;
		/** The step the point comes from. */
		step: number;
		/** Whether the travel to the point from the previous one is a warp or interior travel. */
		indirect: boolean;
	}

	/** The shown route's map points, in order. */
	const routePoints = $derived.by(() => {
		const points: RoutePoint[] = [];
		let indirect = false;
		for (const [index, step] of (route?.steps ?? []).entries()) {
			if (step.indirect) indirect = true;
			for (const point of step.points) {
				points.push({ point, step: index, indirect });
				indirect = false;
			}
		}
		return points;
	});

	/**
	 * The index of the point where the progress through a step ends: the first point after the step, or the route's
	 * last. So a step entering a room shows the travel through the room, up to the point where the route leaves it.
	 */
	function findProgressEnd(stepIndex: number): number {
		for (const [index, { step }] of routePoints.entries()) {
			if (step > stepIndex) return index;
		}
		return routePoints.length - 1;
	}

	/**
	 * The index of the point where the progress shown by a group's heading ends: where the route has just entered the
	 * group's room, at the last point of its first step, or with none, where the previous row's progress ends. Going
	 * down the rows, a crossing's near point thus ends the previous group, its far point the heading, and the point where
	 * the route leaves the room the crossing's own row.
	 */
	function findEntryEnd(stepIndex: number): number {
		let end = findProgressEnd(stepIndex - 1);
		for (const [index, { step }] of routePoints.entries()) {
			if (step === stepIndex) end = index;
		}
		return end;
	}

	interface MapLine {
		world: MapPoint['world'];
		/** Whether the line is a warp or interior travel rather than overworld travel. */
		dotted: boolean;
		/** Whether the line ends at or before the active progress's end point. */
		progress: boolean;
		/**
		 * The length before the line of its run of travel in one world and of one kind, in map pixels, which offsets its
		 * dash pattern. Each run starts its pattern afresh, and a line split from a run where the progress ends continues
		 * it, so the patterns stay aligned wherever the progress ends.
		 */
		offset: number;
		/** SVG polyline points. */
		points: string;
	}

	/**
	 * The shown route as lines between its map points, split where the world, the kind of travel, or the progress
	 * changes.
	 */
	const mapRoute = $derived.by(() => {
		const lines: MapLine[] = [];
		let start: MapPoint | null = null;
		let end: MapPoint | null = null;
		let runLength = 0;
		for (const [index, { point, indirect }] of routePoints.entries()) {
			const progress = activeEnd !== null && index <= activeEnd;
			// A repeated point, such as leaving through the door just entered, only changes the current world.
			if (end && (end.x !== point.x || end.y !== point.y)) {
				// A line takes the world of its starting point.
				const last = lines.at(-1);
				const sameRun = last && last.world === end.world && last.dotted === indirect;
				if (sameRun && last.progress === progress) {
					last.points += ` ${point.x},${point.y}`;
				} else {
					if (!sameRun) runLength = 0;
					lines.push({
						world: end.world,
						dotted: indirect,
						progress,
						offset: runLength,
						points: `${end.x},${end.y} ${point.x},${point.y}`
					});
				}
				runLength += Math.hypot(point.x - end.x, point.y - end.y);
			} else if (!end) {
				start = point;
			}
			end = point;
		}
		// A five-pointed star marking the end, as SVG polygon points.
		let star = '';
		if (end) {
			for (let corner = 0; corner < 10; corner++) {
				const radius = corner % 2 === 0 ? 4.75 : 2;
				const angle = (corner * Math.PI) / 5 - Math.PI / 2;
				star += `${end.x + radius * Math.cos(angle)},${end.y + radius * Math.sin(angle)} `;
			}
		}
		return { lines, start, end, star };
	});

	/** The progress end's dot pulses slower with a reduced-motion preference, which its SVG animation can't query itself. */
	const reducedMotion = new MediaQuery('prefers-reduced-motion: reduce');

	/** The index in `routePoints` of the point the mouse is over on the map. */
	let hoveredPoint = $state<number | null>(null);

	/** How far from a point, in map pixels, the mouse can be to hover or click it. */
	const POINT_REACH = 20;

	/**
	 * Hover the route point nearest the mouse within reach, preferring the shown world's where points coincide, as at a
	 * crossing between worlds.
	 */
	function hoverNearestPoint(event: MouseEvent) {
		const rect = (event.currentTarget as SVGSVGElement).getBoundingClientRect();
		const x = ((event.clientX - rect.left) * 320) / rect.width;
		const y = ((event.clientY - rect.top) * 320) / rect.height;
		let nearest: number | null = null;
		let nearestDistance = POINT_REACH;
		for (const [index, { point }] of routePoints.entries()) {
			const distance = Math.hypot(point.x - x, point.y - y);
			if (
				distance < nearestDistance ||
				(distance === nearestDistance && nearest !== null && point.world === mapWorld)
			) {
				nearest = index;
				nearestDistance = distance;
			}
		}
		hoveredPoint = nearest;
	}

	/**
	 * End the progress at a point clicked on the map, making active the row reaching it: the last whose own progress
	 * ends at the point, or with none, the first whose progress passes it. So a crossing's near point makes active the
	 * last step before the crossing, and its far point the crossing. Its group opens and the route scrolls to it.
	 */
	function selectPoint(pointIndex: number) {
		let index = -1;
		for (let step = 0; step < route!.steps!.length; step++) {
			const end = findProgressEnd(step);
			if (end === pointIndex) {
				index = step;
			} else if (end > pointIndex) {
				if (index < 0) index = step;
				break;
			}
		}
		activeRow = { index, heading: false, point: pointIndex };
		const row = routeList!.querySelector(`[data-step="${index}"]`)!;
		const group = row.closest('details')!;
		group.open = true;
		// Scroll as little as possible to show the most of these that fits below the toolbar: the group's heading through
		// the next group's heading, so the whole group is plainly in view; else the whole group; else its heading through
		// the row; else the row.
		const top =
			routeList!.getBoundingClientRect().top +
			routeList!.querySelector('.route-toolbar')!.clientHeight;
		const bottom = routeList!.getBoundingClientRect().bottom;
		const headingTop = group.querySelector('summary')!.getBoundingClientRect().top;
		const rowRect = row.getBoundingClientRect();
		const ranges = [
			[headingTop, group.getBoundingClientRect().bottom],
			[headingTop, rowRect.bottom],
			[rowRect.top, rowRect.bottom]
		];
		const nextHeading = group.nextElementSibling?.querySelector('summary');
		if (nextHeading) ranges.unshift([headingTop, nextHeading.getBoundingClientRect().bottom]);
		for (const [rangeTop, rangeBottom] of ranges) {
			if (rangeBottom - rangeTop > bottom - top) continue;
			if (rangeTop < top) routeList!.scrollBy(0, rangeTop - top);
			else if (rangeBottom > bottom) routeList!.scrollBy(0, rangeBottom - bottom);
			break;
		}
	}

	interface StatePart {
		/** Icon name, as for `getItemLevelIcon`. */
		icon?: string;
		/** Alternative text for the icon. */
		label?: string;
		text: string;
		/** The refills of this resource that the step depends on. */
		refills?: { target: RouteTarget; name: string; linkText: string }[];
	}

	/** State before any usage, which the first row is compared against. */
	const UNUSED_STATE: RouteState = {
		form: 'Link',
		health_used: 0,
		health_remaining: null,
		magic_used: 0,
		bombs_used: 0,
		arrows_used: 0,
		bottles_used: 0,
		fake_world: false,
		followers: []
	};

	/** Unicode fraction characters, by the number of eighths. */
	const EIGHTHS = ['', '⅛', '¼', '⅜', '½', '⅝', '¾', '⅞'];

	/** Format a health amount in eighths of a heart as a mixed number of hearts, e.g. 10 as "1¼". */
	function formatHearts(eighths: number): string {
		const whole = Math.floor(eighths / 8);
		const fraction = EIGHTHS[eighths % 8];
		return whole === 0 && fraction ? fraction : `${whole}${fraction}`;
	}

	/**
	 * Describe the components that differ from the previous row, or on the first row from an unused state, and the
	 * resources that the step depends on refills of.
	 */
	function describeState(
		{ state, dependencies }: RouteRow,
		previous: RouteState = UNUSED_STATE
	): StatePart[] {
		const parts: StatePart[] = [];
		if (state.form !== previous.form) parts.push({ text: state.form });
		if (
			state.health_used !== previous.health_used ||
			state.health_remaining !== previous.health_remaining
		) {
			parts.push({
				icon: 'resource_heart',
				label: state.health_remaining === null ? 'Hearts used' : 'Hearts remaining',
				text:
					state.health_remaining === null
						? formatHearts(state.health_used ?? 0)
						: `${formatHearts(state.health_remaining)} left`
			});
		}
		const counters: [number, number, string, string][] = [
			[state.magic_used, previous.magic_used, 'resource_magic', 'Magic used'],
			[state.bombs_used, previous.bombs_used, 'resource_bomb', 'Bombs used'],
			[state.arrows_used, previous.arrows_used, 'arrow', 'Arrows used'],
			[state.bottles_used, previous.bottles_used, 'bottle', 'Bottles used']
		];
		for (const [value, previousValue, icon, label] of counters) {
			const refills: StatePart['refills'] = [];
			for (const { target, name } of dependencies) {
				if (target?.kind !== 'refill' || REFILL_ICONS[target.index] !== icon) continue;
				// The number of bottles used does not tell their contents, so the link does.
				refills.push({ target, name, linkText: icon === 'bottle' ? name : 'refill' });
			}
			if (value !== previousValue || refills.length)
				parts.push({ icon, label, text: `${value}`, refills });
		}
		if (state.fake_world !== previous.fake_world) {
			parts.push({ text: state.fake_world ? 'Fake world' : 'Real world' });
		}
		const followers = state.followers.join(' or ');
		if (followers !== previous.followers.join(' or ')) {
			parts.push({ text: followers ? `Follower: ${followers}` : 'No follower' });
		}
		return parts;
	}

	/** How to show the held items that are totals rather than levels, by item. */
	const HELD_TOTALS: Record<string, { icon: string; label: string }> = {
		bottle: { icon: 'bottle', label: ITEM_LABELS.bottle },
		heart_container: { icon: 'resource_heart', label: 'Heart capacity' },
		bomb_capacity_upgrade: { icon: 'resource_bomb', label: 'Bomb capacity' },
		arrow_capacity_upgrade: { icon: 'arrow', label: 'Arrow capacity' }
	};

	/** The collected copy that brought a held item to its level, or null if it is a starting item. */
	function findHeldSource({ item, amount }: HeldItem, collected: number[]): Tile | null {
		const copies: Tile[] = [];
		for (const index of collected) {
			if (spoiler!.locations[index].item === item) copies.push(tiles[index]);
		}
		copies.sort((a, b) => a.level - b.level);
		return copies[amount - 1 - (startingCounts[item] ?? 0)] ?? null;
	}

	/** Name of a difficulty tier of a route's steps. */
	function getDifficultyLabel(tier: number): string {
		return settingsData.presets.skill[tier]?.label ?? 'Ignored';
	}

	/** Location indices of the seed's progression, the only ones shown in rows by some views. */
	const needed = $derived(new Set(spoiler?.needed));

	/** Tiles for every location with an item, by location index, including those the view's rows leave out. */
	const tiles = $derived.by(() => {
		const result: Record<number, Tile> = {};
		if (!spoiler) return result;
		// Progressive levels count the copies shown in rows first, so that the rows skip no level: in row order, then in
		// order within a row, which is catalog order in a sphere, and in a hint step the saved order, which puts copies of
		// an item in the order a player reaches them. Copies left out of the rows follow, by sphere, then those without
		// one in catalog order.
		const ordered: SpoilerEntry[] = [];
		for (const group of [...spoiler.rows, spoiler.unreachable]) {
			for (const entry of group) {
				if (!modeInfo.needed || needed.has(entry.location_idx)) ordered.push(entry);
			}
		}
		for (const group of [...spoiler.rows, spoiler.locations]) ordered.push(...group);
		const levels: Record<string, number> = { ...startingCounts };
		for (const entry of ordered) {
			if (entry.item === null || entry.item === 'nothing' || result[entry.location_idx]) continue;
			const level = (levels[entry.item] ?? 0) + 1;
			levels[entry.item] = level;
			result[entry.location_idx] = {
				icon: getItemLevelIcon(entry.item, level),
				item: describe(entry.item, entry),
				level,
				location: entry.location,
				target: { kind: 'location', index: entry.location_idx }
			};
		}
		return result;
	});

	/** Defeating Ganon with enough crystals, the goal, shown with the skull that marks Ganon's Tower on the world map. */
	const ganonTile = $derived<Tile | null>(
		spoiler && {
			icon: ganonIcon,
			item: 'Ganon',
			level: 1,
			location: 'Goal',
			target: { kind: 'flag', index: spoiler.goal_flag }
		}
	);

	/**
	 * Every search record in the order results are listed: targets by row, then routable targets the view gives no row,
	 * then those without a route, then items with no copy placed. Within each, catalog order.
	 */
	const searchRecords = $derived.by(() => {
		const result: SearchRecord[] = [];
		if (!spoiler) return result;
		const locationRows: Record<number, number> = {};
		for (const [row, entries] of spoiler.rows.entries()) {
			for (const entry of entries) locationRows[entry.location_idx] = row;
		}
		const ranked: { rank: number; record: SearchRecord }[] = [];
		function add(record: SearchRecord, routable: boolean, row: number | null) {
			let rank: number;
			if (routable && row !== null) {
				rank = row;
				record.row = `Step ${row + 1}`;
			} else if (routable) {
				rank = 1e6;
			} else {
				rank = 2e6;
				record.row = 'No route';
			}
			ranked.push({ rank, record });
		}
		const placed: Record<string, boolean> = {};
		for (const entry of spoiler.locations) {
			let title = 'No item';
			if (entry.item === 'nothing') title = 'Nothing';
			else if (entry.item !== null) title = describe(entry.item, entry);
			if (entry.item !== null) placed[entry.item] = true;
			const record: SearchRecord = {
				icon: tiles[entry.location_idx]?.icon ?? null,
				flag: false,
				title,
				detail: entry.location,
				name: entry.location,
				row: '',
				target: entry.routable ? { kind: 'location', index: entry.location_idx } : null,
				text: `${title} ${entry.location}`.toLowerCase()
			};
			add(record, entry.routable, locationRows[entry.location_idx] ?? null);
		}
		const ocarina = spoiler.ocarina;
		add(
			{
				icon: getItemLevelIcon('ocarina', 1),
				flag: false,
				title: 'Ocarina activated',
				detail: 'Ocarina',
				name: 'Ocarina activated',
				row: '',
				target: ocarina.routable ? { kind: 'ocarina' } : null,
				text: 'ocarina activated'
			},
			ocarina.routable,
			ocarina.row
		);
		for (const refill of spoiler.refills) {
			add(
				{
					icon: getItemLevelIcon(REFILL_ICONS[refill.index], 1),
					flag: false,
					title: refill.name,
					detail: TARGET_KINDS.refill,
					name: refill.name,
					row: '',
					target: refill.routable ? { kind: 'refill', index: refill.index } : null,
					text: refill.name.toLowerCase()
				},
				refill.routable,
				refill.row
			);
		}
		for (const flag of spoiler.flags) {
			const goal = flag.index === spoiler.goal_flag;
			add(
				{
					icon: goal ? ganonIcon : null,
					flag: true,
					title: flag.name,
					detail: 'Flag',
					name: flag.name,
					row: '',
					target: flag.routable ? { kind: 'flag', index: flag.index } : null,
					text: flag.name.toLowerCase()
				},
				flag.routable,
				goal ? spoiler.goal_row : flag.row
			);
		}
		for (const item of items) {
			if (placed[item.name] || item.name === 'nothing') continue;
			ranked.push({
				rank: 4e6,
				record: {
					icon: getItemLevelIcon(item.name, 1),
					flag: false,
					title: item.label,
					detail: 'None placed',
					name: item.label,
					row: '',
					target: null,
					text: item.label.toLowerCase()
				}
			});
		}
		ranked.sort((a, b) => a.rank - b.rank);
		for (const { record } of ranked) result.push(record);
		return result;
	});

	const rows = $derived.by(() => {
		if (!spoiler) return [];
		const result: Row[] = [];
		const progression = modeInfo.grouping === 'progression';
		const groups: { title: string; entries: SpoilerEntry[]; ganon: boolean }[] = [];
		for (const [index, entries] of spoiler.rows.entries()) {
			groups.push({ title: `${index + 1}`, entries, ganon: spoiler.goal_row === index });
		}
		// Ganon may first be defeated after the last row's items are collected.
		if (spoiler.goal_row !== null && spoiler.goal_row >= spoiler.rows.length) {
			groups.push({ title: `${spoiler.rows.length + 1}`, entries: [], ganon: true });
		}
		// Progression steps list only needed items, so locations they never reach are not shown.
		const unreachable = progression ? [] : spoiler.unreachable;
		if (unreachable.length || spoiler.goal_row === null) {
			groups.push({ title: 'Unreachable', entries: unreachable, ganon: spoiler.goal_row === null });
		}
		for (const [index, group] of groups.entries()) {
			const ranked: { rank: number; tile: Tile }[] = [];
			for (const entry of group.entries) {
				if (modeInfo.needed && !needed.has(entry.location_idx)) continue;
				const tile = tiles[entry.location_idx];
				if (!tile || entry.item === null) continue;
				ranked.push({ rank: getRank(entry.item), tile });
			}
			// Hint steps keep their saved order, the order in which the fortune tellers give their hints.
			if (!progression) ranked.sort((a, b) => a.rank - b.rank);
			const rowTiles: Tile[] = [];
			for (const { tile } of ranked) rowTiles.push(tile);
			if (group.ganon) rowTiles.push(ganonTile!);
			if (rowTiles.length === 0) continue;
			result.push({ index, title: group.title, tiles: rowTiles });
		}
		return result;
	});

	function checkSameTarget(a: RouteTarget, b: RouteTarget): boolean {
		return a.kind === b.kind && a.index === b.index;
	}

	/** The row label of the route's target, as in search, such as "Step 7"; empty if it has no row. */
	const routeRowLabel = $derived.by(() => {
		if (!route) return '';
		for (const record of searchRecords) {
			if (record.target && checkSameTarget(record.target, route.target)) return record.row;
		}
		return '';
	});

	/** The tiles of the row showing the route's target; empty if no row does. */
	const stepTiles = $derived.by(() => {
		if (!route) return [];
		for (const row of rows) {
			for (const tile of row.tiles) {
				if (checkSameTarget(tile.target, route.target)) return row.tiles;
			}
		}
		return [];
	});

	function describe(item: string, entry: SpoilerEntry): string {
		if (entry.key_name) return entry.key_name;
		const label = ITEM_LABELS[item] ?? item;
		if (entry.dungeon) return `${label} for ${entry.dungeon}`;
		return label;
	}
</script>

<!-- A step's line: the strat and the node reached. Strat names are tinted by the difficulty of the skills the route
     uses for the step. "Go to" and synthesized names (of steps without a strat page) are too if it is above the
     easiest, and otherwise muted, like the connecting words. -->
{#snippet stepText(step: RouteRow)}
	{#if !step.strat}
		<span class="connector">Start at</span> {step.node}
	{:else if step.stays}
		{@render stratName(step, step.strat, !step.strat_link)}
	{:else if step.strat === 'Base' || step.strat.startsWith('Base ')}
		{@render stratName(step, 'Go to', true)} {step.node}
	{:else}
		{@render stratName(step, step.strat, !step.strat_link)} <span class="connector">to</span>
		{step.node}
	{/if}
{/snippet}

{#snippet stratName(step: RouteRow, name: string, mutedIfEasiest: boolean)}
	{#if mutedIfEasiest && step.difficulty === 0}
		<span class="connector">{name}</span>
	{:else}
		{@const difficulty = getDifficultyLabel(step.difficulty)}
		<span class="strat-name {getDifficultyClass(difficulty)}">{name}</span>
	{/if}
{/snippet}

{#snippet tileButton(tile: Tile, icon: string | null, onclick: (event: MouseEvent) => void)}
	<button
		type="button"
		class="tile"
		title={`${tile.item}\n${tile.location}`}
		aria-label="Show a route to {tile.item} at {tile.location}"
		{onclick}
	>
		<img src={icon} alt="" />
	</button>
{/snippet}

<!-- Route lines on the map: those in the other world first, so the shown world's lines are drawn on top. The route's
     progress through the active row is green. -->
{#snippet routeLines(lines: MapLine[])}
	{#each [false, true] as shown (shown)}
		{#each lines as line, lineIndex (lineIndex)}
			{#if (line.world === mapWorld) === shown}
				<!-- A black casing under the line, so it stands out from the map. -->
				<polyline
					points={line.points}
					class="route-line casing"
					class:dotted={line.dotted}
					class:dashed={!line.dotted}
					style:--offset="{line.offset}px"
				/>
				<polyline
					points={line.points}
					class="route-line"
					class:dotted={line.dotted}
					class:dashed={!line.dotted}
					class:progress={line.progress}
					class:other-world={!shown}
					style:--offset="{line.offset}px"
				/>
			{/if}
		{/each}
	{/each}
{/snippet}

{#if error}
	<div class="alert alert-danger small py-2 px-3" role="alert">
		Couldn't compute the spoiler: {error}
	</div>
{:else if !spoiler}
	<p class="text-body-secondary" role="status">
		<span class="spinner-border spinner-border-sm me-1" aria-hidden="true"></span>
		Computing the spoiler…
	</p>
{:else}
	<div class="d-flex flex-wrap gap-2 mb-2">
		<button
			type="button"
			class="btn btn-sm btn-outline-secondary"
			onclick={() => (revealed = Infinity)}
		>
			Reveal all
		</button>
		<button type="button" class="btn btn-sm btn-outline-secondary" onclick={() => (revealed = 0)}>
			Hide all
		</button>
		<div class="d-flex align-items-center gap-1 ms-auto">
			<label class="visually-hidden" for="spoiler-mode">View</label>
			<select
				id="spoiler-mode"
				class="form-select form-select-sm"
				value={mode}
				onchange={(e) => selectMode(e.currentTarget.value as Mode)}
			>
				{#each MODES as m (m.value)}
					<option value={m.value} disabled={m.needed && spoiler.needed.length === 0}
						>{m.label}</option
					>
				{/each}
			</select>
			<button
				type="button"
				class="btn btn-link btn-sm p-0 help"
				aria-label="Help: spoiler views"
				onclick={() => modeHelpDialog?.showModal()}
			>
				<i class="bi bi-info-circle"></i>
			</button>
		</div>
	</div>
	<!-- Escape, Close or a click on the backdrop closes it. `autofocus` makes `showModal()` focus the dialog itself
	     rather than its first button. -->
	<!-- svelte-ignore a11y_autofocus -->
	<dialog
		bind:this={modeHelpDialog}
		autofocus
		class="help-dialog"
		aria-labelledby="spoiler-mode-help-title"
		onclick={(e) => {
			if (e.target === modeHelpDialog) modeHelpDialog.close();
		}}
	>
		<div class="d-flex align-items-center px-4 py-3 border-bottom">
			<h2 id="spoiler-mode-help-title" class="h5 fw-bold mb-0 me-auto">Spoiler views</h2>
			<button
				type="button"
				class="btn-close"
				aria-label="Close"
				onclick={() => modeHelpDialog?.close()}
			></button>
		</div>
		<div class="p-4">
			<ul class="mb-0">
				<li>
					<strong>Full spheres:</strong> Each row is a sphere: the items collectible once all items in
					earlier rows are collected.
				</li>
				<li>
					<strong>Hint steps:</strong> Each row is the set of important items needed to reach the following
					step. This is the sequence of the in-game fortune tellers' hints. Health items are left out,
					along with keys that are only randomized within their own dungeon.
				</li>
				<li>
					<strong>Simple spheres:</strong> A simplified sphere view. Items are filtered to those that appear
					in the hint steps. Keys, pendants, and crystals can be used in the row where they are collected,
					so items reached with them appear in the same row too, reducing the number of rows.
				</li>
			</ul>
			<div class="d-flex justify-content-end mt-3">
				<button
					type="button"
					class="btn btn-outline-secondary btn-sm"
					onclick={() => modeHelpDialog?.close()}>Close</button
				>
			</div>
		</div>
	</dialog>
	<SpoilerSearch
		records={searchRecords}
		onselect={(target, name) => {
			routeHistory = [];
			showRoute(target, name);
		}}
	/>
	<p class="small text-body-secondary">
		{#if modeInfo.grouping === 'progression'}
			Each row is a step: the items needed by then, once all items in earlier rows are collected.
		{:else}
			<!-- REVIEW: -->
			Each row is a step: the items collectible once all items in earlier rows are collected.
		{/if}
		Click a row to reveal it and the rows above it, and click an item to show a route to it.
	</p>
	<div class="rows">
		{#each rows as row (row.index)}
			<!-- The row number is the keyboard-accessible reveal control; its clicks bubble here. -->
			<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
			<div class="row-button" onclick={() => (revealed = row.index + 1)}>
				<button
					type="button"
					class="row-label"
					aria-label="Reveal rows through {row.title} and hide the rest">{row.title}</button
				>
				<span class="tiles">
					{#if row.index < revealed}
						{#each row.tiles as tile, tileIndex (tileIndex)}
							{@render tileButton(tile, tile.icon, (event) => {
								event.stopPropagation();
								routeHistory = [];
								showRoute(tile.target, tile.item);
							})}
						{/each}
					{:else}
						{#each row.tiles as tile (tile)}
							<span class="tile hidden-tile"
								><i class="bi bi-question-lg" aria-hidden="true"></i></span
							>
						{/each}
					{/if}
				</span>
			</div>
		{/each}
	</div>
	<!-- Escape, Close or a click on the backdrop closes it. `autofocus` makes `showModal()` focus the dialog
	     itself rather than its close button. -->
	<dialog
		bind:this={routeDialog}
		autofocus
		class="route-dialog"
		aria-labelledby="spoiler-route-title"
		onclick={(e) => {
			if (e.target === routeDialog) routeDialog.close();
		}}
		onclose={() => {
			route = null;
			routeHistory = [];
		}}
	>
		{#if route}
			<div class="d-flex align-items-center gap-2 px-4 py-3 border-bottom">
				{#if route.tile}
					<span class="tile">
						<img src={route.tile.icon} alt="" />
					</span>
				{/if}
				<div class="me-auto">
					<h2 id="spoiler-route-title" class="h5 fw-bold mb-0">
						{#if routeRowLabel}{routeRowLabel}:{/if}
						{route.title}
						{#if route.steps}
							{@const difficulty = getDifficultyLabel(
								Math.max(...route.steps.map((step) => step.difficulty))
							)}
							- <span class={getDifficultyClass(difficulty)}>{difficulty}</span>
						{/if}
					</h2>
					<div class="small text-body-secondary">{route.subtitle}</div>
				</div>
				<button
					type="button"
					class="btn-close"
					aria-label="Close"
					onclick={() => routeDialog?.close()}
				></button>
			</div>
			<div class="route-body">
				<div class="route-list" bind:this={routeList}>
					{#if route.steps}
						<div class="route-summary small">
							<div class="summary-heading">Previously collectible</div>
							<div class="held-totals">
								{#each route.heldItems as { item, amount } (item)}
									{@const total = HELD_TOTALS[item]}
									{#if total}
										<span class="state-part">
											<img
												class={total.icon}
												src={getItemLevelIcon(total.icon, 1)}
												alt={total.label}
												title={total.label}
											/>
											{item === 'heart_container' ? formatHearts(amount) : amount}
										</span>
									{/if}
								{/each}
							</div>
							<div class="held-items">
								{#each route.heldItems as held (held.item)}
									{#if !HELD_TOTALS[held.item]}
										{@const icon = getItemLevelIcon(held.item, held.amount)}
										{@const source = findHeldSource(held, route.collected)}
										{#if source}
											{@render tileButton(source, icon, () =>
												followDependency(source.target, source.item)
											)}
										{:else}
											<span class="tile" title={ITEM_LABELS[held.item]}>
												<img src={icon} alt={ITEM_LABELS[held.item]} />
											</span>
										{/if}
									{/if}
								{/each}
							</div>
							{#if stepTiles.length}
								<div class="summary-heading mt-2">Collectible on this step</div>
								<div class="held-items">
									{#each stepTiles as tile, tileIndex (tileIndex)}
										{#if checkSameTarget(tile.target, route.target)}
											<span class="tile current" title={`${tile.item}\n${tile.location}`}>
												<img src={tile.icon} alt={tile.item} />
											</span>
										{:else}
											<!-- The Back button keeps returning to the same route, however many items are viewed here. -->
											{@render tileButton(tile, tile.icon, () => showRoute(tile.target, tile.item))}
										{/if}
									{/each}
								</div>
							{/if}
						</div>
					{/if}
					{#if route.steps || routeHistory.length}
						<div class="route-toolbar">
							{#if route.steps}
								<button
									type="button"
									class="btn btn-sm btn-outline-secondary"
									onclick={() => setGroupsOpen(true)}
								>
									Expand all
								</button>
								<button
									type="button"
									class="btn btn-sm btn-outline-secondary"
									onclick={() => setGroupsOpen(false)}
								>
									Collapse all
								</button>
							{/if}
							{#if routeHistory.length}
								{@const previous = routeHistory[routeHistory.length - 1]}
								<button
									type="button"
									class="btn btn-sm btn-outline-secondary ms-auto back"
									title="Back to {previous.name}"
									onclick={goBack}
								>
									<i class="bi bi-arrow-left me-1" aria-hidden="true"></i>Back to {previous.name}
								</button>
							{/if}
						</div>
					{/if}
					{#if route.steps}
						<!-- Recreated for each route shown, so its groups start collapsed. -->
						{#key route.target}
							{#each routeGroups as group, groupIndex (groupIndex)}
								{@const firstIndex = group.steps[0].index}
								<details>
									<summary
										class="route-group-title"
										class:active={activeRow?.heading && activeRow.index === firstIndex}
										onmouseenter={() =>
											(activeRow = { index: firstIndex, heading: true, point: null })}
										onfocus={() => (activeRow = { index: firstIndex, heading: true, point: null })}
									>
										{group.title}
									</summary>
									{#each group.steps as { step, index } (index)}
										{@const stateParts = describeState(step, route.steps[index - 1]?.state)}
										<!-- Hovering only previews what focusing the row's link also shows. -->
										<!-- svelte-ignore a11y_no_static_element_interactions -->
										<div
											class="route-step"
											data-step={index}
											class:active={activeRow && !activeRow.heading && activeRow.index === index}
											onmouseenter={() => (activeRow = { index, heading: false, point: null })}
											onfocusin={() => (activeRow = { index, heading: false, point: null })}
										>
											{#if step.strat_link}
												<a
													class="step-line"
													href={resolve('/logic/[roomId]/[stratId]', {
														roomId: String(step.strat_link[0]),
														stratId: String(step.strat_link[1])
													})}
													target="_blank"
													rel="noopener">{@render stepText(step)}</a
												>
											{:else if step.strat}
												<!-- A synthesized step links to the logic page of the room reached. -->
												<a
													class="step-line"
													href={resolve('/logic/[roomId]', { roomId: String(step.room_id) })}
													target="_blank"
													rel="noopener">{@render stepText(step)}</a
												>
											{:else}
												<div class="step-line">{@render stepText(step)}</div>
											{/if}
											<div class="route-detail small text-body-secondary">
												{#each step.dependencies as { target, name } (name)}
													<!-- Refills are linked from the resource they refill. -->
													{#if target?.kind !== 'refill'}
														<div>
															{#if target}
																<button
																	type="button"
																	class="btn btn-link btn-sm p-0 text-start dependency"
																	onclick={() => followDependency(target, name)}
																	><i class="bi bi-flag me-1" aria-hidden="true"></i>{name}</button
																>
															{:else}
																{name}
															{/if}
														</div>
													{/if}
												{/each}
												{#if stateParts.length}
													<div>
														{#each stateParts as part, partIndex (partIndex)}
															<span class="state-part">
																{#if part.icon}<img
																		class={part.icon}
																		src={getItemLevelIcon(part.icon, 1)}
																		alt={part.label}
																		title={part.label}
																	/>{/if}<span
																	>{part.text}{#if part.refills?.length}&nbsp;({#each part.refills as refill, refillIndex (refill.name)}{#if refillIndex},&nbsp;{/if}<button
																				type="button"
																				class="btn btn-link btn-sm p-0 border-0 align-baseline dependency"
																				onclick={() => followDependency(refill.target, refill.name)}
																				>{refill.linkText}</button
																			>{/each}){/if}</span
																>
															</span>
														{/each}
													</div>
												{/if}
											</div>
										</div>
									{/each}
								</details>
							{/each}
						{/key}
					{:else}
						<p class="text-body-secondary mb-0">No route found.</p>
					{/if}
				</div>
				<div class="route-map">
					{#if mapError}
						<div class="alert alert-danger small py-2 px-3 mb-0" role="alert">
							Couldn't render the map: {mapError}
						</div>
					{:else if worldMaps}
						<div class="world-map">
							<img
								src={worldMaps[mapWorld === 'light' ? 0 : 1]}
								alt="{mapWorld === 'light' ? 'Light' : 'Dark'} World map"
							/>
							<!-- Overworld travel is dashed, and warps and interiors dotted; travel in the other world is dimmed.
							     Every line animates in the direction of travel. -->
							<!-- The point nearest the mouse within reach can be clicked to end the progress there. The route list
							     offers the same selection from the keyboard. -->
							<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
							<svg
								viewBox="0 0 320 320"
								aria-hidden="true"
								class:pointing={hoveredPoint !== null}
								onmousemove={hoverNearestPoint}
								onmouseleave={() => (hoveredPoint = null)}
								onclick={() => {
									if (hoveredPoint !== null) selectPoint(hoveredPoint);
								}}
							>
								{@render routeLines(mapRoute.lines)}
								{#if mapRoute.start}
									<image
										href={linkHead}
										x={mapRoute.start.x - 6}
										y={mapRoute.start.y - 6}
										width="12"
										height="12"
										class:other-world={mapRoute.start.world !== mapWorld}
									/>
								{/if}
								{#if mapRoute.end}
									<!-- Green once the progress reaches it, in place of the progress end's dot. -->
									<polygon
										points={mapRoute.star}
										class="route-end"
										class:reached={activeEnd === routePoints.length - 1}
										class:other-world={mapRoute.end.world !== mapWorld}
									/>
								{/if}
								<!-- Dots where the active progress ends, in green, and at the point the mouse is over, in white; none
								     at the first and last points, which Link's head and the star mark. -->
								{#each [activeEnd, hoveredPoint] as dotIndex, dotPosition (dotPosition)}
									{#if dotIndex !== null && dotIndex > 0 && dotIndex < routePoints.length - 1}
										{@const dot = routePoints[dotIndex].point}
										<circle
											cx={dot.x}
											cy={dot.y}
											r="2.5"
											class="route-dot"
											class:hovered={dotPosition === 1}
											class:other-world={dot.world !== mapWorld}
										>
											{#if dotPosition === 0}
												<!-- A gentle pulse of the radius, which keeps the dot centered on its point where a
												     scale transform would wobble as it is drawn to pixels. -->
												<animate
													attributeName="r"
													values="2.5;2.875;2.5"
													dur={reducedMotion.current ? '1.6s' : '0.8s'}
													calcMode="spline"
													keySplines="0.42 0 0.58 1; 0.42 0 0.58 1"
													repeatCount="indefinite"
												/>
											{/if}
										</circle>
									{/if}
								{/each}
							</svg>
						</div>
					{:else if mapStarted}
						<p class="text-body-secondary mb-0" role="status">
							<span class="spinner-border spinner-border-sm me-1" aria-hidden="true"></span>
							Rendering the map…
						</p>
					{:else}
						<button type="button" class="btn btn-sm btn-outline-secondary" onclick={loadRomForMaps}>
							Load ROM to show the map
						</button>
					{/if}
				</div>
			</div>
		{/if}
	</dialog>
{/if}

<style>
	.rows {
		display: grid;
		grid-template-columns: auto 1fr;
		align-items: start;
		column-gap: 0.75rem;
	}

	.row-label {
		min-width: 1.5rem;
		padding: 0.375rem 0 0;
		border: none;
		background: none;
		color: inherit;
		font: inherit;
		text-align: right;
		font-weight: 600;
		cursor: pointer;
	}

	.tiles {
		display: flex;
		flex-wrap: wrap;
		gap: 2px;
	}

	/* Spans both columns of .rows, so the number and the gap beside it are part of the button. */
	.row-button {
		grid-column: 1 / -1;
		display: grid;
		grid-template-columns: subgrid;
		align-items: start;
		padding: 0.1875rem 0.375rem;
		border: none;
		border-radius: 4px;
		background: none;
		color: inherit;
		font: inherit;
		cursor: pointer;
		text-align: start;
	}

	.tile {
		padding: 0;
		border: none;
		color: inherit;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border-radius: 4px;
		background: none;
	}

	.tile img {
		width: 32px;
		height: 32px;
		image-rendering: pixelated;
	}

	button.tile {
		transition: transform 0.1s;
	}

	/* In front of the route toolbar, whose background would cover the bottom edge of an enlarged icon above it. */
	.tile.current,
	button.tile:hover {
		position: relative;
		z-index: 2;
		transform: scale(1.5);
	}

	.help {
		border: 0;
		margin-left: 0.25rem;
		opacity: 0.5;
		font-size: 0.85rem;
		line-height: 1;
		color: inherit;
	}

	.help:hover,
	.help:focus-visible {
		opacity: 0.9;
	}

	.help-dialog {
		width: min(32rem, calc(100vw - 2rem));
		padding: 0;
		border: 1px solid var(--bs-border-color);
		border-radius: 0.6rem;
		background: var(--bs-body-bg);
		color: var(--bs-body-color);
	}

	.help-dialog::backdrop {
		background: rgb(0 0 0 / 0.55);
	}

	.help-dialog li + li {
		margin-top: 0.5rem;
	}

	.route-dialog {
		width: min(80rem, calc(100vw - 4rem));
		height: calc(100dvh - 2rem);
		max-height: none;
		padding: 0;
		border: 1px solid var(--bs-border-color);
		border-radius: 0.6rem;
		background: var(--bs-body-bg);
		color: var(--bs-body-color);
	}

	.route-dialog::backdrop {
		background: rgb(0 0 0 / 0.55);
	}

	.route-dialog[open] {
		display: flex;
		flex-direction: column;
	}

	/* The route scrolls beside the map, which stays in place. Sizes are relative to this container. */
	.route-body {
		flex: 1;
		min-height: 0;
		display: flex;
		container-type: size;
	}

	.route-list {
		flex: 1;
		min-width: 0;
		overflow-y: auto;
		padding: 1rem 1.5rem;
	}

	/* The margin offsets the toolbar's negative one. */
	.route-summary {
		margin-bottom: 1rem;
	}

	.summary-heading {
		text-transform: uppercase;
		color: var(--bs-secondary-color);
	}

	.held-items,
	.held-totals {
		display: flex;
		flex-wrap: wrap;
		gap: 2px;
		max-width: 20rem;
		margin-top: 0.25rem;
	}

	.held-items .tile,
	.held-items .tile img,
	.held-totals .state-part img {
		width: 24px;
		height: 24px;
	}

	/* This image is 8x8, unlike the others, which are 16x16. */
	.held-totals .state-part .resource_heart {
		width: 16px;
		height: 16px;
	}

	.held-totals .state-part .arrow {
		width: 12px;
	}

	/* Stays at the top of the route as it scrolls, covering the rows beneath. Sticky offsets are measured inside the
	   list's padding, which the bar covers too. */
	.route-toolbar {
		position: sticky;
		top: -1rem;
		z-index: 1;
		display: flex;
		gap: 0.5rem;
		margin-top: -1rem;
		padding: 1rem 0 0.5rem;
		background: var(--bs-body-bg);
	}

	/* The buttons keep to one line at their full width, except Back, which shrinks to fit, cutting a long name short;
	   the full name is in its tooltip. */
	.route-toolbar .btn {
		flex-shrink: 0;
		white-space: nowrap;
	}

	.route-toolbar .back {
		flex-shrink: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	/* The map fills the height, while leaving the route at least 20rem. */
	.route-map {
		width: min(100cqh - 2rem, 100cqw - 20rem);
		box-sizing: content-box;
		padding: 1rem 1.5rem 1rem 0;
	}

	/* On narrow screens, the map sits on top and the route scrolls below it. */
	@media (max-width: 767.98px) {
		.route-body {
			flex-direction: column;
		}

		.route-map {
			order: -1;
			align-self: center;
			width: min(40cqh, 100cqw - 2rem);
			padding: 0.75rem 1rem 0;
		}
	}

	.route-group-title,
	.route-step {
		border-radius: 0.3rem;
	}

	/* The padding is on the line, so the whole highlighted line is the link. */
	.route-group-title,
	.step-line {
		padding: 0.25rem 0.5rem;
	}

	.route-group-title:hover,
	.route-step:hover,
	.route-group-title.active,
	.route-step.active {
		background: var(--bs-secondary-bg);
	}

	.route-group-title {
		font-weight: 600;
	}

	.route-step {
		margin-left: 1rem;
		overflow-wrap: anywhere;
	}

	.step-line {
		display: block;
		color: inherit;
		text-decoration: none;
	}

	a.step-line:hover {
		text-decoration: underline;
		text-decoration-color: var(--bs-secondary-color);
	}

	.connector {
		color: var(--bs-secondary-color);
	}

	.route-detail {
		padding: 0 0.5rem 0 1.5rem;
	}

	.route-detail > :last-child {
		padding-bottom: 0.25rem;
	}

	/* Aligned by their tops, since their baselines depend on the height of the icon. */
	.state-part {
		display: inline-flex;
		align-items: center;
		vertical-align: top;
		gap: 2px;
		margin-right: 0.5rem;
	}

	.state-part img {
		width: 16px;
		height: 16px;
		image-rendering: pixelated;
	}

	/* The arrow is thin, so it is larger than the other icons, without its image's empty sides. */
	.state-part .arrow {
		width: 10px;
		height: 20px;
		object-fit: cover;
	}

	.dependency {
		font-size: inherit;
	}

	.hidden-tile {
		color: var(--bs-secondary-color);
	}

	.row-button:hover {
		background: var(--bs-secondary-bg);
	}

	.world-map {
		position: relative;
	}

	.world-map img {
		display: block;
		width: 100%;
		image-rendering: pixelated;
	}

	.world-map svg {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		filter: drop-shadow(0 0 1px rgb(0 0 0 / 0.9));
		animation: march 3.9s linear infinite;
	}

	.world-map image {
		image-rendering: pixelated;
	}

	/* Lengths are in map pixels. */
	.route-line {
		stroke-dashoffset: calc(var(--offset) - var(--march));
		fill: none;
		stroke: #fff;
		stroke-width: 1.75;
		stroke-linejoin: round;
	}

	.route-line.dashed {
		stroke-width: 1.5;
		stroke-dasharray: 4 2.5;
	}

	.route-line.dotted {
		stroke-linecap: round;
		stroke-dasharray: 0 3;
	}

	/* After the dash styles, so its widths override theirs: a map pixel and a quarter wider than a dashed line, and for a
	   dotted line, just short of the 3-pixel spacing of the dots, so their casings stay apart. */
	.route-line.casing {
		stroke: #000;
		stroke-width: 2.875;
	}

	/* Each casing dash also reaches 0.625 past both ends of its dash, so the border goes all the way around. */
	.route-line.casing.dashed {
		stroke-width: 2.75;
		stroke-dasharray: 5.25 1.25;
		stroke-dashoffset: calc(var(--offset) - var(--march) + 0.625px);
	}

	.route-line.progress {
		stroke: #00ff00;
	}

	.route-dot {
		fill: #00ff00;
		stroke: #000;
		stroke-width: 0.75;
	}

	.route-dot.hovered {
		fill: #fff;
	}

	.world-map svg.pointing {
		cursor: pointer;
	}

	/* The border is drawn under the fill, so half its width shows outside, matching the lines' borders. */
	.route-end {
		fill: #fff;
		stroke: #000;
		stroke-width: 1.25;
		stroke-linejoin: round;
		paint-order: stroke;
	}

	.route-end.reached {
		fill: #00ff00;
	}

	.other-world {
		opacity: 0.65;
	}

	/*
	 * Every line's pattern is offset by one shared distance, animated on the map, which moves the patterns forward along
	 * their lines at 10 map pixels a second. Being shared keeps the patterns of lines created at different times in
	 * step. It loops at 39 pixels, a whole number of periods of both the dashes (6.5) and the dots (3).
	 */
	@property --march {
		syntax: '<length>';
		inherits: true;
		initial-value: 0px;
	}

	@keyframes march {
		to {
			--march: 39px;
		}
	}

	/* With reduced motion, the patterns move at a quarter speed; they still move, since the motion shows the direction of
	   travel. */
	@media (prefers-reduced-motion: reduce) {
		.world-map svg {
			animation-duration: 15.6s;
		}
	}
</style>
