# Create for Horizon, in Rust

A from-scratch Rust rewrite of [Create](https://github.com/Creators-of-Create/Create) for
[Horizon](https://playhorizon.dev) ([source](https://gitlab.com/horizon-rust/horizon)), the Rust reimplementation of Minecraft: Java Edition 26.3.
Horizon has no Java runtime, so Create's jar cannot run there; this ports its rules to Horizon's native mod API.

It is written on Horizon's **trait API** (named hook points with versioned contracts). One native mixin is left (it
collides the local player with moving contraptions, which the API can't do yet), so each release is built for one exact
Horizon build: `nightly-2026-12-20-c666da0` at the moment. The mod's id is `create_rs`; its blocks and items keep
Create's `create:` ids.

## Try it (betas)

Betas are on the [Releases](https://github.com/leanwrldd/Create-Horizon/releases) page; the latest is `v0.1.0-beta5`
(mod 0.1.8). You need the [Horizon Launcher](https://playhorizon.dev) **0.2.109-mirror.5 or newer**, opened once and
signed in with an account that owns Minecraft: Java Edition. **Windows x64 and Linux x64 only for now:** Horizon's
GitHub organisation is hidden, and only those launchers download from Horizon's own host.

Download the installer from the release and run it. On Windows, `install.ps1`:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

On Linux, `install.sh`, in a terminal:

```sh
sh install.sh
```

It finds the launcher's program by itself (on the PATH); if it can't, pass it with `--launcher PATH`. It makes an
instance (`create-test`) on the right Horizon nightly, installs the mod and has the launcher compile it. The mod is
Rust source compiled on your computer, so the first build downloads Rust and takes about 20 to 30 minutes.

**The first time you play, the launcher asks to download Create's jar** (`create-1.21.1-6.0.10.jar`, about 19 MB,
from Modrinth): say yes. Create's models, textures and sounds come from that jar, checked by its hash; the mod doesn't
carry them. From the command line, `play` takes `--allow-jar-downloads` for the same.

Installing by hand on the exact Horizon nightly, and what the installer does, are on
[Installing](docs/wiki/Installing.md).

Keep it away from worlds you care about: a world opened without the mod loses its Create blocks. Report bugs with
the [bug form](https://github.com/leanwrldd/Create-Horizon/issues/new/choose); each release lists what to test.

## Airships (in progress)

The first stage of [Create Aeronautics](https://modrinth.com/mod/create-aeronautics) (Simulated, Aeronautics and
Offroad) is on the `feat/airships` branch:

- **What a ship does:** glue a build, assemble it with a Physics Assembler, and lift it with a Hot Air Burner under
  an envelope balloon. A propeller pushes it, you can ride it, and it sets down again as blocks.
- **Physics:** [Rapier](https://rapier.rs), through the Cogtopia port's `sable-core` (MIT). None of Sable's own code
  is used.

What works, what differs and the plan for the rest are in [docs/airships.md](docs/airships.md).

## Progress

![How much of Create is ported](progress/progress.svg)

<!-- progress:start -->
| Area | Done | Total | |
|---|---:|---:|---:|
| Kinetics | 55 | 55 | 100% |
| Materials | 20 | 20 | 100% |
| Logistics | 51 | 51 | 100% |
| Fluids | 18 | 18 | 100% |
| Contraptions | 42 | 42 | 100% |
| Schematics | 5 | 5 | 100% |
| Curiosities | 13 | 13 | 100% |
| Palettes | 39 | 39 | 100% |
| **All** | **243** | **243** | **100.0%** |
<!-- progress:end -->

Every block and item registered in Create's `AllBlocks.java` and `AllItems.java` counts once, under the section
it is registered in (a dyed set like the 16 seats counts as one). It counts as done once `content/` declares it.
That measures breadth, not depth: a declared block can still be missing behaviour listed in the wiki pages. Redraw the chart
and this table after adding blocks:

```bash
python tools/progress.py
```

## Documentation

What works, block by block, with every stand-in and known difference from Create, is in the wiki pages under
[`docs/wiki/`](docs/wiki/Home.md):

- [Installing](docs/wiki/Installing.md): test builds, the installer, installing by hand
- [Status](docs/wiki/Status.md): progress, what was tried in game, what isn't done
- [Kinetics](docs/wiki/Kinetics.md): the kinetics core and the machines
- [Logistics](docs/wiki/Logistics.md): depot, belts, chutes, funnels, tunnels, arm, vaults, packages
- [Fluids](docs/wiki/Fluids.md): tanks, pipes, pumps, hose pulley, spout, item drain, valves
- [Contraptions](docs/wiki/Contraptions.md): pistons, bearings, chassis, glue, pulleys, gantries, actors, carts
- [Trains](docs/wiki/Trains.md)
- [Redstone and displays](docs/wiki/Redstone-and-displays.md): redstone parts, Display Link, Display Board, Nixie Tubes
- [Curiosities](docs/wiki/Curiosities.md): goggles, equipment and small leftovers
- [Materials and palettes](docs/wiki/Materials-and-palettes.md): materials, building blocks, girders, seats, copycats
- [Schematics](docs/wiki/Schematics.md)
- [Settings](docs/wiki/Settings.md): value boxes and the click stand-ins for Create's screens
- [Ponder](docs/wiki/Ponder.md)
- [Building from source](docs/wiki/Building-from-source.md): layout, build and test
- [Licence and credit](docs/wiki/Licence-and-credit.md)

## Licence and credit

Code here is MIT. Create's gameplay rules are ported from Create's MIT-licensed source, credit to the Creators of
Create. Create's original artwork (models, textures, sounds) is All Rights Reserved. It isn't in this repository or in
release files: the launcher takes it from your own copy of Create's jar, which it downloads from Modrinth the first time.
