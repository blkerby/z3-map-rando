# Prototype gameplay

The prototype randomizes items and overworld layouts, with broader gameplay verification still outstanding. The following item and restart behavior applies to patched seeds.

## Starting state

Starting state has independent equipment and resource settings. Unique equipment uses toggles and progressive equipment uses named tiers. Each of the four bottle slots can start missing, empty, or filled with a potion, fairy, bee, or golden bee; logic counts every starting bottle as owned but does not credit its contents. Heart capacity is 1 to 20 whole hearts; a new game begins at full health. Bomb and arrow capacities are direct values from 0 to 99, with separate starting ammunition counts bounded by their capacities. Starting rupees range from 0 to 999. New games begin with Zelda already rescued; completing her rescue does not reset later progress.

The Default preset starts with no equipment, three hearts, bomb/arrow capacities of 10/30, and no ammunition or rupees. All equipment supplies the highest equipment tiers, an active Ocarina, and four empty bottles, while keeping Default's resources.

Starting ammunition is a one-time supply and is ignored by generation logic. Logic counts bomb and arrow ammunition only after obtaining a refill source.

## Items

Swords, shields, gloves, mail, boomerangs, and bows upgrade one level per pickup, capped at the highest tier. Bomb and arrow capacity upgrades grant the separately configured amounts of capacity and ammunition, defaulting to 5 each, with capacity capped at 99. The Lake Hylia fairy fills an empty bottle with a fairy or golden bee, for free and any number of times. Visible pickups show the next upgrade. When both are owned, highlight Mushroom/Powder or Shovel/Ocarina in the item menu and press Y to switch between them.

Each Small Key names the door it opens and its dungeon when you pick it up. Within its own dungeon, turning off the **Key pickup message box** customization hides this message. Trying another locked door names the color of the key it needs and keeps your key. Fixed keeps vanilla key locations and door pairings along the vanilla route. Dungeon shuffles Small Keys and Big Keys among chests and boss drops in their dungeon. World allows keys, Maps, and Compasses anywhere in their dungeon’s Light or Dark World. Anywhere places Small Keys, Big Keys, Maps, and Compasses anywhere, including in other dungeons and the overworld, and each names its dungeon when picked up. Loose keys stay in place, and each loose Small Key also gets a random door pairing, unless **Randomize loose keys** is enabled: then pots, enemy drops, torches, and standing keys that held keys can hold any item. The bow is progressive: the first pickup grants the Bow and the second the Silver Arrows. The Waterfall of Wishing and Pyramid fairies each offer one upgrade of a boomerang, mail, shield, sword, bow, gloves, bombs, or arrows: throw in that item, and she returns something better once, if it is not already at its highest level. Equipment receipt messages retain vanilla text pending replacement.

Item pool counts describe pickups before optional deduction. Deduction is enabled by default and removes starting equipment: owning a unique item deducts one pickup, and progressive tiers deduct the number of upgrades represented by that tier. Bottles, health, capacities, ammunition, rupees, and flags do not deduct pickups. Starting equipment must fit the corresponding pool counts when deduction is enabled.

Item pools after deduction may contain fewer pickups than the available ordinary locations; the remaining slots are empty. Empty chests open without granting an item, NPC rewards retain their collection state, and empty freestanding pickups are suppressed. Empty boss-heart rewards still release the dungeon prize. Waterfall and Pyramid fairies with empty rewards say “Sorry we're closed” and end the interaction without summoning a fairy or throwing an item.

## Movement

With **Keep speed through transitions** enabled (off by default), a Pegasus Boots dash continues through overworld screen-edge transitions and underworld transitions between and within rooms. Superspeed carries through the same transitions, because it is the dash flag left set outside the dash state. Entrances, stairs, holes, and warps still end the dash. Logic does not assume this behavior.

## Saving and restarting

Save-and-quit and outdoor/cave deaths lose every follower and return to the Light World before Agahnim is defeated, regardless of Mirror ownership. After defeating Agahnim, they retain the current world. Light World restarts offer Link's House, Sanctuary after entering it, and Mountain Cave after visiting the Tower of Hera overworld area (area ID $03). Dark World restarts offer the Pyramid, plus Link's House when the Mirror is missing.

The menu uses English labels and substitutes the saved player name in the house option. A single available destination loads directly. Dungeon deaths retain their entrance restart and vanilla follower handling, including retaining Zelda or the Old Man; Ganon's room uses outdoor recovery and loses every follower.

The Sanctuary priest remains alive and available for healing and Zelda's rescue regardless of sword level or Agahnim progress.
