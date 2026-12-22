# Working in this repository

Rules for everyone who changes this repository, people and coding agents alike. Read this first, then
`HANDOFF.md` (where the port stands, how to build and test), `README.md`, `MODULES.md` and `MIGRATION.md`.

## Branches

| Branch | What it holds | Who writes to it |
|---|---|---|
| `main` | Released code only. Every commit on it is a release or a hotfix, and each release is tagged. | Pull requests from `develop` (a release) or from `fix/…` (a hotfix) only |
| `develop` | The next release: everything merged and checked, not yet released. | Pull requests only |
| `feat/<topic>`, `fix/<topic>`, `chore/<topic>`, `docs/<topic>` | One piece of work each. | Their author |

- Nobody pushes to `main` or `develop` directly, maintainers included. Both are protected on GitHub.
- A work branch starts from the current `develop` and goes back into it through a pull request. Keep it short-lived:
  a branch that lives longer than a few days merges `develop` into itself instead of drifting.
- An agent's worktree branch (`.claude/worktrees/<name>`) is a work branch like any other. It's pushed and goes through
  a pull request; it is not merged into `develop` or `main` locally.
- Never force-push `main` or `develop`. Don't rebase or force-push a work branch once someone else has pushed to it or
  reviewed it: merge `develop` into it instead.

## Pull requests

- **Into `develop`:** squash merge, so each piece of work is one commit on `develop`. The squash commit's title is the
  pull request's title.
- **Release, `develop` → `main`:** a merge commit, never a squash, so `main` and `develop` keep one history and don't
  need back-merges.
- **Hotfix:** `fix/<topic>` from `main`, a pull request into `main`, then `main` is merged into `develop` (a pull
  request too).
- **Before opening one,** do what used to be done after merging an agent's branch:
  1. Regenerate with `python tools/gen_modules.py`, `gen_forward.py`, `gen_parts.py` and `gen_migration.py`. Keep only
     real changes; line-ending noise is common.
  2. Run `bash tools/check_module.sh all`.
  3. Run `python tools/progress.py`.

  Don't run `tools/gen_content.py` over all of `content/` (see `HANDOFF.md`).
- **The description** says what changes and why, in plain words. It says how it was checked: the tests that ran, and
  for anything players see, whether it was built and played (what was seen, on which build) or is "not built or
  played". It links the Horizon issues it depends on or files.
- **Size:** one topic per pull request. A wave of agent work is several pull requests, not one.
- **Every commit builds and passes the checks,** so `git bisect` works on `develop` and `main`.

## Commits

- Authored as yourself (your GitHub account). Agents commit under the account of the person running them.
- No `Co-Authored-By` or other AI attribution lines.
- The title says what changed in the game or the code, as the existing history does. Details, numbers and what was
  checked go in the body.

## Releases

1. On a `chore/release-<version>` branch from `develop`, make the release changes:
   - bump `version` in `mod/horizon-mod.toml`;
   - point the installers' default tag (`install.ps1`, `install.sh`) at the new tag;
   - write the release notes in `docs/releases/v<version>.md`: they become the GitHub release's text.
   `python tools/release_check.py v<version>` says whether all three are done.
2. Merge it into `develop` through a pull request.
3. Open the release pull request `develop` → `main`, titled `Release v<version>`.
4. After the merge, tag the merge commit on `main` as `v<version>` and push the tag. Pre-releases use
   `v<version>-beta<n>`. Nobody builds or uploads a release by hand: the tag starts `.github/workflows/release.yml`,
   which
   - refuses a tag that isn't on `main` or that `tools/release_check.py` finds out of step;
   - runs every CI check on the tagged commit;
   - refuses a package holding any file of Create's art (`tools/check_provenance.py`);
   - publishes the release from the tag: `create_rs.hmod`, both installers, `SHA256SUMS` and the notes. A tag
     with a `-` part is a pre-release.

   If it fails, nothing is published: fix it through a pull request, delete the tag and push it again on the new
   merge commit.

## The Horizon pin

`[native] horizon` in `mod/horizon-mod.toml` names the one Horizon build the mod is made for. It moves only in a
pull request of its own. That pull request changes every place that repeats the pin, together:

- the manifest;
- `install.ps1` and `install.sh`;
- `tools/native_build.ps1`;
- `README.md` and `HANDOFF.md`.

It is always a build with a published SDK: `cargo horizon-mod update --horizon <full sha>` says what the move breaks.

## Game patches

Prefer the mod API. Each `[[native.mixin]]` row has a Horizon issue asking for the API that would replace it, linked
from the row's comment. A patch makes the package work on exactly one Horizon build.

## Create's art

Create's own assets (models, textures, sounds, language text, Ponder scenes) are All Rights Reserved. They are never
committed. Create's data (recipes, loot tables, tags) is MIT, like its code.
