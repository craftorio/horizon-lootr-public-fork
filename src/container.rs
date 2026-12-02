//! A Lootr container: which vanilla blocks it replaces, the conversion, and opening a player's personal loot.

use crate::api;
use crate::lifecycle::{self, Settings, Visit};
use crate::storage;
use api::{
    BlockEntityRef, BlockUpdateFlags, ItemStack, LevelRef, MenuReplace, PlayerRef, ServerHost, Tag,
    Text,
};

pub const CHEST: &str = "lootr:lootr_chest";
pub const TRAPPED_CHEST: &str = "lootr:lootr_trapped_chest";
pub const BARREL: &str = "lootr:lootr_barrel";
pub const SHULKER: &str = "lootr:lootr_shulker";

pub fn replacement(block: &str) -> Option<&'static str> {
    match block {
        "minecraft:chest" => Some(CHEST),
        "minecraft:trapped_chest" => Some(TRAPPED_CHEST),
        "minecraft:barrel" => Some(BARREL),
        name if name == "minecraft:shulker_box"
            || name
                .strip_prefix("minecraft:")
                .is_some_and(|id| id.ends_with("_shulker_box")) =>
        {
            Some(SHULKER)
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct Container {
    pub entity: BlockEntityRef,
    pub level: LevelRef,
    pub pos: [i32; 3],
}

impl Container {
    pub fn still_reachable(self, host: &dyn ServerHost, player: PlayerRef) -> bool {
        player.level(host) == Some(self.level)
            && player.is_spectator(host) == Some(false)
            && host.block_entity(self.level, self.pos) == Some(self.entity)
            && player.entity().position(host).is_some_and(|position| {
                position
                    .into_iter()
                    .zip(center(self.pos))
                    .map(|(player, container)| (player - container).powi(2))
                    .sum::<f64>()
                    <= 64.0
            })
    }
}

pub fn center(pos: [i32; 3]) -> [f64; 3] {
    pos.map(|coordinate| f64::from(coordinate) + 0.5)
}

pub fn convert(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    target: &str,
) -> Option<BlockEntityRef> {
    let original = host.block_entity(level, pos)?;
    let data = original.data(host)?;
    let table = storage::table(&data, "LootTable")?;
    let seed = match data.get(&"LootTableSeed".into()) {
        Some(Tag::Long(seed)) => Some(*seed),
        _ => None,
    };
    if data.contains_key(&"lock".into())
        || data.contains_key(&"Lock".into())
        || matches!(data.get(&"Items".into()), Some(Tag::List(items)) if !items.is_empty())
    {
        return None;
    }
    let facing = level.block_property(host, pos, "facing")?;
    let previous_state = level.block_state(host, pos)?;
    // Lootr turns each eligible half into a single chest. Neighbor shape updates
    // separate the other half without replacing its pending table or inventory.
    let waterlogged = if matches!(target, CHEST | TRAPPED_CHEST) {
        format!(
            ",type=single,waterlogged={}",
            level.block_property(host, pos, "waterlogged")?
        )
    } else {
        String::new()
    };
    let next_state = host.block_state_id(&format!("{target}[facing={facing}{waterlogged}]"))?;
    let title = original.name(host);
    let flags = BlockUpdateFlags::CLIENTS
        | BlockUpdateFlags::NEIGHBORS
        | BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS;
    if !level.set_block(host, pos, next_state, flags).ok()? {
        return None;
    }
    let installed = host.block_entity(level, pos).filter(|entity| {
        storage::initialize(host, *entity, &table, seed, title.as_deref()).is_ok()
    });
    if installed.is_none()
        && level.set_block(host, pos, previous_state, flags).ok() == Some(true)
        && let Some(restored) = host.block_entity(level, pos)
    {
        let _ = restored.replace_data(host, data);
    }
    installed
}

pub fn active_data(
    host: &mut dyn ServerHost,
    container: Container,
    settings: Settings,
    opening: bool,
) -> Result<Option<(api::Compound, bool)>, ()> {
    let mut data = container.entity.data(host).ok_or(())?;
    let now = container.level.game_time(host).ok_or(())?;
    match settings.visit(&mut data, now, opening) {
        Visit::Decayed => container
            .level
            .remove_block(host, container.pos, false)
            .then_some(None)
            .ok_or(()),
        Visit::Changed if !opening => {
            storage::replace(host, container.entity, data)?;
            Ok(None)
        }
        visit => Ok(Some((data, matches!(visit, Visit::Changed)))),
    }
}

pub fn open(
    host: &mut dyn ServerHost,
    container: Container,
    player: u128,
    settings: Settings,
) -> Result<Option<(i32, i64)>, ()> {
    let Some((mut data, changed)) = active_data(host, container, settings, true)? else {
        return Ok(None);
    };
    let table = storage::table(&data, storage::TABLE).ok_or(())?;
    let claimed = storage::has_inventory(&data, player);
    let slots = if claimed {
        storage::read_inventory(host, &data, player)?
    } else {
        let stacks = container
            .level
            .roll_loot(host, &table, center(container.pos), None, None)
            .map_err(|_| ())?
            .ok_or(())?;
        let mut slots: Vec<Option<ItemStack>> =
            stacks.into_iter().take(storage::SLOTS).map(Some).collect();
        slots.resize_with(storage::SLOTS, || None);
        storage::set_inventory(host, &mut data, player, &slots)?;
        slots
    };
    let title = match data.get(&storage::TITLE.into()) {
        Some(Tag::String(title)) => title.to_string_lossy(),
        _ => "Personal Loot".into(),
    };
    let generation = lifecycle::generation(&data);
    if changed || !claimed {
        storage::replace(host, container.entity, data)?;
    }
    host.open_menu(
        player,
        3,
        Text::literal(title),
        slots,
        MenuReplace::CloseFirst,
    )
    .map(|window| window.map(|id| (id, generation)))
    .map_err(|_| ())
}
