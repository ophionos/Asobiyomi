# Asobiyomi

A manga reader for Nintendo Switch homebrew that runs Mihon extensions. The owner directs the work and may not read code: explain
in plain words, and say what was not tested.

## Every session

1. Work is in GitHub issues; a milestone is a version, and its description gives a good order. Read the issue you were given, with its
   comments and what blocks it. Read `docs/ARCHITECTURE.md` before touching how the parts fit together, and `docs/DECISIONS.md` before
   changing one of them.
2. Give the issue the label `in progress`, and comment which screens and files you will change. Look at what the other issues `in progress`
   say, and choose something else if they meet. Do that one issue, in small pull requests: one that waits blocks others.
   If it grows, finish at a point where the tests pass, and open a new issue for the rest. An issue has a goal, what to do, and "done when" with the test that checks it.
3. Test it the way the issue says. Something only the console can show becomes a row in the open "needs console" issue of the milestone.
4. Work on a branch. The pull request says what was done, how it was tested and what was not, and `Closes #number`. If you made a
   decision, add a file to `docs/decisions`. Run `tools/check.sh` before each push. Merging: see below.
5. Tick the boxes that are done, and take the label off. Comment on the issue if the next session must know something.
   Status and plans go into issues, not into new files in `docs/`.

## Merging

Until 1.0, a session merges its own pull request without asking, also when the owner can see the change, and tells the owner afterwards
what is different (docs/decisions/2027-01-01-green-is-enough-for-now.md). All of this must be true:

- All checks passed on the newest commit, in the full run after it left draft. GitHub says "mergeable" before that run has even started.
- Nobody has an open question or objection on it.
- It doesn't change this section, unless the owner asked for that.

From 1.0 on, the owner decides again about everything that can be seen or noticed in the app, and about what changes the stored library, settings or
backups (docs/decisions/2026-12-31-who-merges.md).

## Rules

- Commands: `tools/fetch-fixtures.sh`, then `tools/test-core.sh` for the Rust tests. The Switch app
  builds with `switch/build-in-docker.sh`, or on GitHub with `[nro]` in the commit message. `tools/run-emulator.sh`, or
  `[emulator]` on GitHub, runs it in an emulator (docs/TESTING.md).
- GitHub runs the PC tests only for a pull request, and only those its files need. A draft walks through a few screens only: what counts
  before merging is the run after it was taken out of draft. A new folder or tool gets a line in
  `tools/tests-needed.sh`. When in doubt, let it run too much.
- Only `crates/asobi-engine` may use dexvm (D3). Changes in `vendor/` go in CREDITS.md.
- Never commit extension files, manga pages or a source repository's address.
- This repository is, or will be, public. Don't write down which sites or manga the owner reads, not in files, commit messages, issues or
  pull requests: describe the kind of site and the fault. The four test extensions may be named.
- No text for the user in code: labels live in JSON files (docs/specs/languages.md).
- No code under the GPL. Copied code needs a line in CREDITS.md.
- Rust in `switch/core` and what it uses must build with the nightly pinned in `switch/env.sh`.
