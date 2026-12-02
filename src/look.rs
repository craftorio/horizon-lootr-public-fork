//! How a Lootr chest, trapped chest and shulker look on a client. Java Lootr draws them with block-entity renderers
//! and its own textures, gold, and with "opened" textures for a player who has looted the container. Its textures are
//! "All Rights Reserved", so the port draws the vanilla models with the player's own vanilla textures: gold when this
//! player has not looted the container, silver when they have. The barrel is a block model (`assets/`).
//!
//! The client learns who has looted a container from its update tag (`OPENERS`): the players' ids, not their items.

use crate::api;
use crate::container::{CHEST, SHULKER, TRAPPED_CHEST};
use crate::storage;
use api::{BlockEntitySubmitEvent, ClientHost, Compound, ModelPart, Tag};
use std::sync::{Arc, Mutex};

/// The players who have a personal inventory in the container, as `lootr_player_` ids (32 hex digits).
pub const OPENERS: &str = "lootr_openers";

const CHEST_LAYER: &str = "minecraft:chest#main";
const SHULKER_LAYER: &str = "minecraft:shulker_box#main";

/// What the client gets of a container: who has looted it.
pub fn update_tag(data: &Compound) -> Compound {
    let openers = storage::openers(data)
        .into_iter()
        .map(|id| Tag::String(id.as_str().into()))
        .collect();
    let mut tag = Compound::new();
    tag.insert(OPENERS.into(), Tag::List(openers));
    tag
}

/// Whether player `uuid` is among the openers of update tag `nbt`.
pub fn looted_by(nbt: &Compound, uuid: u128) -> bool {
    let id = format!("{uuid:032x}");
    matches!(nbt.get(&OPENERS.into()), Some(Tag::List(openers))
        if openers.iter().any(|tag| matches!(tag, Tag::String(text) if text.to_string_lossy() == id)))
}

/// The sprites and tints of one look: the body, and the latch of a chest. A vanilla sprite is named without its
/// `minecraft:` namespace: the draw finds `entity/chest/normal`, not `minecraft:entity/chest/normal`.
#[derive(Debug, PartialEq)]
struct Look {
    body: &'static str,
    tint: u32,
    latch: &'static str,
}

const GOLD: u32 = 0xFF_D8_6A;
const SILVER: u32 = 0xB8_C4_D0;

/// The look of block `block`; `looted` when this player has looted it. None for a block that is not drawn here.
fn look(block: &str, looted: bool) -> Option<Look> {
    let (body, tint, latch) = match (block, looted) {
        (CHEST, false) => ("entity/chest/normal", GOLD, "block/gold_block"),
        (CHEST, true) => ("entity/chest/normal", SILVER, "block/iron_block"),
        (TRAPPED_CHEST, false) => ("entity/chest/trapped", GOLD, "block/gold_block"),
        (TRAPPED_CHEST, true) => ("entity/chest/trapped", SILVER, "block/iron_block"),
        (SHULKER, false) => ("entity/shulker/shulker_yellow", 0xFF_FF_FF, ""),
        (SHULKER, true) => ("entity/shulker/shulker_light_gray", 0xFF_FF_FF, ""),
        _ => return None,
    };
    Some(Look { body, tint, latch })
}

static CHEST_MODEL: Mutex<Option<Arc<ModelPart>>> = Mutex::new(None);
static SHULKER_MODEL: Mutex<Option<Arc<ModelPart>>> = Mutex::new(None);

fn baked(
    host: &dyn ClientHost,
    cache: &Mutex<Option<Arc<ModelPart>>>,
    layer: &str,
) -> Option<Arc<ModelPart>> {
    let mut model = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if model.is_none() {
        *model = host.bake_layer(layer).map(Arc::new);
    }
    model.clone()
}

/// The value of property `name` in a block state text (`lootr:lootr_chest[facing=north,type=single]`).
fn property<'a>(state: &'a str, name: &str) -> Option<&'a str> {
    let inside = state.split_once('[')?.1.strip_suffix(']')?;
    inside
        .split(',')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

/// The turn of a chest about y for its facing, as vanilla's `ChestRenderer` (south: none).
fn chest_turn(facing: &str) -> f32 {
    match facing {
        "west" => -90.0,
        "north" => -180.0,
        "east" => -270.0,
        _ => 0.0,
    }
}

/// The turns of a shulker box for its facing, as vanilla's `Direction.getRotation`: about x, then about z, in degrees.
fn shulker_turns(facing: &str) -> (f32, f32) {
    match facing {
        "down" => (180.0, 0.0),
        "north" => (90.0, 180.0),
        "south" => (90.0, 0.0),
        "west" => (90.0, 90.0),
        "east" => (90.0, -90.0),
        _ => (0.0, 0.0),
    }
}

/// Draws the container at the event's place in its look for the local player.
pub fn draw(host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
    let looted = host
        .local_player()
        .is_some_and(|player| looted_by(&event.entity.nbt, player.uuid()));
    let Some(look) = look(event.block, looted) else {
        return;
    };
    let state = host.block_state_string(event.state).unwrap_or_default();
    let draw = &mut *event.draw;
    if event.block == SHULKER {
        let Some(model) = baked(host, &SHULKER_MODEL, SHULKER_LAYER) else {
            return;
        };
        let (x, z) = shulker_turns(property(&state, "facing").unwrap_or("up"));
        draw.push();
        draw.translate([0.5, 0.5, 0.5]);
        draw.scale([0.9995, 0.9995, 0.9995]);
        draw.rotate_about([1.0, 0.0, 0.0], x, [0.0; 3]);
        draw.rotate_about([0.0, 0.0, 1.0], z, [0.0; 3]);
        draw.scale([1.0, -1.0, -1.0]);
        draw.translate([0.0, -1.0, 0.0]);
        draw.model_part(&model, look.body, look.tint);
        draw.pop();
    } else {
        let Some(model) = baked(host, &CHEST_MODEL, CHEST_LAYER) else {
            return;
        };
        let turn = chest_turn(property(&state, "facing").unwrap_or("north"));
        let (mut body, mut latch) = ((*model).clone(), (*model).clone());
        if let Some(lock) = body.get_child_mut("lock") {
            lock.visible = false;
        }
        for name in ["bottom", "lid"] {
            if let Some(part) = latch.get_child_mut(name) {
                part.visible = false;
            }
        }
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], turn, [0.5, 0.0, 0.5]);
        draw.model_part(&body, look.body, look.tint);
        draw.model_part(&latch, look.latch, 0xFF_FF_FF);
        draw.pop();
    }
    draw.keep();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_learns_only_who_looted() {
        let mut data = Compound::new();
        data.insert(
            "lootr_player_000000000000000000000000000000ab".into(),
            Tag::Compound(Compound::new()),
        );
        data.insert(
            storage::TABLE.into(),
            Tag::String("minecraft:chests/simple_dungeon".into()),
        );
        let tag = update_tag(&data);
        assert_eq!(tag.len(), 1);
        assert!(looted_by(&tag, 0xab));
        assert!(!looted_by(&tag, 0xac));
        assert!(!looted_by(&Compound::new(), 0xab));
    }

    #[test]
    fn a_looted_container_is_silver() {
        assert_eq!(look(CHEST, false).unwrap().tint, GOLD);
        assert_eq!(look(CHEST, true).unwrap().tint, SILVER);
        assert!(
            look(TRAPPED_CHEST, false)
                .unwrap()
                .body
                .ends_with("/trapped")
        );
        assert!(look(SHULKER, true).unwrap().body.ends_with("light_gray"));
        assert_eq!(look(crate::container::BARREL, false), None);
    }

    #[test]
    fn facing_comes_from_the_state_text() {
        let state = "lootr:lootr_chest[facing=east,type=single,waterlogged=false]";
        assert_eq!(property(state, "facing"), Some("east"));
        assert_eq!(property(state, "type"), Some("single"));
        assert_eq!(property("lootr:lootr_chest", "facing"), None);
        assert_eq!(chest_turn("south"), 0.0);
        assert_eq!(shulker_turns("up"), (0.0, 0.0));
    }
}
