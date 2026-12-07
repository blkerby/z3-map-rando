# Progression analysis with route trails

The progression analysis ([`progression.rs`](../crates/generator/src/progression.rs)) assigns each needed item the latest step at which it can be collected. Forward sweeps try to move a step's items to the next step, and each attempt is a trial closure: the step's other items are collected, and the next step's locations, or the goal at the last step, must still be reached. An item that fails alone records the locations its trial missed, and is not tried again while any of them stays in the next step. Trials run in place on the step's state, and an undo log restores the reducers they changed. A trial closure re-traverses most of the reachable graph, and most trials are items being carried toward the goal, tested again at every step they pass. This plan replaces most of those trials by checking routes recorded during traversal against a reduced inventory.

## Recording trails

- The `TraversalRecorder` passed to `compute_closure` records trails. For placement, key assignment, and the spoiler it is the unit type, and recording compiles away; generation time must not change.
- `LocalState` carries a trail ID. Edge evaluation works on batches of states and merges them, so the ID travels with each state: an output state holds its source state's ID until a reducer retains it, at which point a record is appended (the state, the source's ID, and the edge index) and the stored state takes the record's ID. When identical states merge, the incumbent and its trail are kept, which is still a valid derivation. The initial state has no record. `LocalState` has no equality, so the ID does not affect any comparison.
- A new item location, flag, door, Ocarina activation, or refill is recorded as a target, keyed by its `GlobalDependency`: the source record's ID and the edge. Discoveries are a map from `GlobalDependency` to the first source in the wave, the trail of the state that made the discovery and the edge, which requirement evaluation takes from an evaluation context. The recorder records each wave's discoveries as targets. Checking a target means checking the source record's route, then evaluating the edge from the recorded source state against the reduced inventory and confirming that the discovery is made.
- Each record and target notes the wave that made it, counted across all of a sweep's closures. Discoveries are applied between waves, so a record relies only on discoveries of earlier waves.
- Trails point only to older records, and a flag read by an edge was set in an earlier wave, so following trails and their flag dependencies never cycles. A record stays valid after its state is evicted from a reducer.
- Each sweep has one append-only trail list and target map, following its single lineage of states. A trial's records and targets are removed when the trial is rolled back.

## Steps and sweeps

Each sweep builds its states forward from the initial state, in place: the state for step N+1 is the closure for the items that stay at step N. A sweep keeps the previous sweep's trail list and target map only as a source of routes to check. At step N, the items at step N or earlier are exactly those the previous sweep collected by the start of step N+1, since no item has yet moved past step N in the current sweep, so the previous sweep's routes to step N+1's locations were recorded with the full inventory for the decision, and each of those locations was first discovered no later than that step's closure.

## Deciding a step

Items with blockers stay. The other items of the step are candidates, decided in priority order, lowest first, as the current analysis does. A step alternates grow rounds, which check recorded routes edge by edge without closures, with a walk through the undecided candidates that runs trial closures.

1. **Grow.** Take the routes to step N+1's locations, or to the goal vertex at the last step, from the latest traversal with the full inventory for the undecided candidates: in the first round, the previous sweep's trails; after a passing trial, that trial's trails, which stay until the next trial rolls it back. Check the routes' records against an inventory of the current sweep's inventory for step N, the blocked items, and the candidates already decided to stay.
   - A record's edge is evaluated from its recorded source state and passes if any resulting state dominates the recorded state: the same form and cleared obstacles, at least the same possible followers, no more of any resource used, and at least as much health left. Potions are drunk and Fairy revivals happen only when needed, so with more health a resulting state may have kept a bottle the recorded state used; a resulting state that used fewer bottles is also compared after drinking an available potion or being revived by a Fairy, up to the difference. Checking continues from the recorded state, so each record is checked independently and at most once per round.
   - Flags, doors, the Ocarina activation, and refills count as set if the current sweep's state for step N has them or their target has been checked in this round. Others are left out of the evaluation.
   - When an edge fails, add back the undecided candidates and the flags left out from waves before the record's, then remove the added items one at a time, lowest priority first, and then the added flags, keeping each one whose removal makes the edge fail. A kept flag's target is then checked in turn. What is kept stays in the inventory for the rest of the round and is never removed again, so each failed check adds and prunes once. With everything added back, the inventory includes the one the route was recorded with, so under this dominance an edge that still fails is a bug and the analysis panics.
   - Walking a route back from its target stops at a record whose vertex, in the current sweep's state for step N, holds a state that dominates the record's state: that state is reachable with no more items than the checked inventory.
2. **Walk.** Go through the undecided candidates in priority order. A candidate never added back in this round moves without a closure; the round proved that all of them can move together. An added candidate gets a trial closure from the current sweep's state for step N, with every candidate decided to move. If it fails, the candidate stays and records its blocker, and the walk continues, since the proofs assumed it stays. If it passes, the candidate moves and the proofs are out of date, so the next grow round starts for the remaining candidates.
3. **Finalize.** When every candidate is decided, the current sweep's state for step N+1 is the last passing trial if no proven move followed it and no later trial rolled it back, or else one closure for the decided inventory.

The added set of a round can be larger than needed, for example when an item added for a flag would have let an earlier edge pass without another added item; the trials settle this. The grow step terminates: each record is checked at most once per round, the inventory only grows, and trails and flag dependencies point only to older records, so the recursion never returns to a record on its path.

This relies on dominance being monotone: a state that dominates another can do whatever it can. The reducer already relies on this when it discards dominated states. With monotone traversal, the walk makes the same decisions as trying every candidate alone, so results match on the same seeds.

On 5 seeds, results match the trial-only analysis and the analysis takes 0.75–1.5 s instead of 2.2–4.4 s. Per seed, 150–230 grow rounds prove 1,100–2,000 moves without a closure, and 170–260 trial closures remain, of which 60–105 pass. Steps whose last trial is not current, including those with no trial, take another 110–270 closures to finalize.

## Possible refinements

- Save the changes and trails of a passing trial when a later trial rolls it back, so that it can be reapplied instead of repeating its closure.

## Documentation

When the analysis settles, describe it in `docs/generation/progression.md`, add the `progression` field to [seed data](../docs/data-formats/seed-data.md), describe trail recording in [traversal](../docs/generation/traversal.md), and remove this plan.
