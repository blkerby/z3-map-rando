<script lang="ts">
	import ChoiceSetting from '$lib/settings/ChoiceSetting.svelte';
	import CountSetting from '$lib/settings/CountSetting.svelte';
	import Group from '$lib/settings/Group.svelte';
	import ItemListSetting from './ItemListSetting.svelte';
	import LevelSetting from '$lib/settings/LevelSetting.svelte';
	import Subsection from '$lib/settings/Subsection.svelte';
	import ToggleSetting from '$lib/settings/ToggleSetting.svelte';
	import { getStore } from '$lib/settings/context';
	import {
		DIFFICULTIES,
		MAP_ITEMS,
		countPool,
		countStartingItems,
		dungeonItemsScope,
		endgameScope,
		firstStepItems,
		fortuneTellerScope,
		getItemIcon,
		itemPoolScope,
		itemProgressionScope,
		startingEquipment,
		startingStateScope,
		notables,
		poolItems,
		proficiencies,
		skillScope,
		tech
	} from './data';

	const store = getStore();

	const ITEM_CATEGORIES = [
		{ id: 'equipment', title: 'Equipment' },
		{ id: 'progressive', title: 'Progressive equipment' },
		{ id: 'resources', title: 'Resources' },
		{ id: 'consumables', title: 'Consumables' }
	];

	/** Item weight groups: the pool items by category. */
	const WEIGHT_GROUPS: { id: string; title: string; items: { name: string; label: string }[] }[] = [];
	for (const category of ITEM_CATEGORIES) {
		const groupItems = poolItems.filter((i) => i.category === category.id);
		WEIGHT_GROUPS.push({ id: category.id, title: category.title, items: groupItems });
	}

	const BOTTLE_CONTENTS = [
		{ value: 'none', label: 'None' },
		{ value: 'empty', label: 'Empty' },
		{ value: 'red_potion', label: 'Red Potion' },
		{ value: 'green_potion', label: 'Green Potion' },
		{ value: 'blue_potion', label: 'Blue Potion' },
		{ value: 'fairy', label: 'Fairy' },
		{ value: 'bee', label: 'Bee' },
		{ value: 'gold_bee', label: 'Golden Bee' }
	];

	const pool = $derived(countPool(store));
	/** Pool items deducted for the starting state, by item name. */
	const deducted = $derived(
		store.get(['item_pool', 'deduct_starting_items']) ? countStartingItems(store) : {}
	);
</script>

<Subsection
	id="skill"
	title="Skill assumptions"
	collapsible
	collapsed
	scope={skillScope}
>
	{#snippet help()}
		<p>This selects which tricks the game may expect you to perform. Items will be placed in locations that can be reached using only the selected tricks.</p>
		<p>Select a preset, then click to expand the section and adjust the individual settings inside.</p>
	{/snippet}
	<Group heading="Proficiencies">
		{#each proficiencies as p (p.id)}
			<LevelSetting
				path={['skill', 'proficiencies', p.id]}
				label={p.name}
				levels={p.levels.map((l) => ({ value: l.level, label: l.level === 0 ? 'Off' : String(l.level) }))}
			>
				{#snippet help()}
					<ul>
						{#each p.levels as l (l.level)}
							{#if l.note !== null}
								<li><strong>Level {l.level}</strong> ({l.difficulty}): {l.note}</li>
							{/if}
						{/each}
					</ul>
				{/snippet}
			</LevelSetting>
		{/each}
	</Group>
	<!-- Techniques and notables by difficulty. Unranked ones (e.g. "Ignored") are not shown and keep their default. -->
	{#each DIFFICULTIES as difficulty (difficulty)}
		<Group heading={difficulty}>
			{#each tech.filter((t) => t.difficulty === difficulty) as t (t.id)}
				<ToggleSetting path={['skill', 'tech', t.id]} label={t.name}>
					{#snippet help()}
						<p>{t.note}</p>
					{/snippet}
				</ToggleSetting>
			{/each}
			{#each notables.filter((n) => n.difficulty === difficulty) as n (`${n.room}/${n.id}`)}
				<ToggleSetting
					path={['skill', 'notables', n.room, n.id]}
					label="{n.roomName}: {n.name}"
				>
					{#snippet help()}
						<p>{n.note}</p>
						{#if n.detailNote !== null}<p>{n.detailNote}</p>{/if}
					{/snippet}
				</ToggleSetting>
			{/each}
		</Group>
	{/each}
</Subsection>

<Subsection
	id="item_progression"
	title="Item progression"
	collapsible
	collapsed
	scope={itemProgressionScope}
>
	{#snippet help()}
		<p>This adjusts how quickly items tend to become available as the game progresses.</p>
		<ul>
			<li><strong>Default:</strong> A generous amount of equipment tends to be available early.</li>
			<li><strong>Tricky:</strong> Equipment tends to become available at a steady rate.</li>
			<li><strong>Slow:</strong> Much of the equipment tends to be available late.</li>
			<li><strong>Challenge:</strong> Like Slow, but more extreme: higher-tiered items are systematically shifted to locations only accessible late in the game.</li>
			<li><strong>Minimal:</strong> Like Challenge, but every item not needed to logically beat Ganon is removed from the game, except maps, compasses, and first-step items.</li>
		</ul>
	{/snippet}
	<Group>
		<ItemListSetting path={['item_progression', 'first_step_items']} label="First step items" items={firstStepItems}>
			{#snippet help()}
				<p>One of each of these items is placed at a location that can be reached at the start of the game, before finding any items other than keys.</p>
			{/snippet}
		</ItemListSetting>
		<ToggleSetting path={['item_progression', 'delay_progression']} label="Delay progression">
			{#snippet help()}
				<p>When enabled, the randomizer applies a second pass to shift items to locations that are accessible as late as possible. Higher-tier items take priority for later locations.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['item_progression', 'drop_unneeded_items']} label="Drop all unneeded items">
			{#snippet help()}
				<p>When enabled, every item not needed to logically beat Ganon is removed (except maps, compasses, and first-step items), leaving its location empty. This can result in some locations being impossible to reach.</p>
				<p>When combined with "Delay progression", this gives a logically minimal seed.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
	<Group heading="Probability weights">
		{#each WEIGHT_GROUPS as group (group.id)}
			<Group heading={group.title} subheading layout="grid">
				{#each group.items as item (item.name)}
					<CountSetting
						path={['item_progression', 'weights', item.name]}
						label={item.label}
						icon={getItemIcon(item.name)}
						min={0.1}
						max={100}
						step={0.1}
					/>
				{/each}
			</Group>
		{/each}
	</Group>
</Subsection>

<Group>
	<ChoiceSetting
		path={['map_layout']}
		label="Map layout"
		options={[
			{ value: 'vanilla', label: 'Vanilla' },
			{ value: 'random', label: 'Randomized' }
		]}
	>
		{#snippet help()}
			<ul>
				<li><strong>Vanilla:</strong> The original overworld map is used, unchanged.</li>
				<li><strong>Randomized:</strong> The overworld areas are shuffled into a new map arrangement.</li>
			</ul>
		{/snippet}
		<ChoiceSetting
			path={['map_connectedness']}
			label="Map connectedness"
			options={[
				{ value: 'open', label: 'Open' },
				{ value: 'balanced', label: 'Balanced' },
				{ value: 'closed', label: 'Closed' }
			]}
			disabled={store.get(['map_layout']) === 'vanilla'}
		>
			{#snippet help()}
			    <p>For Randomized map layouts, this controls how well-connected the maps are on average. Individual maps will vary.</p>
				<ul>
					<li><strong>Open:</strong> Neighboring areas are connected whenever possible.</li>
					<li><strong>Balanced:</strong> Some connections may be closed off; the overall amount of connections is comparable to the vanilla map on average.</li>
					<li><strong>Closed:</strong> More connections are closed off; the traversal options may be fairly limited.</li>
				</ul>
			{/snippet}
		</ChoiceSetting>
	</ChoiceSetting>
</Group>

<Subsection id="dungeon_items" title="Dungeon items" collapsible collapsed scope={dungeonItemsScope}>
	{#snippet help()}
	    <p>This controls the extent to which dungeon items are randomized, including keys, maps, and compasses:</p>
		<ul>
		    <li><strong>Friendly:</strong> Keys, maps and compasses are randomized within their own dungeon. Keys are constrained to be placed in friendly locations, near where they need to be used.</li>
		    <li><strong>Varied:</strong> Similar to Friendly, but keys have more locations where they could be placed.</li>
			<li><strong>Overworld:</strong> Keys, maps and compasses are placed either within their own dungeon or within their same-world overworld, including caves and houses but excluding other dungeons.</li>
			<li><strong>Chaos:</strong> Keys, maps and compasses can appear anywhere in either world, including in other dungeons.</li>
		</ul>
		<p>
		For all settings, each small key opens a specific locked door.
		</p>
		<p>
		All presets except Chaos exclude exceptionally bad key placements, such as a key to the bottom of Ganon's Tower being placed at the top or vice versa.
		</p>
	{/snippet}
	<Group>
		{#each [
			{ id: 'small_keys', label: 'Small keys' },
			{ id: 'big_keys', label: 'Big keys' }
		] as group}
			<ChoiceSetting
				path={['dungeon_items', group.id]}
				label={group.label}
				options={[
					{ value: 'dungeon', label: 'Dungeon' },
					{ value: 'overworld', label: 'Overworld' },
					{ value: 'world', label: 'World' },
					{ value: 'anywhere', label: 'Anywhere' }
				]}
			>
				{#snippet help()}
					<ul>
						<li><strong>Dungeon:</strong> Keys are randomized within their dungeon.</li>
						<li><strong>Overworld:</strong> Keys are randomized within their own dungeon or in the same world's overworld, including caves and houses but excluding other dungeons.</li>
						<li><strong>World:</strong> Keys are randomized within their own world, including in other dungeons and the overworld.</li>
						<li><strong>Anywhere:</strong> Keys are randomized across both worlds, including in other dungeons and the overworld.</li>
					</ul>
				{/snippet}
			</ChoiceSetting>
		{/each}
		<ChoiceSetting
			path={['dungeon_items', 'key_drops']}
			label="Key drops"
			options={[
				{ value: 'fixed', label: 'Fixed' },
				{ value: 'shuffled', label: 'Shuffled' }
			]}
		>
			{#snippet help()}
				<ul>
					<li><strong>Fixed:</strong> Keys from drops, such as pots and enemies, are not randomized, keeping the same placement every game.</li>
					<li><strong>Shuffled:</strong> Key drops follow the same placement rules as other keys.</li>
				</ul>
			{/snippet}
		</ChoiceSetting>
		<ChoiceSetting
			path={['dungeon_items', 'key_restriction']}
			label="Key restriction"
			options={[
				{ value: 'friendly', label: 'Friendly' },
				{ value: 'moderate', label: 'Moderate' },
				{ value: 'unconstrained', label: 'Unconstrained' }
			]}
		>
			{#snippet help()}
				<ul>
					<li><strong>Friendly:</strong> When a Small Key appears in its own dungeon, it follows many restrictions to ensure it is placed conveniently. Small Keys will not be placed in Big Chests.</li>
					<li><strong>Moderate:</strong> When a Small Key appears in its own dungeon, it follows some restrictions to avoid overly inconvenient placements.</li>
					<li><strong>Unconstrained:</strong> Keys are placed without restriction, aside from those imposed by the "Small keys" and "Key drops" settings.</li>
				</ul>
			{/snippet}
		</ChoiceSetting>
		<ChoiceSetting
			path={['dungeon_items', 'maps']}
			label="Maps"
			options={[
				{ value: 'dungeon', label: 'Dungeon' },
				{ value: 'overworld', label: 'Overworld' },
				{ value: 'world', label: 'World' },
				{ value: 'anywhere', label: 'Anywhere' }
			]}
		>
			{#snippet help()}
				<ul>
					<li><strong>Dungeon:</strong> Each dungeon map is placed within its own dungeon. Overworld maps are placed in their own overworld, including caves and houses but excluding dungeons.</li>
					<li><strong>Overworld:</strong> Each dungeon map is randomized in either its own dungeon or in the overworld of the same world, including caves and houses but excluding other dungeons. Overworld maps are placed in their own overworld, again including caves and houses but excluding dungeons.</li>
					<li><strong>World:</strong> Each map is placed within its own world; it can be in other dungeons.</li>
					<li><strong>Anywhere:</strong> Maps can be placed anywhere in either world.</li>
				</ul>
			{/snippet}
		</ChoiceSetting>
		<ChoiceSetting
			path={['dungeon_items', 'compasses']}
			label="Compasses"
			options={[
				{ value: 'dungeon', label: 'Dungeon' },
				{ value: 'overworld', label: 'Overworld' },
				{ value: 'world', label: 'World' },
				{ value: 'anywhere', label: 'Anywhere' }
			]}
		>
			{#snippet help()}
				<ul>
    				<li><strong>Dungeon:</strong> Each dungeon compass is placed within its own dungeon. Overworld compasses are placed in their own overworld, including caves and houses but excluding dungeons.</li>
    				<li><strong>Overworld:</strong> Each dungeon compass is randomized in either its own dungeon or in the overworld of the same world, including caves and houses but excluding other dungeons. Overworld compasses are placed in their own overworld, again including caves and houses but excluding dungeons.</li>
    				<li><strong>World:</strong> Each compass is placed within its own world; it can be in other dungeons.</li>
    				<li><strong>Anywhere:</strong> Compasses can be placed anywhere in either world.</li>
				</ul>
			{/snippet}
		</ChoiceSetting>
	</Group>
</Subsection>

<Subsection id="endgame" title="Endgame" collapsible collapsed scope={endgameScope}>
	{#snippet help()}
		<p>Crystal count requirements and other end-game conditions.</p>
	{/snippet}
	<Group>
		<CountSetting path={['endgame', 'ganons_tower_crystals']} label="Crystals for Ganon's Tower" min={0} max={7}>
			{#snippet help()}
				<p>Crystals needed to open Ganon's Tower.</p>
			{/snippet}
		</CountSetting>
		<CountSetting path={['endgame', 'ganon_crystals']} label="Crystals for Ganon" min={0} max={7}>
			{#snippet help()}
				<p>Crystals needed to face Ganon.</p>
			{/snippet}
		</CountSetting>
		<CountSetting path={['endgame', 'super_bomb_crystals']} label="Crystals for Super Bomb" min={0} max={7}>
			{#snippet help()}
				<p>Crystals needed to buy the Super Bomb.</p>
			{/snippet}
		</CountSetting>
		<ToggleSetting path={['endgame', 'fast_ganon']} label="Fast Ganon">
			{#snippet help()}
				<p>When enabled, the Pyramid hole leading to Ganon is open from the start, so Ganon can be faced without going through Ganon's Tower.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>

<Subsection id="game_behavior" title="Game behavior">
	{#snippet help()}
		<p>Changes to how the game plays, such as non-vanilla mechanics.</p>
	{/snippet}
	<Group>
		<ToggleSetting path={['cross_room_dash']} label="Cross-room dash">
			{#snippet help()}
				<p>While dashing with the Pegasus Boots, Link maintains speed across screen transitions.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>

<Subsection
	id="fortune_teller"
	title="Fortune teller"
	collapsible
	collapsed
	scope={fortuneTellerScope}
>
	{#snippet help()}
		<p>For a price, the in-game fortune teller reveals an item that the player needs next.</p>
		<ul>
			<li><strong>Default:</strong> Hints describe where the item is, and mark its region on the map.</li>
			<li><strong>Disabled:</strong> The fortune tellers give no hints.</li>
			<li><strong>Free:</strong> Like Default, but hints don't cost anything.</li>
			<li><strong>Full:</strong> Like Default, but hints give the item name and describe its location more precisely.</li>
		</ul>
		<p>Individual settings are available to customize this behavior.</p>
	{/snippet}
	<Group>
		<ChoiceSetting
			path={['fortune_teller', 'hint_location']}
			label="Location detail"
			options={[
				{ value: 'none', label: 'None' },
				{ value: 'region', label: 'Region' },
				{ value: 'location', label: 'Location' }
			]}
		>
			{#snippet help()}
				<ul>
					<li><strong>None:</strong> The hint does not say where the item is.</li>
					<li><strong>Region:</strong> The hint indicates the dungeon or overworld area containing the item.</li>
					<li><strong>Location:</strong> The hint indicates the dungeon section, cave, or house containing the item.</li>
				</ul>
			{/snippet}
		</ChoiceSetting>
		<ToggleSetting path={['fortune_teller', 'hint_item_name']} label="Show item name">
		    {#snippet help()}
				<p>Indicate which item (e.g. "Hookshot") is at the hinted location.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['fortune_teller', 'mark_map']} label="Mark on map">
			{#snippet help()}
				<p>Mark the hinted location on the world map with a red X until the item is collected.</p>
				<p>The precision of the marker depends on the "Location detail" setting. If "Location detail" is None, then no map marker will appear.</p>
			{/snippet}
		</ToggleSetting>
		<CountSetting
			path={['fortune_teller', 'base_price']}
			label="Base price"
			min={0}
			max={333}
		>
			{#snippet help()}
				<p>The fortune teller charges a random amount of rupees. The cheapest possible price is the base price, while the other prices are 1.5x, 2x, and 3x the base price.</p>
			{/snippet}
		</CountSetting>
	</Group>
</Subsection>

<!-- Starting equipment settings of one item category. -->
{#snippet equipmentSettings(category: string)}
	{#each startingEquipment.filter((e) => e.item.category === category) as { item, tiers } (item.name)}
		{#if tiers === null}
			<ToggleSetting
				path={['starting_state', 'equipment', item.name]}
				label={item.label}
				icon={getItemIcon(item.name)}
			/>
		{:else}
			<ChoiceSetting
				path={['starting_state', 'equipment', item.name]}
				label={item.label}
				icon={getItemIcon(item.name)}
				options={tiers}
				display="dropdown"
			/>
		{/if}
	{/each}
{/snippet}

<Subsection
	id="starting_state"
	title="Starting state"
	collapsible
	collapsed
	scope={startingStateScope}
>
	{#snippet help()}
		<p>The items and resources that Link starts with at the beginning of the game.</p>
	{/snippet}
	<!-- Grouped and ordered like the item pool below. -->
	<Group heading="Equipment" layout="grid">
		{@render equipmentSettings('equipment')}
	</Group>
	<Group heading="Progressive equipment" layout="grid">
		{@render equipmentSettings('progressive')}
	</Group>
	<Group heading="Maps and compasses" layout="grid" columns={2}>
		{#each MAP_ITEMS as item (item.setting)}
			<ToggleSetting
				path={['starting_state', 'maps', item.setting]}
				label={item.label}
				icon={getItemIcon(item.item)}
			>
				{#snippet help()}
					<p>{item.help}</p>
				{/snippet}
			</ToggleSetting>
		{/each}
	</Group>
	<Group heading="Resources" layout="grid" columns={2}>
		<CountSetting
			path={['starting_state', 'resources', 'bomb_capacity']}
			label="Bomb capacity"
			icon={getItemIcon('bomb_capacity_upgrade')}
			min={0}
			max={99}
		/>
		<CountSetting
			path={['starting_state', 'resources', 'bombs']}
			label="Bombs"
			icon={getItemIcon('bomb')}
			min={0}
			max={store.get(['starting_state', 'resources', 'bomb_capacity']) as number}
		/>
		<CountSetting
			path={['starting_state', 'resources', 'arrow_capacity']}
			label="Arrow capacity"
			icon={getItemIcon('arrow_capacity_upgrade')}
			min={0}
			max={99}
		/>
		<CountSetting
			path={['starting_state', 'resources', 'arrows']}
			label="Arrows"
			icon={getItemIcon('arrow')}
			min={0}
			max={store.get(['starting_state', 'resources', 'arrow_capacity']) as number}
		/>
		<CountSetting
			path={['starting_state', 'resources', 'heart_capacity']}
			label="Heart capacity"
			icon={getItemIcon('heart_container')}
			min={1}
			max={20}
		/>
		<CountSetting
			path={['starting_state', 'resources', 'rupees']}
			label="Rupees"
			icon={getItemIcon('one_rupee')}
			min={0}
			max={999}
		/>
		{#each [1, 2, 3, 4] as n (n)}
			<ChoiceSetting
				path={['starting_state', 'resources', `bottle_${n}`]}
				label="Bottle {n}"
				icon={getItemIcon('bottle')}
				options={BOTTLE_CONTENTS}
				display="dropdown"
			/>
		{/each}
	</Group>
</Subsection>

<Subsection
	id="item_pool"
	title="Item pool"
	collapsible
	collapsed
	scope={itemPoolScope}
>
	{#snippet help()}
		<p>How many copies of each item is placed in the world, and the amount of capacity that each bomb or arrow upgrade adds.</p>
	{/snippet}
	<Group>
		<ToggleSetting
			path={['item_pool', 'deduct_starting_items']}
			label="Deduct starting equipment"
		>
			{#snippet help()}
				<p>When enabled, this removes starting equipment from the counts below. For instance, if Pegasus Boots is a starting item, then this setting causes it to be removed from the item pool, so it won't be placed anywhere.</p>
				<p>Bottles, hearts, rupees, bombs, and arrows are not considered equipment: their quantities in the pool are not affected by this setting.</p>
				<p>Starting maps and compasses are never placed, regardless of this setting.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting
			path={['item_pool', 'scale_consumables']}
			label="Scale consumables to fit pool"
		>
			{#snippet help()}
				<p>When enabled, the numbers of consumables are increased or decreased in proportion to the counts below, so that every item location is filled.</p>
				<p>When disabled, the item pool must have exactly as many items as there are item locations, counting Nothing as an item.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
	<Group layout="grid">
		<CountSetting
			path={['item_pool', 'bomb_upgrade_size']}
			label="Bomb upgrade size"
			icon={getItemIcon('bomb_capacity_upgrade')}
			min={1}
			max={99}
		/>
		<CountSetting
			path={['item_pool', 'arrow_upgrade_size']}
			label="Arrow upgrade size"
			icon={getItemIcon('arrow_capacity_upgrade')}
			min={1}
			max={99}
		/>
	</Group>
	{#each ITEM_CATEGORIES as category (category.id)}
		<Group heading={category.title} layout="grid">
			{#each poolItems.filter((i) => i.category === category.id) as item (item.name)}
				<CountSetting
					path={['item_pool', 'items', item.name]}
					label={item.label}
					icon={getItemIcon(item.name)}
					notes={deducted[item.name] ? `${deducted[item.name]} starting` : undefined}
					min={item.min}
					max={pool.locations}
				/>
			{/each}
		</Group>
	{/each}
	<div class="pool-bar" class:text-danger={pool.scaledItems !== pool.locations}>
		{pool.items} of {pool.locations} item locations filled{pool.scaledItems === pool.locations && pool.items !== pool.locations
			? ' (adjusted by scaling consumables)'
			: ''}.
	</div>
</Subsection>

<style>
	.pool-bar {
		padding: 0.5rem 0;
		font-size: 0.8rem;
		opacity: 0.9;
	}
</style>
