"""The minecart contraptions: `create:cart_assembler`, `create:controller_rail`, `create:minecart_anchor` and the
items `create:minecart_contraption`, `create:furnace_minecart_contraption`, `create:chest_minecart_contraption`
(module `cart_assembler`).

Create `mc1.21.1/dev` at 4148fd8: `AllBlocks.CART_ASSEMBLER` (`SharedProperties.stone`, `noOcclusion`,
`MapColor.COLOR_GRAY`, `axeOrPickaxe`, `BlockStateGen.cartAssembler()`, tags `minecraft:rails` and
`create:safe_nbt`, item `CartAssemblerBlockItem`), `AllBlocks.CONTROLLER_RAIL` (properties of a powered rail,
`pickaxeOnly`, `ControllerRailGenerator`, tag `minecraft:rails`, flat item), `AllBlocks.MINECART_ANCHOR`
(`SharedProperties.stone`, no item, no loot, no shape), `AllItems.MINECART_CONTRAPTION` and its two kin, the
recipes `crafting/kinetics/{cart_assembler,controller_rail,minecart_from_contraption_cart,
furnace_minecart_from_contraption_cart}` (Create has no file for the chest one).

States, as `CartAssemblerBlock` and `ControllerRailBlock` declare them: the assembler has `shape` (the template
rail's), `powered`, `backwards` and `rail_type`; the controller rail `shape` (the template powered rail's six
straight shapes), `backwards` and `power` 0 to 15, the signal it carries. The rail templates make carts run on
them. The behaviour is `mod/src/machines/{cart_assembler,controller_rail,minecart_contraption}.rs`; the rules are
`rules/{cart_assembler,controller_rail}.rs`.
"""

from gen_content import ANDESITE, GRAY, block

RAIL_TYPES = ["regular", "powered_rail", "detector_rail", "activator_rail", "controller_rail"]
RAIL_ITEMS = {
    "regular": "minecraft:rail",
    "powered_rail": "minecraft:powered_rail",
    "detector_rail": "minecraft:detector_rail",
    "activator_rail": "minecraft:activator_rail",
    "controller_rail": "create:controller_rail",
}
BOOL = {"type": "boolean"}
POWER = {"type": "enum", "values": [str(n) for n in range(16)]}

BLOCKS = {
    # `minecraft:rail`'s states (`shape`, `waterlogged`) plus Create's. The shape is the rail's own; the block
    # entity keeps it to the two straight level ones.
    "cart_assembler": block(
        {"powered": BOOL, "backwards": BOOL, "rail_type": {"type": "enum", "values": RAIL_TYPES}},
        {"powered": "false", "backwards": "false", "rail_type": "powered_rail"},
        ANDESITE, GRAY, render_shape="MODEL", template="minecraft:rail"),
    # `minecraft:powered_rail`'s states (`shape`, `powered`, `waterlogged`) plus Create's.
    "controller_rail": block(
        {"backwards": BOOL, "power": POWER}, {"backwards": "false", "power": "0"},
        {"hardness": 0.7, "explosion_resistance": 0.7, "requires_tool": False, "sounds": "minecraft:rail"},
        GRAY, render_shape="MODEL", template="minecraft:powered_rail"),
    # `MinecartAnchorBlock`: stands for the assembler inside a structure; never in the world.
    "minecart_anchor": block({"axis": {"type": "enum", "values": ["x", "z"]}}, {"axis": "x"}, ANDESITE, GRAY,
                             render_shape="MODEL"),
}
BLOCKS["minecart_anchor"]["item"] = False
# The assembler is no cube: a rail's flat outline, with its collision for entities other than carts left to the rail.
BLOCKS["cart_assembler"]["properties"]["occludes"] = False
BLOCKS["minecart_anchor"]["properties"]["occludes"] = False

# `pickaxeOnly()` for the Controller Rail; the anchor is in no tool tag and drops nothing.
PICKAXE_ONLY = {"controller_rail"}
MINEABLE = {"minecart_anchor": []}


def _pool(item, condition=None):
    pool = {
        "rolls": 1,
        "entries": [{"type": "minecraft:item", "name": item}],
        "condition": condition or {"type": "minecraft:survives_explosion"},
    }
    return pool


# `CartAssemblerBlock.getDrops`: the assembler and the rail it stands for.
LOOT = {
    "minecart_anchor": None,
    "cart_assembler": [_pool("create:cart_assembler")] + [
        _pool(RAIL_ITEMS[kind], {"type": "minecraft:all_of", "terms": [
            {"type": "minecraft:survives_explosion"},
            {"type": "minecraft:match_block", "blocks": "create:cart_assembler",
             "state": {"rail_type": kind}}]})
        for kind in RAIL_TYPES],
}

ITEMS = {
    name: {"template": "minecraft:iron_ingot", "max_stack_size": 1}
    for name in ("minecart_contraption", "furnace_minecart_contraption", "chest_minecart_contraption")
}

# Both are rails (`BlockTags.RAILS`): carts are put on them and the minecart item places on them.
TAGS = {
    "minecraft:block/rails": ["create:cart_assembler", "create:controller_rail"],
    "create:block/safe_nbt": ["create:cart_assembler"],
}

TAB = ["cart_assembler", "controller_rail"]

NAMES = {
    "block.create.cart_assembler": "Cart Assembler",
    "block.create.controller_rail": "Controller Rail",
    "block.create.minecart_anchor": "Minecart Anchor",
    "item.create.minecart_contraption": "Minecart Contraption",
    "item.create.furnace_minecart_contraption": "Furnace Minecart Contraption",
    "item.create.chest_minecart_contraption": "Chest Minecart Contraption",
    "create.block.cart_assembler.invalid": "Place a Cart Assembler on a rail",
    "create.contraptions.cart_movement_mode": "Cart Movement Mode",
    "create.contraptions.cart_movement_mode.rotate": "Rotate with the cart",
    "create.contraptions.cart_movement_mode.rotate_paused": "Rotate with the cart, pause actors while turning",
    "create.contraptions.cart_movement_mode.rotation_locked": "Keep the facing",
    "create.contraption.minecart_contraption_too_big": "This Minecart Contraption is too big to be picked up",
    "create.contraption.minecart_contraption_illegal_pickup": "A mysterious force stops the Minecart Contraption "
                                                              "from being picked up",
}

RECIPES = {
    # `recipe/crafting/kinetics/cart_assembler`, in Horizon's 26.3 form.
    "crafting/kinetics/cart_assembler": {
        "type": "minecraft:crafting_shaped", "category": "misc",
        "pattern": ["CRC", "L L"],
        "key": {"C": "create:andesite_alloy", "L": "#minecraft:logs", "R": "#c:dusts/redstone"},
        "result": {"id": "create:cart_assembler", "count": 1},
    },
    "crafting/kinetics/controller_rail": {
        "type": "minecraft:crafting_shaped", "category": "misc",
        "pattern": ["A A", "ASA", "AEA"],
        "key": {"A": "#c:ingots/gold", "S": "#c:rods/wooden", "E": "create:electron_tube"},
        "result": {"id": "create:controller_rail", "count": 6},
    },
    "crafting/kinetics/minecart_from_contraption_cart": {
        "type": "minecraft:crafting_shapeless", "category": "misc",
        "ingredients": ["create:minecart_contraption"],
        "result": {"id": "minecraft:minecart", "count": 1},
    },
    "crafting/kinetics/furnace_minecart_from_contraption_cart": {
        "type": "minecraft:crafting_shapeless", "category": "misc",
        "ingredients": ["create:furnace_minecart_contraption"],
        "result": {"id": "minecraft:furnace_minecart", "count": 1},
    },
}

