# Progression analysis

After item placement, [`generator::progression::analyze_progression`](../../../crates/generator/src/progression.rs) determines which placed items are needed to reach the goal and in what order. The result is saved in the seed as `progression` (see [seed data](../data-formats/seed-data.md#contents)), as the basis for [fortune-teller hints](../gameplay.md#fortune-tellers). The goal is the `DefeatedGanon` flag, whose strats require the [crystals required for Ganon](../gameplay.md#endgame) through `h_FaceGanon` (see [logic](logic.md#progression-semantics)).

The analysis divides the needed items into steps. Collecting the items of every step before step N reaches the locations of step N, and collecting them all reaches the goal. Each needed item is assigned the latest step at which it can be collected, so a hint about a step names items that cannot be put off any longer. Steps without items are omitted from the result; within a step, locations are ordered by item, then by sphere (see below), so that copies of an item are hinted in the order a player reaches them, then by catalog order.

## Items

Items that grant nothing traversal reads, such as ammunition, rupees, Maps, and Compasses, are never needed and are not collected during the analysis. Every other item belongs to a delay group: Small Keys, Big Keys, and prizes first, then Pieces of Heart and bomb and arrow capacity upgrades, then Heart Containers and Shields, then minor equipment such as Swords, Bottles, and the Cape, and last major equipment such as the Hookshot and Moon Pearl. Items are tried for delay in this order, lowest group first, so that a minor item gives way to a major item that can do the same job and the major item is the one reported as needed. Within a group, items are ordered by kind, and items of one kind by sphere, latest first, in a random order within a sphere. Moving either of two copies in a step changes the next step's inventory alike, so an earlier-sphere copy moves only after a later-sphere one has: a copy reachable earlier never ends in a later step than another copy, which keeps the hints and the spoiler's progressive item levels in the order a player would collect them.

Heart Containers, Pieces of Heart, and Mail are fixed for the seed's analysis: they are collected wherever traversal reaches them, are never assigned to a step, and are not reported. Their requirements are flexible, since a player can usually make up for missing health by dodging and has many choices of where to collect it, so they make poor hints; as free pickups they also pull in no other items, such as a key needed only to reach a heart. Small Keys and Big Keys placed in their own dungeon are fixed too, whatever the key setting, since they would make trivial hints; a key placed elsewhere is analyzed like other items. The analysis can instead move them like other items, as it does to [adjust the placement](placement.md#adjustment).

## Steps and sweeps

The steps start as classic spheres of the complete placement, up to the sphere at which the goal becomes reachable: step N holds the locations newly reached with the items of earlier steps. Items first reached at or after the goal's sphere are not needed.

Forward sweeps then delay items. A sweep rebuilds the steps' states from the start and walks the steps in order. At step N it moves to step N+1 as many of the step's items as it can spare, lowest group first, including items moved there earlier in the same sweep. Moving items from step N to N+1 changes only the inventory at the start of step N+1, so a move is checked there: the locations of step N+1, or the goal at the last step, must still be reached. An item moved past the last step is not needed.

An item that fails to move records the locations its check missed, as its blockers, or none if the goal was missed. The next step's inventory only shrinks over the analysis, so the item is not tried again while any of those locations stays assigned to the next step; an item that missed the goal is never tried again. Sweeps continue until every item is blocked. The result is then a fixed point: no single item can be moved to a later step.

The traversal's bounded reducers can make reachability depend on the order in which items are collected, so traversal can miss a location or the goal although a route to it exists. The analysis then relies on [proven routes](#proven-routes).

## Checking moves

A move can be checked by a trial closure: collect the step's items except the moving ones and traverse. Trials run in place on the step's state; a [recorder](traversal.md#trail-recording) saves each reducer before its first change and restores them, with the global state and placements, when the trial is rejected. A trial re-traverses most of the reachable graph, so most moves are instead proven by checking routes recorded during earlier traversals, and trials are kept for the items those routes need.

### Routes

Each sweep records the trails of its states and the targets of its discoveries ([trail recording](traversal.md#trail-recording)). A route to a target follows the target's source state back through its trail records. When the walk reaches step N, the items at step N or earlier are exactly those the previous sweep had collected by the start of step N+1, since nothing has yet moved past step N in the current sweep. The previous sweep's routes to step N+1's locations were therefore recorded with at most the inventory of the decision. The first sweep uses the routes of the sphere pass.

### Grow rounds

A step's items with blockers stay; the others are candidates, decided lowest group first. A grow round checks the routes to step N+1's locations, or at the last step to the goal flag, against the checked inventory: the current sweep's inventory at the start of step N, with the blocked items and the candidates already decided to stay.

- Each record's edge is evaluated from the record's source state alone. It passes if a resulting state dominates the recorded state: the same cleared obstacles and fake world status, at least the same possible followers, no more magic, ammunition, or bottles used, at least as much health left, and a form at least as high in the [form order](logic.md#traversal-implications). Potions are drunk and Fairy revivals happen only when needed, so with more health a result may keep a bottle that the recorded state used; a result that used fewer bottles is also compared after drinking an available potion or being revived by a Fairy, up to the difference. Checking continues from the recorded state, so each record is checked at most once per round.
- Flags, doors, the Ocarina activation, and refills count as set if the step's starting state has them or their target was checked in this round. A fixed item counts as collected once its location's target is checked.
- When an edge fails, the round adds back the undecided candidates and the unchecked discoveries of earlier waves, including the locations of fixed items. It then removes the added items one at a time, lowest group first, and then the discoveries, keeping each one whose removal makes the edge fail. Kept candidates are needed, kept discoveries have their own routes checked in turn, and both stay in the checked inventory for the rest of the round.
- Walking a route back stops at a record whose vertex, in the step's starting state, holds a state that dominates the record's state: that state is reachable without any candidate.

Even with everything added back, an edge can fail: more items can change a result without improving it, and a reducer can drop the only result that dominates the recorded state in favor of one that wins its cost metrics. A target can also lack a recorded route. The round then proves nothing, every undecided candidate is treated as needed, and the analysis logs how many rounds did so.

### Walk

The walk then goes through the undecided candidates in order. A candidate that no route needs moves without a closure, since the round proved that all such candidates can move together. A needed candidate gets a trial, moving together with the candidates already decided to move. If the trial fails, the candidate stays and records its blockers, and the walk continues, since the round assumed it stays. If it passes, the candidate moves; the round's findings are then out of date, so a new round checks the routes of the passing trial for the remaining candidates.

When every candidate is decided, the state for step N+1 is the last passing trial if its moving items are exactly the decided ones; otherwise a closure from the start of step N collects the step's remaining items.

A route check makes the same decision as a trial whenever dominance holds, so the analysis gives the same result as trying every candidate alone. On five seeds with the default settings it takes 0.4–0.75 s.

### Proven routes

A grow round keeps the records and discoveries it checked, each after those it relies on. If the closure that advances a step misses a location of step N+1 or the goal, the discoveries of the step's last round are applied, and their routes are added to the sweep's records, continuing from the states of the current sweep that dominate them. The closure then continues from those discoveries, and the next sweep can check the added routes like any others. Every step gets a round for this purpose, even with no candidates. If the last round failed, there is no proof: a check reached the same targets with the same inventory, so missed locations are admitted as reached without a route, and a warning is logged.

When the placement is [adjusted](placement.md#adjustment), the seed's analysis receives the routes of the last sweep of the analysis that the adjustment used. The adjustment keeps each step's needed items available by that step, so the routes still hold. If the sphere pass finds no new locations before reaching the goal, it checks these routes in the order of their discovery against its inventory, and adds those that pass in the same way. Without them, generation fails with an error.
