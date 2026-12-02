//! Conversion when a chunk loads, as Java Lootr's `BlockEntityTicker` does: the loot containers of a chunk become
//! Lootr containers before anyone opens them, and before a hopper can empty them.
//!
//! Horizon runs `chunk_load` in the level's tick before the block entities of the new chunk tick (a level's tick is
//! `level_tick_pre`, then the chunk streaming with `chunk_load`, then the block entities). So the conversion runs in
//! `chunk_load` itself: one hopper tick later the chest has already unpacked its loot. The chunk is then looked at once
//! more on the next tick of its level, for a container that another mod put there in its own `chunk_load`.

use crate::api;
use crate::container::{convert, replacement};
use api::{LevelRef, ServerHost};
use std::collections::HashSet;
use std::sync::Mutex;

/// The block entity types of the containers that Lootr replaces (every shulker box colour has the one type).
const CONTAINER_TYPES: [&str; 4] = [
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:barrel",
    "minecraft:shulker_box",
];

/// The lowest and highest block of any level: a box over the whole height of a chunk. The host limits a box to the
/// level's height.
const MIN_Y: i32 = -2048;
const MAX_Y: i32 = 2048;

/// Whether a block entity of type `id` may be a loot container that Lootr replaces.
pub fn is_container_type(id: &str) -> bool {
    CONTAINER_TYPES.contains(&id)
}

/// The box of chunk `[x, z]` over the full height: the minimum, and the maximum (not included).
pub fn chunk_box([x, z]: [i32; 2]) -> ([i32; 3], [i32; 3]) {
    let (x, z) = (x.saturating_mul(16), z.saturating_mul(16));
    (
        [x, MIN_Y, z],
        [x.saturating_add(16), MAX_Y, z.saturating_add(16)],
    )
}

/// Converts the eligible loot containers of loaded chunk `chunk` of `level`: those with a loot table, no items and no
/// lock (`container::convert`). Containers that players placed have no loot table, and those that unpacked their
/// loot have none any more: they stay vanilla. Returns the number converted.
pub fn convert_chunk(host: &mut dyn ServerHost, level: LevelRef, chunk: [i32; 2]) -> usize {
    let (min, max) = chunk_box(chunk);
    let Some(found) = level.block_entities(host, min, max) else {
        return 0;
    };
    let mut converted = 0;
    for entity in found.into_iter().filter(|at| is_container_type(&at.id)) {
        let Some(block) = level.block(host, entity.pos) else {
            continue;
        };
        let Some(target) = replacement(&block.id(host)) else {
            continue;
        };
        if convert(host, level, entity.pos, target).is_some() {
            converted += 1;
        }
    }
    converted
}

/// The chunks that loaded in this tick, by dimension, to look at again on the next tick of their level.
#[derive(Default)]
pub struct Recheck {
    chunks: Mutex<HashSet<(String, [i32; 2])>>,
}

impl Recheck {
    pub fn add(&self, dimension: &str, chunk: [i32; 2]) {
        self.chunks
            .lock()
            .unwrap()
            .insert((dimension.to_owned(), chunk));
    }

    /// Takes the chunks queued for `dimension`.
    pub fn take(&self, dimension: &str) -> Vec<[i32; 2]> {
        let mut chunks = self.chunks.lock().unwrap();
        let taken: Vec<_> = chunks
            .iter()
            .filter(|(queued, _)| queued == dimension)
            .map(|(_, chunk)| *chunk)
            .collect();
        chunks.retain(|(queued, _)| queued != dimension);
        taken
    }

    pub fn forget(&self, dimension: &str, chunk: [i32; 2]) {
        self.chunks
            .lock()
            .unwrap()
            .remove(&(dimension.to_owned(), chunk));
    }
}

/// The next tick of `level`: converts the containers of the chunks that loaded in the last tick and are still loaded.
pub fn recheck(host: &mut dyn ServerHost, level: LevelRef, queue: &Recheck) {
    for chunk in queue.take(level.dimension_id()) {
        let loaded = level
            .chunk_ref(host, chunk)
            .is_some_and(|handle| handle.loaded(host));
        if loaded {
            convert_chunk(host, level, chunk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_four_container_types_are_looked_at() {
        assert!(is_container_type("minecraft:chest"));
        assert!(is_container_type("minecraft:trapped_chest"));
        assert!(is_container_type("minecraft:barrel"));
        assert!(is_container_type("minecraft:shulker_box"));
        assert!(!is_container_type("minecraft:hopper"));
        assert!(!is_container_type("minecraft:dispenser"));
        assert!(!is_container_type("lootr:personal_loot"));
    }

    #[test]
    fn a_chunk_box_covers_its_sixteen_columns_and_the_full_height() {
        assert_eq!(chunk_box([0, 0]), ([0, MIN_Y, 0], [16, MAX_Y, 16]));
        assert_eq!(chunk_box([-1, 2]), ([-16, MIN_Y, 32], [0, MAX_Y, 48]));
    }

    #[test]
    fn a_queued_chunk_is_taken_once_and_only_for_its_dimension() {
        let queue = Recheck::default();
        queue.add("minecraft:overworld", [1, 2]);
        queue.add("minecraft:overworld", [1, 2]);
        queue.add("minecraft:the_nether", [3, 4]);
        queue.add("minecraft:overworld", [5, 6]);
        queue.forget("minecraft:overworld", [5, 6]);
        assert_eq!(queue.take("minecraft:overworld"), vec![[1, 2]]);
        assert!(queue.take("minecraft:overworld").is_empty());
        assert_eq!(queue.take("minecraft:the_nether"), vec![[3, 4]]);
    }
}
