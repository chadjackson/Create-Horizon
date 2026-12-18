# Create for Horizon, in Rust

A from-scratch Rust rewrite of [Create](https://github.com/Creators-of-Create/Create) for
[Horizon](https://github.com/horizon-rust/horizon), the Rust reimplementation of Minecraft: Java Edition 26.3.
Horizon has no Java runtime, so Create's jar cannot run there; this ports its rules to Horizon's native mod API.

It is written on Horizon's **trait API** (named hook points with versioned contracts), not on source mixins, so it
is not pinned to one Horizon commit.

## Try it (test builds)

Test builds are on the [Releases](https://github.com/leanwrldd/Create-Horizon/releases) page. You need the
[Horizon Launcher](https://playhorizon.dev), signed in with an account that owns Minecraft: Java Edition. Download
the installer from the release and run it. On Windows, `install.ps1`:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

On macOS or Linux, `install.sh`, in a terminal:

```sh
sh install.sh
```

It finds the launcher's program by itself (on the PATH, or inside the app in Applications on macOS); if it can't, pass
it with `--launcher PATH`.

Installing by hand on the exact Horizon nightly, and what the installer does, are on
[Installing](docs/wiki/Installing.md).

Keep it away from worlds you care about: a world opened without the mod loses its Create blocks. Report bugs with
the [bug form](https://github.com/leanwrldd/Create-Horizon/issues/new/choose); each release lists what to test.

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
