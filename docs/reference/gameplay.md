# Gameplay

The randomizer shuffles items and overworld layouts, with broader gameplay verification still outstanding. The following item and restart behavior applies to patched seeds.

## Starting state

Starting state has independent equipment and resource settings. Unique equipment uses toggles and progressive equipment uses named tiers. Starting bottles appear in settings order, skipping missing entries. Empty bottles and bottles containing a potion, fairy, bee, or golden bee all count as owned. Logic does not credit their contents. Heart capacity is 1 to 20 whole hearts; a new game begins at full health. Bomb and arrow capacities are direct values from 0 to 99, with separate starting ammunition counts bounded by their capacities. Starting rupees range from 0 to 999. New games begin with Zelda already rescued; completing her rescue does not reset later progress.

The Default preset starts with no equipment, three hearts, bomb/arrow capacities of 10/30, and no ammunition or rupees. All equipment supplies the highest equipment tiers, an active Ocarina, and four empty bottles, while keeping Default's resources.

Starting ammunition is a one-time supply and is ignored by generation logic. Logic counts bomb and arrow ammunition only after obtaining a refill source.

## Items

Swords, shields, gloves, mail, boomerangs, and bows upgrade one level per pickup, capped at the highest tier. Shields bought in a shop or stolen by a Pikit do not affect the next shield pickup's tier, which follows only the shields found; a pickup never lowers a bought shield. Bomb and arrow capacity upgrades grant the separately configured amounts of capacity and ammunition, defaulting to 5 each, with capacity capped at 99. The Lake Hylia fairy fills an empty bottle with a fairy or golden bee, for free and any number of times. Visible pickups show the next upgrade. When both are owned, highlight Mushroom/Powder or Shovel/Ocarina in the item menu and press Y to switch between them; a Y badge on the blinking selection ring marks these slots.

The **Item selection** customization section offers Default, Fast and Clean presets. Item selection Default enables the instant bottle submenu and bottle cycling. Fast also enables instant pause and diagonal movement, and sets Quickswap to Grid. Clean also enables empty slots and straight horizontal wrap. The **Message boxes** section offers Default and Fast presets. Message boxes Fast enables fast text and skips optional Small Key messages, other optional item messages and crystal cutscenes. The Default presets use the individual defaults described below.

**Instant pause menu** is off by default. When enabled, Start opens and closes the item menu without scrolling, with shorter opening and closing sounds. Gameplay still pauses.

**Instant bottle submenu** is on by default and works with either pause menu speed. Moving onto or off the bottle slot opens or closes the bottle submenu immediately.

**Navigate empty slots** is off by default and works with either pause menu speed. Each direction moves the cursor one slot, even onto an empty space. Closing on an empty slot restores the item equipped when the menu opened, including the original bottle or shared-slot selection. The bottle submenu opens only if you own a bottle. The pause menu has no cursor when the inventory is empty.

**Straight horizontal wrap** is off by default and requires **Navigate empty slots**. In the pause menu and Grid quickswap, moving left from the first column selects the last slot of the same row. Moving right from the last column selects the first slot of that row.

**Allow diagonal movement** is off by default and works with either pause menu speed. You can press a new direction while holding another to move the cursor again. Pressing two directions together moves the cursor vertically and then horizontally in the same frame. Each step follows the Navigate empty slots setting.

**Cycle through bottles** is on by default. When enabled, all four directions move through the item grid while the bottle submenu is open. With at least two bottles, the main grid shows a Y badge on the bottle selection ring. Each Y press selects the next owned bottle, wrapping from the last to the first.

**Quickswap** is off by default. In Classic mode, press L or R during gameplay to equip the previous or next item in menu order, skipping empty slots and wrapping around. Press L and R together to switch Mushroom/Powder or Shovel/Ocarina, or to cycle through owned bottles. You can hold one shoulder button and tap the other repeatedly to cycle within the same slot.

In Grid mode, hold L or R to display the item grid below the HUD. With no items, Grid shows only placeholders, regardless of the Navigate empty slots setting. The selector appears on the first item you collect. Keep moving Link with the D-pad and use X (up), B (down), Y (left) and A (right) to move the cursor. Navigate empty slots and Allow diagonal movement apply to the grid. Press the other shoulder while holding the first, or press both together, to switch Mushroom/Powder or Shovel/Ocarina. Holding both keeps the grid visible.

Highlighting the bottle slot displays your bottles to the right. X and B move up and down through collected bottles, wrapping at both ends. Y and A leave the slot. With **Cycle through bottles** enabled, all four face buttons move through the main grid and L+R cycles to the next bottle. The bottle choice is saved even if you move to another owned item before releasing the shoulders.

Release the last shoulder to equip the highlighted item and apply shared-slot changes. Releasing on a blank or losing control during a transition or hit cancels the selection. Face buttons held when the grid closes stay inactive until released. Start opens the regular pause menu.

The item menu follows ALTTPR's layout and has no Japanese text. The selected item's box shows only its icon, the "DO" box shows the boots, gloves, flippers, and Moon Pearl, and the progress window always shows the three pendants above the seven crystals, in gray until collected.

Each Small Key names the door it opens and its dungeon when you pick it up. Within its own dungeon, turning off the **Small Key message boxes** customization hides this message. Each Small Key is numbered by its slot in the HUD key grid, and its messages draw the number in the key's HUD color. Trying another locked door names the number of the key it needs and keeps your key. Fixed keeps vanilla key locations and door pairings along the vanilla route. Dungeon shuffles Small Keys and Big Keys among chests and boss drops in their dungeon. World allows keys, Maps, and Compasses anywhere in their dungeon’s Light or Dark World. Anywhere places Small Keys, Big Keys, Maps, and Compasses anywhere, including in other dungeons and the overworld, and each names its dungeon when picked up outside it. Loose keys stay in place, and each loose Small Key also gets a random door pairing, unless **Randomize loose keys** is enabled: then pots, enemy drops, torches, and standing keys that held keys can hold any item. The bow is progressive: the first pickup grants the Bow and the second the Silver Arrows. The Waterfall of Wishing and Pyramid fairies each offer one upgrade of a boomerang, mail, shield, sword, bow, gloves, bombs, or arrows: throw in that item, and she returns something better once, if it is not already at its highest level. Sahasrahla gives his item once Link holds any pendant. Pendants (green, blue, then red) and crystals (by number) are ordered by the progression sphere in which their dungeons are logically reached. Equipment receipt messages retain vanilla text pending replacement.

The **Message boxes** group has four independent customizations. **Small Key message boxes** applies within the key’s dungeon. Turning off **Other item message boxes** skips other receipt messages except for Big Keys, Maps, and Compasses found outside their dungeon. Turning off **Crystal cutscenes** skips the rising crystal and maiden dialogue while keeping the prize fanfare, healing, victory spin, and dungeon exit. These three are on by default. **Fast text**, off by default, draws every message a whole row at a time and removes the input cooldown at page breaks, choice prompts, and message endings: the ready chime plays as soon as the text stops, and a newly pressed button is accepted immediately.

Item pool counts describe pickups before optional deduction. Deduction is enabled by default and removes starting equipment: owning a unique item deducts one pickup, and progressive tiers deduct the number of upgrades represented by that tier. Bottles, health, capacities, ammunition, rupees, and flags do not deduct pickups. Starting equipment must fit the corresponding pool counts when deduction is enabled.

Item pools after deduction may contain fewer pickups than the available ordinary locations; the remaining slots are empty. Empty chests open without granting an item, NPC rewards retain their collection state, and empty freestanding pickups are suppressed. Empty boss-heart rewards still release the dungeon prize. Waterfall and Pyramid fairies with empty rewards say “Sorry we're closed” and end the interaction without summoning a fairy or throwing an item.

The Chest Game in the Village of Outcasts hides its item in one of its 16 chests, fixed for the seed. After using both credits, you can pay the host another 30 rupees to play again if any chests remain closed. If you paid during this visit and haven't collected the item, the host stops you the first time you try to leave. Opening the winning chest plays the chime of a correctly ordered Turtle Rock peg without the usual item fanfare. Opened chests stay open on later visits; once all 16 have been opened, they are all closed again on the next visit. The other chests, and the item's chest after its item is collected, give vanilla's prizes, with 100 rupees in place of the Piece of Heart.

The Digging Game in the Dark World buries its item in one diggable spot of the fenced field, fixed for the seed. On paying, the game's host names the quadrant of the field (northwest, northeast, southwest, or southeast) holding it. Digging that spot during a game brings up the item, however many digs came before, with the same chime as the Chest Game; afterwards the host remarks that you already won. Other digs give vanilla's small prizes or nothing.

## Fortune tellers

The three fortune tellers (in the Light World house, the Dark World house, and at Lake Hylia) hint at the items needed to reach the goal, following the seed's [progression analysis](generation/progression.md). As in vanilla, entering a teller's house draws a price at random from four, the teller turns you away if you cannot afford it, and the price is stated only after the reading; paying refills your health. One reading is given per visit.

A reading names an uncollected item from the earliest unfinished progression step. The teller gives the first hint in that step, or the next available hint if the first was shown in the previous reading. When two or more hints are available in that step, the teller says to come back soon. When only one is available, the teller can repeat it and says that is all for now. Once every needed location is collected, the teller says that nothing more is needed. Collection is tracked by location, so collecting a needed item elsewhere does not advance the hints. Pieces of Heart, Heart Containers, and Mail are never hinted, and neither are Small Keys and Big Keys placed in their own dungeon.

Settings in the **Fortune tellers** section select the hint content and prices. **Name the item** includes the item's name, and **Location detail** names its place: `None`, `Region` (the dungeon, or the overworld area containing the location or its entrance), or `Location` (the dungeon and its sub-area, such as "Turtle Rock Lava Tubes", or the overworld area, cave, or house). Without the item name or location detail, the tellers give no hints. **Mark on map** (on by default) adds "I've marked it on your map." to hints with location detail, and the world map shows the vanilla red X at the place of each hint told whose location is not yet collected. Because a reading gives the first available hint of its step or the next one, at most two such hints are active, and the map marks the last two hints told. With `Region` detail, the X marks the center of the overworld area containing the location or the entrance to it; with `Location` detail, it marks the item itself on the overworld, or else the entrance to its cave, house, dungeon, or special area. A dungeon location is marked at the entrance its sub-area declares in z3-json-data (`subAreas` in the room file), and another interior with several entrances at the first listed in `connections/entrances.json`. A hint's X shows only on the map of its own world. **Base price** (default 40 rupees) sets the four prices to 1, 3/2 (rounded down), 2, and 3 times it; a base price of 0 makes readings free. Like cross-room dash, these settings apply when saving the ROM, so edited generation settings on the seed page take effect.

## Endgame

Three settings choose how many crystals (0 to 7) open Ganon's Tower, let Link face Ganon, and let him buy the Super Bomb; the defaults are 7, 7, and 2. Any crystals count, not particular ones. Ganon's Tower opens with its orbiting-crystal sequence once Link reaches the entrance with enough crystals. The Super Bomb does not require the Smithy's rescue. The crystal maiden's farewell counts toward Ganon's requirement.

The Pyramid hole leading to Ganon normally opens after Agahnim 2, so Ganon's Tower's requirement applies to Ganon too, and the maiden counts toward the larger of the two. With Fast Ganon, the hole is open from the start. Agahnim's post-fight exits still run until Agahnim 2 is defeated, as in vanilla, because the game checks Agahnim 2's defeat rather than the open hole.

Dropping into Ganon's room without enough crystals plays the Suspense track. The arena is dim, with the torches unlit and the ring of floor tiles around the arena already gone. Link can move as soon as he lands and drop out of the room to return later. Generation's goal is defeating Ganon with enough crystals ([progression](generation/progression.md)).

## Movement

With **Cross-room dash** enabled (off by default), a Pegasus Boots dash continues through overworld screen-edge transitions and underworld transitions between and within rooms. Superspeed carries through the same transitions, because it is the dash flag left set outside the dash state. Entrances, stairs, holes, and warps still end the dash. Logic does not assume this behavior.

## Saving and restarting

Save-and-quit and outdoor/cave deaths lose every follower and retain the current world once the Pyramid overworld area (area ID $5B) has been visited, including by Agahnim's warp; until then, they return to the Light World. Light World restarts offer Link's House, Sanctuary after entering it, and Mountain Cave after visiting the Tower of Hera overworld area (area ID $03). Dark World restarts offer the Pyramid, plus Link's House when the Mirror is missing.

The menu uses English labels and substitutes the saved player name in the house option. A single available destination loads directly. Dungeon deaths retain their entrance restart and vanilla follower handling, including retaining Zelda or the Old Man; Ganon's room uses outdoor recovery and loses every follower.

The Sanctuary priest remains alive and available for healing and Zelda's rescue regardless of sword level or Agahnim progress.
