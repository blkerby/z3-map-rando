# General guidelines

- If anything is unclear, please ask the user for clarification rather than guessing.
- Avoid overengineering. Keep things as simple as possible.
- Maintaining a clean design is more important than completing a task. If things get messy, stop and propose a refactor or alternative approach.
- Ask for confirmation before diving into making changes, unless the exact desired code change is already clear from the user's request. This includes follow-up debugging after a reported regression: investigate and explain the likely cause first, but do not apply a speculative fix or design change until the user confirms that specific change.
- The z3-map-rando project is the main one under development. Do not make modifications to the submodules ALTTPRetiling or z3-json-data unless requested by the user.
- When a change is visible and significant to players, add a bullet describing it under `## Unreleased` in [`CHANGELOG.md`](CHANGELOG.md), creating that section at the top if needed. New settings options and gameplay changes that would affect player strategies belong here. Minor bugfixes and tweaks do not.
- For changes visible and significant to editor users, add a bullet under `## Unreleased` in [`crates/editor/CHANGELOG.md`](crates/editor/CHANGELOG.md), creating that section at the top if needed.
- Before changing persisted settings, option tokens, preset IDs, or seed records, consult the [settings migration rules](docs/reference/data-formats/settings.md#versioning-and-migration) or [seed migration rules](docs/reference/data-formats/seed-data.md#versioning-and-migration).

# ROM patching

- Keep [the ROM map](patches/rom_map/) current for both ASM and Rust writes. Use `scripts/rom-map.py --help` to query allocations and see the [ROM map reference](docs/reference/engine/patches.md#rom-map) for the format and checks.
- Use a unique string literal for each Rust patching context so its declaration is easy to find with `rg`.
- Run `scripts/check-seed-corpus.sh <vanilla-rom>` after tasks that change ROM patching.

# Human review

- Preserve the wording, style, and organization of the hand-maintained files `README.md`, `CONTRIBUTING.md`, `AGENTS.md`, `CHANGELOG.md`, `crates/editor/CHANGELOG.md`, `docs/README.md`, and `docs/overview/**`. As detailed below, changes to these files by agents generally require markers to ensure human review.
- Prefix each affected sentence or short string with one of these uppercase words followed immediately by a colon. Use `DRAFT` for new text to be rewritten, `REVIEW` for revised text, and `DELETE` for proposed deletions, retaining the original text for review.
- Also use these markers when adding, revising, or removing text shown to users or players, including in submodules such as `z3-json-data`. This covers short labels, accessibility text, tooltips, settings and logic descriptions, in-game messages, CLI help (including Rust doc comments used for help), and user-facing errors.
- Markers are not required for `docs/reference/**`, `docs/plans/**`, implementation code, ordinary comments, internal diagnostics, unchanged terminology reused verbatim, or in cases where an exact wording has already been specified.
- Unless asked for broader edits, make only the corrections and additions needed to keep hand-maintained text accurate and complete. Mechanical fixes such as updating link destinations need no marker. Suggest new paragraphs or sections in hand-maintained areas before drafting them unless the user or another instruction requires them, as with the `Unreleased` section in `CHANGELOG.md`.
- In code, put the marker in a separate comment immediately before the affected text, outside the runtime string. In JSON, insert a temporary `"marker"` field immediately before the affected member with the marker including its colon as the value. For several changes in one object, identify the affected members in one marker field to avoid duplicate keys. Leave schemas unchanged even if validation fails due to the `"marker"` field.
- Never remove markers unless the user explicitly instructs you to do so. Report outstanding markers introduced during the task, even when they cause validation or `scripts/check-doc-review.sh` to fail.

# Markdown guidelines

- Maintain the following docs organization: A high-level design of implemented systems in `docs/overview/`, technical reference material in `docs/reference/`, technical details that pertain to a single patch or module in code comments near the implementation, and plans for work not yet done in `docs/plans/`. Link from existing README text when needed. When planned work is complete, move its lasting design into the appropriate documentation and remove the plan.
- Write each Markdown paragraph on a single source line without hard wrapping, including paragraphs in list items. 

# Rust style guidelines

- Do not add permanent tests unless the user explicitly requests them. Tests added temporarily while developing must be removed before completing the task.
- Avoid excessive validation checks. This includes `assert!`, `debug_assert!`, `ensure!`, validation branches, schema checks, invariant checks, and new error paths. Use these sparingly, only when needed to guard what would otherwise be a risky path.
- Avoid iterator chains that combine operations such as mapping, filtering, and collecting. Prefer loops instead. Simple one-liners like `.into_iter().collect()` are ok.
- Avoid creating helper functions that are only used in one place or which would be simpler to inline.
- Likewise, avoid creating "wrapper" functions which do nothing other than call out to one other function.
- Avoid casts or `from`-conversions of `bool` to integer types. Use `if-else` instead.
- Function names should start with a verb.

# ASM guidelines

- In hooked code, always check all used registers and scratch RAM to see if they are free or if they need to be saved/restored.
- Be careful with stack-affecting operations such as PHA/PLA, JSR/RTS, JSL/RTL: make sure they are properly balanced under all possible control flow paths.
- Give every branch instruction (such as BEQ, BNE, BRA, or BRL) a label as its target, never a literal address (Asar would interpret it as a relative offset). To branch into vanilla code, define a label at the target with `org`, such as a `return_<point>` label.
- Use the rom_map to keep track of what space is available in the ROM and RAM. Update it when making changes.

## Style

- Name Asar free-space bounds `free_space_bank_<bank>_start` and `free_space_bank_<bank>_end`, with an explicit lowercase hexadecimal bank such as `free_space_bank_a0_start`. Number multiple ranges as `start_1`/`end_1`, `start_2`/`end_2`, and so on. Prefer to use fewer free-space blocks, using just one when possible. Prefer bank `$A0` for new code. For vanilla banks, prefer not to reuse the space freed by obsoleted routines; instead, prefer doing JML to a non-vanilla bank (e.g. `$A0`). Short jumps/calls can be used if it helps speed up a hook in a performance-sensitive part of the code (such as the NMI handler).
- Anchor every code address exported through `symbols.inc` in its defining patch, and assert that the defining label equals the exported symbol. If the export starts a free-space block, keep the block's start address independent, use `org !free_space_bank_<bank>_start`, and then assert the label equality. Before an export within a block, use `assert pc() <= !ExportedRoutine` followed by `org !ExportedRoutine`; use `==` instead of `<=` when fallthrough requires no gap. Retain the final free-space end assertion so the anchors form a monotonic chain from the independently declared start through every exported entry to the end. A direct replacement in vanilla space may use `org !ExportedRoutine` directly.
- Where a control transfer is injected into vanilla code, use a label of the form `hook_<point>` after the Asar `org`, where `<point>` describes the process being interrupted, not the displaced instructions specifically. Keep generic routines not tied to one hook point action-named, even when a hook calls them directly. When a hook runs multiple instructions displaced at its `org` site, precede each such block with `; Run hi-jacked instructions:` and separate the block from other instructions with blank lines. For a single displaced instruction, append `; Run hi-jacked instruction` to that instruction instead.
- When patching vanilla code, do not use more than 3 NOP instructions in a row. Instead use BRA.
- For labels that only identify where patched code returns to existing vanilla code, use `return_<point>`, where `<point>` describes the point or process being returned to.
- When a routine is entered by falling through from the code above it, put a comment such as `; Entered by fallthrough from LoadScreen.` on the line immediately above its label, naming the routine it falls through from.
H