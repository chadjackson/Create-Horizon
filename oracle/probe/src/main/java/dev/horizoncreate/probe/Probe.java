package dev.horizoncreate.probe;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.entity.BlockEntityType;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import net.neoforged.bus.api.SubscribeEvent;
import net.neoforged.fml.ModList;
import net.neoforged.fml.common.EventBusSubscriber;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.event.server.ServerStartedEvent;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The oracle's probe. When the server has started and the system property {@code horizon_create.probe.out} names a
 * file, it writes there every registry entry and every tag in Create's namespace, with each block's state properties,
 * its item, its block entity type and the behaviour of its default state that a Horizon template carries (fire,
 * lava and pistons). The output is sorted, so the same Create jar always gives the same file.
 */
@Mod(Probe.MOD_ID)
@EventBusSubscriber(modid = Probe.MOD_ID)
public final class Probe {
    static final String MOD_ID = "horizon_create_probe";
    static final String NAMESPACE = "create";
    static final String OUT_PROPERTY = "horizon_create.probe.out";
    private static final Logger LOG = LoggerFactory.getLogger(MOD_ID);

    @SubscribeEvent
    static void serverStarted(ServerStartedEvent event) {
        String out = System.getProperty(OUT_PROPERTY);
        if (out == null || out.isEmpty()) {
            return;
        }
        Path path = Path.of(out);
        try {
            Files.createDirectories(path.toAbsolutePath().getParent());
            String json = new GsonBuilder().setPrettyPrinting().serializeNulls().disableHtmlEscaping().create()
                    .toJson(inventory(event.getServer()));
            Files.writeString(path, json + "\n", StandardCharsets.UTF_8);
            LOG.info("horizon_create_probe: inventory written to {}", path.toAbsolutePath());
        } catch (IOException e) {
            LOG.error("horizon_create_probe: could not write {}", path.toAbsolutePath(), e);
        }
    }

    static JsonObject inventory(MinecraftServer server) {
        JsonObject root = new JsonObject();
        root.addProperty("mod", NAMESPACE);
        root.addProperty("version", ModList.get().getModContainerById(NAMESPACE)
                .map(c -> c.getModInfo().getVersion().toString()).orElse("absent"));
        root.addProperty("minecraft", server.getServerVersion());
        root.add("registries", registries(server));
        root.add("tags", tags(server));
        root.add("blocks", blocks());
        return root;
    }

    /** Every registry, built-in and datapack, mapped to its entries in Create's namespace; empty ones are left out. */
    private static JsonObject registries(MinecraftServer server) {
        Map<String, List<String>> found = new TreeMap<>();
        server.registryAccess().registries().forEach(entry -> {
            List<String> ids = ids(entry.value());
            if (!ids.isEmpty()) {
                found.put(entry.key().location().toString(), ids);
            }
        });
        JsonObject out = new JsonObject();
        found.forEach((registry, ids) -> out.add(registry, array(ids)));
        return out;
    }

    /** Every registry mapped to the tags in Create's namespace it holds, as loaded from data; empty ones are left out. */
    private static JsonObject tags(MinecraftServer server) {
        Map<String, List<String>> found = new TreeMap<>();
        server.registryAccess().registries().forEach(entry -> {
            List<String> tags = new ArrayList<>();
            entry.value().getTagNames().forEach(tag -> {
                if (tag.location().getNamespace().equals(NAMESPACE)) {
                    tags.add(tag.location().toString());
                }
            });
            if (!tags.isEmpty()) {
                tags.sort(null);
                found.put(entry.key().location().toString(), tags);
            }
        });
        JsonObject out = new JsonObject();
        found.forEach((registry, tags) -> out.add(registry, array(tags)));
        return out;
    }

    private static List<String> ids(Registry<?> registry) {
        List<String> ids = new ArrayList<>();
        for (ResourceLocation id : registry.keySet()) {
            if (id.getNamespace().equals(NAMESPACE)) {
                ids.add(id.toString());
            }
        }
        ids.sort(null);
        return ids;
    }

    /**
     * Each of Create's blocks: its state properties with their values, its item, its block entity types, and of its
     * default state: {@code ignitedByLava}, {@code getPistonPushReaction} and NeoForge's fire odds
     * ({@code getFireSpreadSpeed}, the ignite odds, and {@code getFlammability}, the burn odds).
     */
    private static JsonObject blocks() {
        Map<String, JsonObject> found = new TreeMap<>();
        for (ResourceLocation id : BuiltInRegistries.BLOCK.keySet()) {
            if (!id.getNamespace().equals(NAMESPACE)) {
                continue;
            }
            Block block = BuiltInRegistries.BLOCK.get(id);
            JsonObject entry = new JsonObject();

            JsonObject properties = new JsonObject();
            Map<String, Property<?>> byName = new TreeMap<>();
            for (Property<?> property : block.getStateDefinition().getProperties()) {
                byName.put(property.getName(), property);
            }
            byName.forEach((name, property) -> properties.add(name, values(property)));
            entry.add("properties", properties);

            var item = block.asItem();
            entry.addProperty("item", item == Items.AIR ? null : BuiltInRegistries.ITEM.getKey(item).toString());

            List<String> types = new ArrayList<>();
            for (ResourceLocation typeId : BuiltInRegistries.BLOCK_ENTITY_TYPE.keySet()) {
                BlockEntityType<?> type = BuiltInRegistries.BLOCK_ENTITY_TYPE.get(typeId);
                if (block.getStateDefinition().getPossibleStates().stream().anyMatch(type::isValid)) {
                    types.add(typeId.toString());
                }
            }
            types.sort(null);
            entry.add("block_entities", array(types));

            BlockState state = block.defaultBlockState();
            entry.addProperty("ignited_by_lava", state.ignitedByLava());
            entry.addProperty("push_reaction", state.getPistonPushReaction().name());
            entry.addProperty("ignite_odds",
                    state.getFireSpreadSpeed(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, Direction.UP));
            entry.addProperty("burn_odds",
                    state.getFlammability(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, Direction.UP));
            found.put(id.toString(), entry);
        }
        JsonObject out = new JsonObject();
        found.forEach(out::add);
        return out;
    }

    private static <T extends Comparable<T>> JsonArray values(Property<T> property) {
        List<String> names = new ArrayList<>();
        for (T value : property.getPossibleValues()) {
            names.add(property.getName(value));
        }
        return array(names);
    }

    private static JsonArray array(List<String> values) {
        JsonArray array = new JsonArray();
        values.forEach(array::add);
        return array;
    }
}
