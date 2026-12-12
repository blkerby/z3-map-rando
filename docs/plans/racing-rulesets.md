# Racing rulesets

- Define versioned JSON rules keyed by patch-time setting path. Start with `match_seed`, `allowed_values`, and `disallowed_values`. Validate paths and operands against the applicable settings. Allow `match_seed` only for values recorded in the seed. All constraints on a path must hold. Add operators only when a race needs them.
- Evaluate the effective values after resolving the seed's settings, temporary gameplay edits, and presentation or control preferences. Report each violation with its path, constraint, expected values, and actual value. Report generation compatibility separately so organizers can distinguish a race violation from a change affecting seed completion.
- Store the applied ruleset definition and its interpretation version with the seed. A later tournament rules edit must preserve the interpretation of existing seeds. Apply the seed format's restrictions on arbitrary public text.
- Decide how to enforce violations. Options include blocking the patch or allowing play with a title-screen or menu indicator. If an indicator is chosen, pass the conformance result to the patcher.
