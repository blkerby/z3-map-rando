# Great Fairy upgrades

This replaces the vanilla item exchanges at the Waterfall of Wishing and Pyramid fairies, and the capacity shop at the Lake Hylia fairy. All three use sprite `$72` (`Sprite_72_FairyPond`); see [items](../vanilla/items.md) for the vanilla receipt system.

## Waterfall and Pyramid fairies

Each fairy offers a single upgrade for one of eight item classes, selected during placement. The upgrade can be received once per fairy. Both fairies may offer the same class when it has enough upgrade levels.

| Class | Required to upgrade | Received item | Maxed when |
| --- | --- | --- | --- |
| boomerang | Blue Boomerang | `Boomerang` | Red Boomerang |
| mail | Blue Mail | `Mail` | Red Mail |
| shield | Fighter Shield | `Shield` | Mirror Shield |
| sword | Fighter Sword | `Sword` | Golden Sword |
| bow | Bow | `Bow` (progressive: Bow, then Silver Arrows) | Silver Arrows owned |
| glove | Power Glove | `Glove` | Titan's Mitt |
| bomb | Nonzero bomb capacity | `BombCapacityUpgrade` | Capacity 99 |
| arrow | Nonzero arrow capacity | `ArrowCapacityUpgrade` | Capacity 99 |

Green Mail does not count as having mail. Bomb and arrow capacity are nonzero from the start unless the [starting state settings](#starting-state-settings) override them to zero, in which case the upgrade is refused until a capacity upgrade is collected elsewhere.

### Dialogue

Implemented in `fairy_ponds.asm`, replacing the vanilla sequence (`UpgradeFairy_*` in `bank_06.asm`) without the item-selection menu or the liar branches. After Link throws the item, the fairy rises from the pond with her music, as in vanilla, and replies. She then fades away before any upgrade is granted.

An empty reward says “Sorry we're closed” on contact and immediately ends the interaction, without an offer, toss, or fairy animation.

1. On contact, if Link has none of the class, she says "Come back when you have <item>." and the sequence ends.
2. Otherwise she asks "Throw <item>?" with "Yes"/"No" options, naming the fairy's class. "No" ends the sequence immediately.
3. If the class is not maxed and her upgrade is unused, Link throws the item in, and she says "I see you dropped your <item>. I will give you something better." She then grants the placed item through a regular item receipt, so progressive receipts resolve to the next tier. Mark her upgrade as used in a saved bit.
4. If the class is maxed or her upgrade is already used, Link throws the item in, and she says "I see you dropped your <item>. I will give it back." No item is displayed or granted. Owning the red boomerang maxes its class even while the blue one is selected.

The thrown item keeps its inventory value; only the toss animation shows it leaving. The receipt performs the upgrade. Each class has its own four messages in `messages.asm`, naming it BOOMERANG, MAIL, SHIELD, SWORD, BOW, GLOVES, BOMBS, or ARROWS. The used upgrades are `!EventFlags` bits `$08` (Waterfall) and `$10` (Pyramid).

### Placement

Item 1 of the Waterfall of Wishing (room 52) and of the Pyramid Great Fairy (room 109) are the two fairy locations (`FAIRY_UPGRADE_LOCATIONS`), and both item 2 locations are retired (`RETIRED_ITEM_LOCATIONS`) without reusing their IDs. Saved placements hold the received item, for example `Item::Sword`. The patcher writes each placed receipt to `FairyItems`, from which the ROM derives the fairy's class.

At the start of item placement, just after Small Key assignment, both fairies' upgrade items are selected from the ordinary pool:

- Each of the eight upgrade classes is eligible for as many fairy slots as its pool copies allow while still leaving its prerequisite obtainable outside the fairies (either already owned in `starting_state`, or with at least one remaining copy in the ordinary pool) and leaving a copy of each [first-step item](placement.md#main-placement). Under default settings, all eight classes are eligible for one fairy and the four classes with at least three copies (`Shield`, `Sword`, `BombCapacityUpgrade`, `ArrowCapacityUpgrade`) can be chosen by both fairies.
- Fairies are assigned sequentially in random order, each picking uniformly from the currently eligible upgrade classes and decrementing that class's remaining eligibility (falling back to `Item::Nothing` if no eligible upgrade remains).
- `TraversalGraph::apply_fairy_upgrades` prepends each assigned fairy's prerequisite as a proper `Requirement` (`Equipment`, `Item(Bow)`, or `AmmoCapacity`) on its collection edge for both generation and spoiler replay. `h_greatFairyFreeUpgrades` still compiles to `Free` only to bypass vanilla Waterfall of Wishing's hardcoded Boomerang/Shield checks.

The four formerly fixed items return to the pool: sword 4, shield 3, boomerang 2, and bow 2. Two Twenty Rupees are removed to keep the pool equal to the location count, since four fixed locations become two ordinary ones.

## Lake Hylia fairy

Implemented in `fairy_ponds.asm`, replacing the vanilla capacity shop. The fairy does not appear; the sequence runs from the pond.

1. On contact, she says "Throw in a bottle and I will make your wishes come true." with "Yes"/"No" options. "No" ends the sequence immediately.
2. If "Yes", she asks "Wish for" with options "Fairy" and "Golden bee". Choice text starts after the vanilla arrow in column 4, leaving 10 characters.
3. If Link has an empty bottle, he throws it in and receives the chosen bottle contents through an item receipt. Otherwise she says "Come back when you have an empty bottle."

The exchange is free and repeatable without limit. Like vanilla, the offer repeats after a few seconds while Link stays in contact.

### Receipts

The internal receipts `$B8` (fairy) and `$B9` (golden bee), unused by ALTTPR, refill the first empty bottle. They are not placeable, so they have no `Item` variant or `items.json` entry.

Vanilla `ItemReceipt_GiveBottledItem` refills the first empty bottle with value *index + 3* for each receipt in its refill list. The vanilla list leaves the fairy entry (value 6) unused and has no golden bee entry (value 8). `item_receipt_tables.inc` relocates the list to `BottleRefillReceipts` with both receipts, and raises the loop's starting index at `$09895A` from 4 to 5.

Their receipt table entries reuse the graphics, palette, and width of `$3D` (new bottle with fairy) and `$48` (new bottle with golden bee), with `$FF` values to skip the generic inventory write and no message. The toss animation leaves the bottle's inventory value unchanged.

### Logic

The logic builder adds a Lake Hylia Great Fairy entrance-node edge with `ExchangeBottleForFairy`, which provides bottled fairies without the Bug Catching Net. Golden bees have no logical use, so they are not modeled.

## Healing fairies

The Great Fairies that only heal use sprite `$C8` (`Sprite_C8_BigFairy`). `great_fairy_magic.asm` makes them refill Link's magic along with his health. In logic, their strats require `h_greatFairyRefill`, which refills only health in `z3-json-data`. The logic builder overrides it to refill 20 hearts and 128 magic.

## Starting state settings

The `starting_state.resources` settings contain direct `bomb_capacity` and `arrow_capacity` values, defaulting to 5 and 10 and allowing 0 to 99, alongside starting ammunition and health. The generator and new-save initialization use the resolved starting state. The item pool independently configures the capacity and ammunition granted by bomb and arrow upgrade pickups, defaulting to 3 and 5.
