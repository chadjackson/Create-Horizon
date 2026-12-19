#!/usr/bin/env python3
"""The oracle: Create 6.0.10 on a NeoForge 1.21.1 test server, as the reference our port is checked against.

It installs the server into a work folder outside the repository (the Create jar must never enter the repository),
puts the player's Create jar and our probe beside it, starts it once, and writes into `oracle/results/`:

- `inventory.json`: everything Create registers, written by the probe (`oracle/probe`);
- `stress.tsv`: Create's default stress values, each block's impact and each generator's capacity, from the
  `[kinetics.stressValues.v2]` section of the `create-server.toml` it writes;
- `scenarios.tsv`: the kinetic scenarios of `oracle/scenarios.tsv` built in Create, step by step, with each block's
  speed and its network (which one, its stress and capacity) read with `/data get block`, or `-` where the
  block isn't there (broken, or not placed yet).

    python oracle/run.py --java "C:/Program Files/Eclipse Adoptium/jdk-21.0.8.9-hotspot/bin/java.exe"

The jar is looked up in `--jar` (default: `~/.cache/horizon-create/create-1.21.1-6.0.10.jar`) and checked by its
SHA-512. Build the probe first: `oracle/probe/gradlew build`.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import queue
import re
import shutil
import subprocess
import sys
import threading
import time
import tomllib
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CACHE = Path.home() / ".cache" / "horizon-create"

CREATE_JAR = "create-1.21.1-6.0.10.jar"
CREATE_SHA512 = (
    "11cc8fc049d2f67f6548c7abfada6b82a3adb5c7ca410a742de04bbca76e03862c518721b88d806f6e6d768a4d68531fdb903a85859b25d1484d550cc7bafd4b"
)
CREATE_URL = "https://modrinth.com/mod/create/version/6.0.10+mc1.21.1"
NEOFORGE = "21.1.250"
NEOFORGE_INSTALLER = (
    f"https://maven.neoforged.net/releases/net/neoforged/neoforge/{NEOFORGE}/neoforge-{NEOFORGE}-installer.jar"
)
PROBE_JAR = REPO / "oracle" / "probe" / "target" / "libs" / "horizon_create_probe-0.1.0.jar"
RESULTS = REPO / "oracle" / "results"

SCENARIOS = REPO / "oracle" / "scenarios.tsv"
# Every scenario's origin: a flat world's grass is at y = -61, so blocks a few below the origin are in the air.
ORIGIN = (0, -55, 0)
# The box cleared around the origin before each scenario; every scenario fits in it.
CLEAR = ((-4, -4, -4), (20, 6, 12))
SETTLE_SECONDS = 3.0
# Between two placements: a few ticks, so Create settles each before the next, as when a player places them.
PLACE_SECONDS = 0.2
# Block entity data a scenario places but Create recounts as the block runs: a Sequenced Gearshift's instruction
# duration, counted from the speed it turns at.
RECOUNTED = ("InstructionDuration",)
COLUMNS = ["scenario", "step", "x", "y", "z", "block", "speed", "network", "stress", "capacity"]


def sha512(path: Path) -> str:
    digest = hashlib.sha512()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def check_jar(jar: Path) -> None:
    if not jar.is_file():
        sys.exit(f"{jar} is missing: download {CREATE_JAR} from {CREATE_URL}")
    if sha512(jar) != CREATE_SHA512:
        sys.exit(f"{jar} is not Create 6.0.10 for NeoForge 1.21.1 (its SHA-512 differs)")


def install_server(server: Path, java: str) -> None:
    if (server / "libraries" / "net" / "neoforged" / "neoforge" / NEOFORGE).is_dir():
        return
    server.mkdir(parents=True, exist_ok=True)
    installer = server.parent / f"neoforge-{NEOFORGE}-installer.jar"
    if not installer.is_file():
        print(f"downloading {NEOFORGE_INSTALLER}")
        urllib.request.urlretrieve(NEOFORGE_INSTALLER, installer)
    subprocess.run([java, "-jar", str(installer), "--installServer", str(server)], check=True, cwd=server.parent)


def prepare(server: Path, jar: Path) -> None:
    mods = server / "mods"
    shutil.rmtree(mods, ignore_errors=True)
    mods.mkdir()
    shutil.copy2(jar, mods / CREATE_JAR)
    shutil.copy2(PROBE_JAR, mods / PROBE_JAR.name)
    shutil.rmtree(server / "oracle_world", ignore_errors=True)
    (server / "eula.txt").write_text("eula=true\n")
    (server / "server.properties").write_text(
        "\n".join(
            [
                "level-name=oracle_world",
                "level-type=minecraft\\:flat",
                "generate-structures=false",
                "online-mode=false",
                "server-port=25597",
                "spawn-protection=0",
                "spawn-monsters=false",
                "spawn-animals=false",
                "max-players=1",
                "",
            ]
        )
    )


class Server:
    """The test server, with its console on a pipe."""

    def __init__(self, server: Path, java: str, inventory: Path):
        args_file = "win_args.txt" if os.name == "nt" else "unix_args.txt"
        command = [
            java,
            "-Xmx2G",
            f"-Dhorizon_create.probe.out={inventory}",
            f"@libraries/net/neoforged/neoforge/{NEOFORGE}/{args_file}",
            "nogui",
        ]
        self.process = subprocess.Popen(
            command,
            cwd=server,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        self.lines: queue.Queue[str] = queue.Queue()
        self.log = (server / "oracle-console.log").open("w", encoding="utf-8")
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self) -> None:
        assert self.process.stdout is not None
        for line in self.process.stdout:
            self.log.write(line)
            self.lines.put(line.rstrip("\n"))
        self.lines.put("")

    def wait_for(self, pattern: str, timeout: float) -> re.Match[str]:
        deadline = time.monotonic() + timeout
        regex = re.compile(pattern)
        while time.monotonic() < deadline:
            try:
                line = self.lines.get(timeout=max(0.0, deadline - time.monotonic()))
            except queue.Empty:
                break
            if self.process.poll() is not None and line == "":
                raise RuntimeError("the server stopped; see oracle-console.log")
            match = regex.search(line)
            if match:
                return match
        raise TimeoutError(f"no line matching {pattern!r} within {timeout} s")

    def run(self, command: str) -> None:
        assert self.process.stdin is not None
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def place(self, x: int, y: int, z: int, block: str) -> None:
        """Sets the block, or stops the run if the command fails (a property the block doesn't have)."""
        self.run(f"setblock {x} {y} {z} {block}")
        found = self.wait_for(r"Changed the block at|Could not set the block|(<--\[HERE\])", 10)
        if found.group(1):
            raise RuntimeError(f"setblock {x} {y} {z} {block} failed; see oracle-console.log")

    def block_data(self, x: int, y: int, z: int) -> str | None:
        """The block entity's data, or None where there is no block entity (air: the block broke)."""
        self.run(f"data get block {x} {y} {z}")
        found = self.wait_for(rf"{x}, {y}, {z} has the following block data: (.*)$|(not a block entity)", 10)
        return found.group(1)

    def holds(self, x: int, y: int, z: int, block: str) -> bool:
        """Whether the block there is still in the state, with the data, it was placed with: all but the data Create
        recounts as it runs (`RECOUNTED`)."""
        block = re.sub(rf"\b(?:{'|'.join(RECOUNTED)}):-?[0-9]+,?", "", block)
        self.run(f"execute if block {x} {y} {z} {block}")
        found = self.wait_for(r"Test (passed|failed)|(<--\[HERE\])", 10)
        if found.group(2):
            raise RuntimeError(f"execute if block {x} {y} {z} {block} failed; see oracle-console.log")
        return found.group(1) == "passed"

    def stop(self) -> None:
        self.run("stop")
        try:
            self.process.wait(timeout=60)
        finally:
            self.log.close()


def number(snbt: str, key: str) -> float | None:
    match = re.search(rf"\b{key}: ?(-?[0-9.]+(?:E-?[0-9]+)?)[bsfdL]?\b", snbt)
    return float(match.group(1)) if match else None


def network(snbt: str) -> str:
    match = re.search(r"Network: ?\{([^}]*)\}", snbt)
    return match.group(1) if match else ""


Pos = tuple[int, int, int]


def scenarios() -> dict[str, list[list[tuple[Pos, str]]]]:
    """Each scenario's steps, each a list of (position, block) placements in order."""
    found: dict[str, list[list[tuple[Pos, str]]]] = {}
    for line in SCENARIOS.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, step, x, y, z, block = line.split("\t")
        steps = found.setdefault(name, [])
        while len(steps) <= int(step):
            steps.append([])
        steps[int(step)].append(((int(x), int(y), int(z)), block))
    return found


def world(pos: Pos) -> Pos:
    return (ORIGIN[0] + pos[0], ORIGIN[1] + pos[1], ORIGIN[2] + pos[2])


def clear(server: Server) -> None:
    low, high = world(CLEAR[0]), world(CLEAR[1])
    server.run(f"fill {' '.join(map(str, low))} {' '.join(map(str, high))} minecraft:air")
    server.run("kill @e[type=minecraft:item]")
    time.sleep(1.0)


def scenario_rows(server: Server, name: str, steps: list[list[tuple[Pos, str]]]) -> list[str]:
    """Builds the scenario step by step and reads every Create block it names after each step. A block is the
    one last placed there; networks are labelled n1, n2... in the order they first appear in a step's rows, as
    Create's own ids are positions. Create's `Size` isn't read: a block keeps the size its network had when the
    stress or capacity last changed, so it is stale.

    A block still there must be in the state, with the data, the scenario placed it with: the rules are given
    those, so a scenario whose blocks Create changes (a neighbour's update, a redstone signal other than the one
    written) is wrong, and the run stops."""
    clear(server)
    positions = list(dict.fromkeys(pos for step in steps for pos, block in step if block.startswith("create:")))
    placed: dict[Pos, str] = {}
    rows = []
    for index, step in enumerate(steps):
        for pos, block in step:
            server.place(*world(pos), block)
            time.sleep(PLACE_SECONDS)
            placed[pos] = block
        time.sleep(SETTLE_SECONDS)
        labels: dict[str, str] = {}
        for pos in positions:
            data = server.block_data(*world(pos))
            row: list[object] = [name, index, *pos]
            if data is None:
                row += ["-"] * 5
            else:
                if not server.holds(*world(pos), placed[pos]):
                    raise RuntimeError(f"{name} step {index} at {pos}: Create changed {placed[pos]}")
                net = network(data)
                ident = re.search(r"Id: ?(-?[0-9]+)", net)
                label = labels.setdefault(ident.group(1), f"n{len(labels) + 1}") if ident else "-"
                row += [re.split(r"[\[{]", placed[pos], maxsplit=1)[0], number(data, "Speed")]
                if net:
                    row += [label, number(net, "Stress"), number(net, "Capacity")]
                else:
                    row += ["-"] * 3
            rows.append("\t".join(str(value) for value in row))
    return rows


def stress_rows(server_dir: Path) -> list[str]:
    """Create's default stress values as it writes them into a new server config: `kind block value` rows."""
    config = tomllib.loads((server_dir / "config" / "create-server.toml").read_text(encoding="utf-8"))
    section = config["kinetics"]["stressValues"]["v2"]
    rows = ["\t".join(["kind", "block", "value"])]
    for kind in ("impact", "capacity"):
        rows += ["\t".join([kind, f"create:{block}", str(value)]) for block, value in sorted(section[kind].items())]
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--jar", type=Path, default=CACHE / CREATE_JAR)
    parser.add_argument("--work", type=Path, default=CACHE / "oracle")
    parser.add_argument("--java", default="java", help="a Java 21 runtime")
    options = parser.parse_args()

    check_jar(options.jar)
    if not PROBE_JAR.is_file():
        sys.exit(f"{PROBE_JAR} is missing: build the probe with oracle/probe/gradlew build")
    server_dir = options.work / "server"
    install_server(server_dir, options.java)
    prepare(server_dir, options.jar)

    RESULTS.mkdir(parents=True, exist_ok=True)
    server = Server(server_dir, options.java, RESULTS / "inventory.json")
    try:
        # The server logs "Done" when it has started; ServerStartedEvent, where the probe writes, follows it.
        server.wait_for(r"Done \(", 600)
        server.wait_for(r"horizon_create_probe: inventory written", 60)
        stress = stress_rows(server_dir)
        (RESULTS / "stress.tsv").write_text("\n".join(stress) + "\n", encoding="utf-8", newline="\n")
        server.run("forceload add -32 -32 32 32")
        rows = ["\t".join(COLUMNS)]
        for name, steps in scenarios().items():
            rows += scenario_rows(server, name, steps)
        (RESULTS / "scenarios.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8", newline="\n")
        print("\n".join(rows))
    finally:
        server.stop()


if __name__ == "__main__":
    main()
