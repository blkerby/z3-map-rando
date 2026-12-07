# Fortune-teller hints

The three fortune tellers (Light World house, Lake Hylia, and Dark World) give hints from the seed's [progression analysis](../docs/generation/progression.md) instead of the vanilla inventory-based hints. A hint names an item the player needs next and can collect now.

## Vanilla behavior to keep

All three tellers run `Sprite_31_FortuneTeller` (`jpdasm/bank_0D.asm`). On entering the room, a price is drawn at random from the four in `FortunePrices`, 10, 15, 20, and 30 rupees; if the player cannot afford it, message `$F0` is shown until they leave. Otherwise talking shows the yes/no offer `$F1`; declining returns to the offer without a new price. After the reading, `$F2` states the price through `{VAR}` digits, the price is taken, and health is refilled. One reading is given per visit, and re-entering the room draws a new price.

`FortuneTeller_PerformPseudoScience` chooses the reading. It is replaced; the random price, offer, payment, refill, and one reading per visit stay as they are. The vanilla hint messages `$E8-$EF` and `$F4-$FB` become unused, and so does `$F2`, since `{VAR}` codes print a fixed number of digits.

## Choosing the hint

The ROM holds the `progression` list flat, in order, each entry with its location's collected flag, its hint message, and whether it starts a new step.

- The hint is the first entry whose location is not collected. Every earlier entry is collected, including every entry of earlier steps, so its location is reachable.
- The alternate is the next uncollected entry in the same step, if any. Its location is reachable for the same reason. Like vanilla, each reading flips bit 6 of `$7EF3C6`, which is saved and shared by the three tellers, and the bit selects the hint or the alternate. Two readings in a row with the same items collected therefore give both.
- When an alternate exists, whichever is shown, the payment message is the variant that also says to come back soon.
- When every entry is collected, the reading is a static message saying that nothing more is needed. It is charged like any reading.

Collection is tested by location, not inventory: the catalog builder derives each item location's collected flag (an SRAM address and bit) from its pickup type, and the patch catalog stores it with the location. Chests use their room's chest bits; other carriers use their room, overworld screen, NPC, event, or prize flags (see [collectible items](../docs/vanilla/items.md) and `item_placements.asm`). Verify each kind in game.

## Settings

Generation settings select the prices and the hint content. Generation does not use them; the patcher reads them from the seed's settings, so, like cross-room dash and starting state, they follow the generation settings unlocked and edited on the seed page, which replace the seed's settings when patching. Follow the [settings migration rules](../docs/data-formats/settings.md#versioning-and-migration).

A base price sets the four prices: the base, 3/2 of it rounded down, twice it, and three times it, matching the vanilla 10, 15, 20, and 30 at a base of 10. The base is at most 333, so that no price exceeds 999 rupees, the most the rupee counter holds. The patcher writes the prices over `FortunePrices`. As in vanilla, the offer does not state the price, which is revealed only after the reading. A base of 0 makes readings free: the offer is kept, and the reading is followed by no payment message, or by a static message saying to come back soon when an alternate exists. Health is still refilled.

The hint content setting selects whether the item is named, and the location detail, `None`, `Region`, or `Location`. With no item name and no location detail the mechanic is disabled: the tellers show a static message in place of the offer, without a price check or a charge. Seeds without a `progression` field behave as disabled.

## Generated text

The patcher generates one hint message per entry, and two payment messages per price, with the price written as text: `That will be{L2}<price> rupees.`, and the variant for an available alternate, which adds `{L3}Come back soon!`. The payment message is chosen by the price index in `$0D90`, which the vanilla code already keeps for the visit.

Hint messages are word-wrapped into rows of 19 cells, with `{WAIT}{SCROLL}` after the third row and `{SCROLL}` before each later row. Placeholder templates:

- Item and place: `Seek the <item> at <place>.`
- Item only: `You will need the <item> next.`
- Place only: `Something you need lies at <place>.`

Items are named by their `label` in `data/items.json`. Small Keys are named with their dungeon and HUD color, as in the wrong-key messages, and Big Keys with their dungeon.

Places, by the location's room type:

| Room type | `Region` | `Location` |
| --- | --- | --- |
| Dungeon | Dungeon name | Dungeon name and `locationName` |
| Overworld | Room name in the location's world | Same as `Region` |
| Cave or House | Name of the overworld room with its entrance, in that entrance's world | Room name |
| Special | Name of its parent overworld room | Room name |

No cave or house with item locations is entered from more than one overworld room. Every name encodes in the message font except `Torch Bonk Key (Bob's Torch)`, whose parentheses need glyphs or another name. The text encoder in `catalog_builder::messages` moves to a crate the patcher can use.

Generated messages take custom IDs resolved by `ResolveMessage`, like the dungeon-item receipts. Record the space they and the entry table use in the rom_map.

## Static messages

In [`data/english_messages.json`](../data/english_messages.json), placeholder text:

- `$F0`: `Come back when{L2}you have more{L3}rupees.`
- `$F1`: `I can see your{L2}future. Shall I{L3}tell you?{WAIT}{SCROLL}  ▶ Yes{SCROLL}    No{CHOICE}`
- New, come back soon, for free readings: `Come back soon!`
- New, nothing more needed: `I see nothing more{L2}that you need.{L3}Go and face Ganon!`
- New, disabled: `The mists are too{L2}thick. I cannot{L3}see your future.`

## Documentation

When done, describe the hints for players in `docs/`, the settings in the settings documentation, and the ROM side in a code comment in the patch, and remove this plan.
