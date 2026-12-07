# Progression analysis with route trails

The progression analysis ([`progression.rs`](../crates/generator/src/progression.rs)) assigns each needed item the latest step at which it can be collected. Forward sweeps try to move a step's items to the next step, and each attempt is a trial closure: the step's other items are collected, and the next step's locations, or the goal at the last step, must still be reached. An item that fails alone records the locations its trial missed, and is not tried again while any of them stays in the next step. Most of the remaining trials are successful moves tried one item at a time after their whole kind failed to move together. This plan replaces most of those trials by checking routes recorded during traversal against a reduced inventory.

## Recording trails

- `compute_closure` takes a recorder. For placement and the spoiler it is a no-op that compiles away, as the per-wave callback does; generation time must not change.
- Each state retained by a reducer appends a trail record: the local state, the ID of the source state's record, and the edge taken. The reducer keeps the trail ID beside each state rather than in `LocalState`, so identical states still merge and dominance is unchanged.
- An edge that collects an item location or sets a flag, door, or Ocarina activation records the trail of the state that did so, as the end of that target's route.
- Trails point only to older records, and a flag read by an edge was set before it, so following trails and their flag dependencies never cycles. A record stays valid after its state is evicted from a reducer.
- Each step state owns its trails, stored as one segment per closure chained to its parent's segments, so that cloning a state for a trial is cheap and a failed trial's segment is freed with it.

## Steps and sweeps

The analysis keeps a traversal for every step, starting with the sphere pass. Each sweep builds its own states forward from the initial state: the state for step N+1 is the closure for the items that stay at step N. A sweep uses the previous sweep's state for step N+1 only as a source of routes to check, and drops it once it has passed step N. At step N, the items at step N or earlier are exactly those the previous sweep collected by the start of step N+1, since no item has yet moved past step N in the current sweep, so that state has the full inventory for the decision.

## Deciding a step

Items with blockers stay. The other items of the step are candidates, decided in priority order, lowest first, as the current analysis does. A step alternates grow rounds, which check recorded routes edge by edge without closures, with a walk through the undecided candidates that runs trial closures.

1. **Grow.** Take the routes to step N+1's locations, or to the goal vertex at the last step, from the latest traversal with the full inventory for the undecided candidates: in the first round, the previous sweep's state for step N+1; after a passing trial, that trial's state. Check the routes' records against an inventory of the current sweep's inventory for step N, the blocked items, and the candidates already decided to stay.
   - A record's edge is evaluated from its recorded source state and passes if any resulting state dominates the recorded state. Checking continues from the recorded state, so each record is checked independently and at most once per round.
   - Flags, doors, and the Ocarina activation count as set if the current sweep's state for step N has them or their setting record has been checked in this round. Others are left out of the evaluation.
   - When an edge fails, add back the undecided candidates and the flags left out, then remove the added items one at a time, lowest priority first, and then the added flags, keeping each one whose removal makes the edge fail. A kept flag's setting record is then checked in turn. What is kept stays in the inventory for the rest of the round and is never removed again, so each failed check adds and prunes once. With everything added back, the inventory is the one the route was recorded with, so an edge that still fails is a bug and the analysis panics.
   - Walking a route back from its target stops at a record whose vertex, in the current sweep's state for step N, holds a state that dominates the record's state: that state is reachable with no more items than the checked inventory.
2. **Walk.** Go through the undecided candidates in priority order. A candidate never added back in this round moves without a closure; the round proved that all of them can move together. An added candidate gets a trial closure from the current sweep's state for step N, with every candidate decided to move. If it fails, the candidate stays and records its blocker, and the walk continues, since the proofs assumed it stays. If it passes, the candidate moves and the proofs are out of date, so the next grow round starts for the remaining candidates.
3. **Finalize.** When every candidate is decided, the current sweep's state for step N+1 is the last passing trial if no proven move followed it, or else one closure for the decided inventory. If nothing moves, the previous sweep's state for step N+1 has the same inventory and is kept.

The added set of a round can be larger than needed, for example when an item added for a flag would have let an earlier edge pass without another added item; the trials settle this. The grow step terminates: each record is checked at most once per round, the inventory only grows, and trails and flag dependencies point only to older records, so the recursion never returns to a record on its path. Records of a parent segment are older than those of its children.

This relies on dominance being monotone: a state that dominates another can do whatever it can. The reducer already relies on this when it discards dominated states. With monotone traversal, the walk makes the same decisions as the current analysis, so results should match on the same seeds; a difference needs explaining. Compare results, trial counts, grow rounds, and time on 5 seeds.

## Documentation

When the analysis settles, describe it in `docs/generation/progression.md`, add the `progression` field to [seed data](../docs/data-formats/seed-data.md), describe trail recording in [traversal](../docs/generation/traversal.md), and remove this plan.
