"""Check that Create's jar has the GUI sheets the mod's screens draw.

The mod's screens (the Train Station and Assembly windows, the value settings board; `mod/src/machines/gui_draw.rs`) draw
pieces of these sheets exactly as Create's `AllGuiTextures` does, and fall back to flat rectangles when a sheet is missing. The
files are Create's art: the manifest's `[[jar]]` layers them from the player's own jar at
`assets/create/textures/gui/`, so they are neither committed nor packaged.

`SHEETS` must list every sheet `mod/src/kinetics/src/rules/gui_textures.rs` names (`tools/test_gui_assets.py` checks it).
"""

from zipfile import ZipFile

SHEETS = (
    "schedule_2",
    "assemble",
    "widgets",
    "icons",
    "value_settings",
    "clipboard",
    "schematics",
    "schematics_2",
    "toolbox",
    "stock_keeper",
    "stock_keeper_categories",
    "requester",
    "schedule",
    "display_link",
)
# The item screens (filters, Linked Controller), the Sequenced Gearshift and the schedule editor's inventory: `rules/gui_textures_screens.rs`.
SCREEN_SHEETS = ("filters", "filters_2", "player_inventory", "curiosities_2", "sequencer")
SHEETS += SCREEN_SHEETS


def import_gui(jar: ZipFile, dest):
    """Checks that the jar has each sheet at `assets/create/textures/gui/<name>.png`; returns the names checked. Nothing
    is written to `dest`: the `[[jar]]` layer supplies the sheets."""
    entries = set(jar.namelist())
    missing = [name for name in SHEETS if f"assets/create/textures/gui/{name}.png" not in entries]
    if missing:
        raise SystemExit(f"Create's jar lacks the GUI sheets {missing}")
    return list(SHEETS)
