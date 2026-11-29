# Release checklist

## Before tagging a release

- [ ] Run the [seed corpus](data-formats/seed-data.md#seed-corpus) through the ROM patcher on the release candidate. This makes sure that old seeds still work. From the repository root, pass the path to the unheadered Japanese 1.0 ROM.

  ```sh
  scripts/check-seed-corpus.sh "path/to/vanilla.sfc"
  ```

  The script builds the current catalogs, then runs `patch_seed_corpus`. Confirm that the test passed.
