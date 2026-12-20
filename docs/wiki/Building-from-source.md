# Building from source

## Layout

Older paths in the wiki's pages (`native/api/src/...`, `native/kinetics/...`) are now under `mod/src/`
(`mod/src/machines/`, `mod/src/kinetics/`).

```
mod/                  the mod: horizon-mod.toml ([native] pins), Cargo.toml, Cargo.lock (registry lock)
  src/kinetics/       the rules, no game dependency, unit-tested
  src/machines/       one module per block or system, on Horizon's mod API
  src/compat/         the compatibility layer older glue goes through
  src/ponder/         Ponder's library, storyboard playback, and client hooks
  src/mixins/         helpers for the [[native.mixin]] game patches
content/              Horizon declarations, recipes, loot, and item definitions (generated JSON, no art)
oracle/              Create 6.0.10 parity oracle (NeoForge probe, scenarios and checked results; no Create JAR)
tools/
  native_build.ps1    stages the package and builds it into an instance
  stage_package.py    assembles mod/ and content/ under target/package/, with the files derived from a Create JAR
  check_module.sh     runs the rules' and the glue's tests against a Horizon checkout
  check_ids.py        checks every create: id in mod/src against Create 6.0.10's inventory
  check_provenance.py refuses a package holding any file of Create's art
  release_check.py    checks a release tag against the installers, the pin and docs/releases/
  gen_content.py      writes Horizon declarations and item definitions
  ponder_storyboards.py  regenerates the Ponder instructions from Create 6.0.10 source
docs/releases/        each release's notes, published by the release workflow
install.ps1           installs a test build for testers
```

## Build and test

You need Python 3.11 or newer, the Horizon Launcher, and Create 6.0.10 for Minecraft 1.21.1 (NeoForge), whose JAR
the build checks and derives a few files from: `stage_package.py`'s argument, else `$CREATE_JAR`, else Horizon's
`horizon-mods/create-resources/` folder. Create's art itself isn't packaged: `[[jar]]` in `mod/horizon-mod.toml` has the
launcher layer it from the same JAR, kept in `<Horizon home>/jars/<sha512>.jar` and downloaded from Modrinth when it's missing.

- **Check:** `bash tools/check_module.sh all` runs the rules' tests (with the oracle's parity tests) and the whole
  mod's glue tests against a Horizon checkout at the pinned commit (`[native] horizon` in `mod/horizon-mod.toml`).
  The script looks for a folder named `horizon-latest` above the repository, then `$HORIZON_LATEST`; or pass the
  path as its second argument. Any clone or worktree at the pin works; this puts one beside the repository, where
  the script finds it on its own:

  ```sh
  git clone https://gitlab.com/horizon-rust/horizon.git ../horizon
  git -C ../horizon worktree add ../horizon-latest <pin>
  bash tools/check_module.sh all
  ```

  The first run compiles Horizon's mod API (several minutes); later runs take seconds.
- **IDs:** `python tools/check_ids.py` checks the mod's `create:` registry and tag references against `oracle/results/inventory.json`.
- **Build into an instance:** `powershell -File tools/native_build.ps1 [-Instance <name>]`. It regenerates the module
  lists, stages the package under `target/package/` and has the launcher compile it. A build takes 15 to 30
  minutes.
- **Make a release file:** after staging, run `cargo-horizon-mod horizon-mod build` in `target/package/`. It writes
  `target/package/target/horizon-mod/create_rs.hmod` (source, data and the derived files; no Create art); `cargo-horizon-mod horizon-mod check <file>`
  prints its SHA-256. Published releases aren't made this way: a `v<version>` tag on `main` builds and publishes one
  (`.github/workflows/release.yml`, see `AGENTS.md`, "Releases").
- **Provenance:** `python tools/check_provenance.py <create_rs.hmod or target/package> <create jar>` lists every file
  under `assets/` that is byte-identical to one in Create's jar. A release refuses any.

Use a disposable instance: a world opened without the mod loses its blocks.
