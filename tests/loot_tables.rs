//! The block loot tables use the form of Minecraft 26.3: a pool has `condition` (one object), not the older
//! `conditions` list. With the older list the game drops nothing when a converted block breaks.

use std::fs;

const BLOCKS: [(&str, &str); 4] = [
    ("lootr_chest", "minecraft:chest"),
    ("lootr_trapped_chest", "minecraft:trapped_chest"),
    ("lootr_barrel", "minecraft:barrel"),
    ("lootr_shulker", "minecraft:shulker_box"),
];

#[test]
fn each_block_drops_its_empty_vanilla_container_in_the_26_3_form() {
    for (block, item) in BLOCKS {
        let path = format!(
            "{}/data/lootr/loot_table/blocks/{block}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = fs::read_to_string(&path).expect("the loot table is there");
        assert!(
            !text.contains("\"conditions\""),
            "{block}: old `conditions` list"
        );
        assert!(
            !text.contains("\"functions\""),
            "{block}: old `functions` list"
        );
        assert!(
            text.contains("\"condition\": {") && text.contains("minecraft:survives_explosion"),
            "{block}: no `condition` object"
        );
        assert!(
            text.contains(&format!("\"name\": \"{item}\"")),
            "{block}: drops {item}"
        );
        assert!(
            text.contains(&format!("\"random_sequence\": \"lootr:blocks/{block}\"")),
            "{block}: random_sequence"
        );
    }
}
