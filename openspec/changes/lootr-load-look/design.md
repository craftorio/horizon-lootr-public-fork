# Design

## D1. Convert in `chunk_load`, and once more on the next level tick

Java Lootr queues each container block entity as it is made or loaded (`MixinLevelChunk`,
`BlockEntityTicker.addEntity`) and converts the queue in the server tick, when the chunk and the chunks around it are
fully loaded (`BlockEntityTicker.onServerLevelTick`, `isValidEntityFull`).

Horizon has `chunk_load` (with `new` for a generated chunk) and `level_block_entities` (the block entities in a box of
loaded chunks, with their type ids). Horizon runs a level's tick as `level_tick_pre`, then `update_world` (where
`chunk_load` runs), then the level's own tick with the block entities, hoppers included
(`horizon-client/src/game/world/levels.rs`, the level loop). So a conversion on the next tick comes after one hopper
tick, and one hopper tick unpacks the whole chest. That is why the mod converts in `chunk_load` itself, and does not
wait for the chunks around it.

- `chunk_load`: list the block entities of the chunk (the full height); for each `minecraft:chest`,
  `minecraft:trapped_chest`, `minecraft:barrel` and `minecraft:shulker_box`, convert as a click does (`convert`): a
  loot table, no items, no lock, a replacement block. Then queue the chunk.
- `level_tick_pre`: for each queued chunk of that level that is still loaded, do the same again. This finds a
  container that another mod's `chunk_load` placed after Lootr's listener ran.
- Player-placed containers have no loot table, and containers that already unpacked their loot have none either:
  both stay vanilla.
- The conversion keeps the loot table and the seed (`LootTableSeed` as `lootr_seed`).

Not done: the waiting for the chunks around (Java's 5×5). The conversion changes one block and its block entity in
the chunk that loads. A neighbour update into a chunk that is not loaded does nothing.

## D2. The look: the mod's block-entity drawing

Java Lootr draws its chest, trapped chest and shulker with block-entity renderers (`LootrChestBlockRenderer`,
`LootrShulkerBlockRenderer`) and its barrel with block models; each has an "opened" texture for a player who looted
it. Its textures are "All Rights Reserved", so we do not copy them.

The port draws in `block_entity_submit` of its block-entity part (as `horizon-ironchest` draws its chests):

- chest and trapped chest: the vanilla model `minecraft:chest#main` with the vanilla chest texture, tinted gold;
  the latch (`lock`) in gold. Looted: tinted silver, the latch in iron.
- shulker: the vanilla model `minecraft:shulker_box#main` with the yellow shulker texture, tinted gold, turned to
  its facing as vanilla's `ShulkerBoxRenderer` does. Looted: the light grey texture.
- barrel: a cube with the vanilla barrel textures, tinted gold, turned to its facing. Looted: tinted silver.
- The block models keep only a particle texture.
- The client knows who looted a container from its update tag: `lootr_openers`, the players with a personal
  inventory (only their ids, not the items).
- The vanilla textures are added to the block atlas (`assets/minecraft/atlases/blocks.json`), from the player's own
  game files.
- Items: models in the chest, barrel and shulker shapes, with a constant gold tint.

## D3. Jade

`horizon-jade` `src/icon.rs`: an item counts as an icon only when its item model file is there
(`assets/<ns>/items/<path>.json`, through `resource`). The order: the block's item; the plant names (as now); the
block that a mod block replaces: the path without its first word (`lootr_chest` gives `minecraft:chest`), and with
`_box` (`shulker` gives `shulker_box`); else no icon.

## The game test (2026-12-02)

Screenshots: `horizon-work/screenshots/56-lootr2/`. A dedicated server with two players (Alice, Bob), a fresh world.

- A desert temple 3,400 blocks from spawn, in chunks that loaded for the first time: its 4 chests were Lootr chests
  before anyone opened them. A monster room found under fresh chunks: its chest was a Lootr chest.
- A hopper placed under a converted temple chest stayed empty.
- A chest, trapped chest, barrel and shulker box set with a loot table in a loaded chunk stayed vanilla (as planned:
  the conversion runs on chunk load). After the players went away and back, all four were Lootr containers, the hopper
  under the chest (unlocked after the reload) stayed empty, and two chests without a loot table (one with a stone)
  stayed vanilla.
- The look: gold for both players; silver with an iron latch for Alice after she looted, gold for Bob. Jade shows each
  block's item. Each player got their own loot (2 claims). After a restart the claims and the looks stayed.
- Found in the test: the block-entity draw finds a vanilla sprite as `entity/chest/normal`, not as
  `minecraft:entity/chest/normal` (that draws nothing).
- Not tested directly: a hopper that is active in the very tick its chunk loads under an unconverted chest. The
  order of a level's tick (above) says the conversion comes first.
