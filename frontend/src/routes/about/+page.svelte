<script lang="ts">
	import version from '$build/version.txt?raw';
	import LinkIcon from '$lib/assets/LinkIcon.png';
	import itemTiers from '$lib/assets/item_tiers.png';
</script>

<svelte:head>
	<title>About - LttP Map Rando</title>
</svelte:head>

<main class="container content-width my-4">
	<h1 class="h2 mb-3">About</h1>
	<p>Link to the Past Map Rando rearranges the overworld areas of the SNES game The Legend of Zelda: A Link to the Past. Areas are rethemed, and their edges are adapted to be able to connect in new ways. The Desert theme is complete; more themes will be coming in the future.</p>

	<p>The randomizer features fine-grained logic settings: players can select a built-in preset and adapt it by toggling individual tricks. Randomized games can be shared with others. Each player uses their own vanilla ROM to patch the game.</p>

	<h3 class="h3 mb-3">Randomizer changes</h3>
	<p>The following changes apply with the default settings. Additional modifications are available as generation or customization options.</p>

	<h4 class="h5 mb-3">Keys, maps, and hints</h4>
    <ul>
        <li>An in-game item tracking system is included, and the dungeon map is revamped to show items and locked doors.</li>      
        <li>Unexplored parts of the overworld map are covered by clouds. Collecting an overworld Map reveals the entire corresponding world.</li>
        <li>Pendants and crystals near explored areas are initially marked with a "?" on the overworld map. They are revealed by obtaining the overworld map item, talking to Sahasrahla with a Pendant (for Light World), or defeating Agahnim (for Dark World).</li>
        <li>Each Small Key opens a specific door. The HUD shows which keys are missing, collected, or used.</li>        
        <li>Using the Book of Mudora at a tablet or the Master Sword pedestal reveals the item there.</li>
        <li>Signs give directions to specific landmarks based on the randomized overworld layout.</li>
        <li>Fortune tellers give hints about items needed for progression and can mark their locations on the map.</li>
        <li>
            Dungeon Maps reveal unexplored rooms. Dungeon and overworld Compasses reveal item classifications on their respective maps and progress screens.
            <img src={itemTiers} alt="Map icons and the items they represent" width="472" class="item-tiers img-fluid d-block mx-auto my-3" />
        </li>
    </ul>

	<h4 class="h5 mb-3">Starting state and world events</h4>
	<ul>
	    <li>The game starts with rain, but enemies spawn throughout the overworld as if Zelda had already been rescued.</li>
		<li>The rain at the start of the game lasts until you rescue Zelda, defeat a dungeon boss, open Desert, open Misery Mire, or make Flute Boy disappear.</li>
		<li>The Hyrule Castle gate opens when the rain ends.</li>
		<li>The Hyrule Castle throne room passage can be opened without the Lamp.</li>
		<li>The Sanctuary priest remains alive and available for healing throughout the game.</li>
	</ul>

	<h4 class="h5 mb-3">Saving and respawning</h4>
	<ul>
    	<li>Sanctuary becomes a spawn option after visiting its room (overworld area doesn't count).</li>
        <li>Mountain Cave becomes a spawn option after rescuing the Old Man or visiting the front of Old Man's House.</li>
    	<li>Pyramid becomes a spawn option after visiting the main part of the area (not the disconnected bottom part).</li>
    	<li>When in Dark World without the Mirror, an option to spawn in Link's House is provided.</li>
    	<li>Followers are lost after a save-and-quit or outdoor/cave death.</li>
        <li>After a death in a Dark World dungeon, Link respawns in the dungeon in Dark World (never in "fake Dark World").</li>
	</ul>

	<h4 class="h5 mb-3">Items and equipment</h4>
	<ul>
    	<li>Swords, shields, gloves, mail, boomerangs, and Bow/Silver Arrows are progressive upgrades.</li>
        <li>Buying a shield or having one stolen by a Pikit does not affect the progression of randomized shield upgrades.</li>
    	<li>Bomb and arrow capacity upgrades are placed in the item pool instead of bought at the Lake Hylia fairy.</li>
    	<li>When two items share a menu slot (such as Mushroom and Magic Powder), the player can switch between them by pressing Y.</li>
	</ul>

	<h4 class="h5 mb-3">Fairies, NPCs, and minigames</h4>
	<ul>
	    <li>Lake Hylia fairy fills an empty bottle with a Fairy or Golden Bee for free, an unlimited number of times.</li>
    	<li>Waterfall of Wishing and Pyramid fairies give a randomized upgrade, selected from among sword, shield, gloves, mail, boomerang, bow, or a bomb or arrow capacity upgrade. The player must first throw in a matching item.</li>
        <li>Great Fairies that heal Link also refill magic.</li>
        <li>In the Chest Game, the item is in a pre-determined chest that varies across seeds but not across attempts. The player can retry without leaving the room.</li>
        <li>In the Digging Game, the item is likewise pre-determined. The host gives a hint about which quadrant to dig in. The dug holes remain until the player wins.</li>
		<li>Sahasrahla accepts any pendant, not only the green one.</li>
		<li>Super Bomb is available after collecting any 2 crystals, and does not depend on the Dwarven Smith being rescued.</li>	
		<li>After giving the Mushroom to the Witch, it remains equippable with a grayed-out icon, allowing Fake Powder.</li>
	</ul>

    <h4 class="h5 mb-3">Other gameplay changes</h4>
    <ul>
		<li>The Golden Sword deals Tempered Sword damage to Mothula.</li>
		<li>Overworld load times are reduced.</li>
        <li>Talking trees are removed from the Dark World.</li>
	</ul>

	<h3 class="h3 mb-3">How it works</h3>

	<p>An <a href="https://github.com/blkerby/z3-map-rando/tree/main/crates/editor">overworld editor</a> was created for this project, to allow artists to retile the game's overworld, changing overworld areas to fit new themes (currently simply the Desert theme) and adjust their edges to allow areas to smoothly connect together. Each area has many edge variations, all of which are crafted by hand, as a set of tiling layers superimposed onto a theme's base tiling.</p>

	<p>A map generation process places areas onto an 8x8 one at a time using reinforcement learning, predicting completion outcomes (which rooms will be placed, which cells will be filled, etc.), and balance outcomes (e.g., will it lead to a common area placement or area-pair connection). On each step, the map generation model scores a set of candidate placements, selecting higher-scoring candidates with higher probability, while respecting constraints imposed by the geometry and supported edge variant sets. After a large enough set of maps are generated, a weighted sampling process is used to form a final pool of 100,000 maps, with the weights being optimized to result in a well-balanced result. An individual map in the pool determines the placement positions of the 40 overworld areas. During game generation, a map from the pool is selected, and edge variations are applied to it: e.g. for a given pair of adjacent areas, they may connect with a passage, of various possible shapes/positions, or be closed off from each other.</p>

	<p>Once the map is set, the randomizer places Small Keys, pairing each key with a specific door that it opens. Various settings determine exactly how keys are placed, including whether they are randomized only within their own dungeon or not.</p>

	<p>After keys are assigned, the randomizer places remaining items in a sequence of waves: it determines the set of locations which are logically reachable from the start of the game, then randomly draws from the item pool to fill them. It checks whether the selected items provide progression to reach at least one new item location. If it does, it is accepted; otherwise a new item selection is drawn at random from the pool. On a given wave, there is a limit to the number of redraws that the randomizer will attempt; once this limit is reached, the randomizer discards the whole attempt and starts fresh with a new map. Item placement only succeeds when all item locations become logically reachable.</p>

	<h3 class="h3 mb-3">People and credits</h3>

	<p>The following people have directly worked on this randomizer, its underlying logic, and/or retheming:</p>
	<ul>
	<li>Game design: kyleb, Maddo</li>
	<li>Map generation, overworld editor, randomizer back-end, and CLI: Maddo</li>
	<li>Randomizer front-end: alch3mi57, Maddo</li>
	<li>Logic: kyleb, Maddo, Minnie Trethewey</li>
	<li>Overworld retheming: kyleb, Duck, CyberMantis</li>
	</ul>

	<p>The custom Link sprites are created by many members of the community; the artists are shown alongside each sprite's name in the sprite selector. The sprites originate from <a href="https://alttpr.com/en/sprite_preview">ALTTPR's sprite collection</a>; in case of any omissions, with the permission of the artists we would be happy to add them.</p>

	<p>The randomizer draws on ideas and patches from other randomizers, including <a href="https://alttpr.com">ALTTPR</a> and <a href="https://samus.link/">SMZ3</a>. It is made possible by a community of people who have built up knowledge of the game over many years.</p>
	
	<img src={LinkIcon} alt="Link holding the Triforce" class="link-icon d-block mx-auto mt-4" />
	<footer class="mt-3 text-center text-body-secondary small">
		Version
		{#if import.meta.env.VITE_GENERATOR_COMMIT}
			<a href="https://github.com/blkerby/z3-map-rando/tree/{import.meta.env.VITE_GENERATOR_COMMIT}" target="_blank" rel="noreferrer">{version}</a>
		{:else}
			{version}
		{/if}
	</footer>
</main>

<style>
	.link-icon {
		height: 200px;
	}

	.link-icon,
	.item-tiers {
		image-rendering: crisp-edges;
		image-rendering: pixelated;
	}
</style>
