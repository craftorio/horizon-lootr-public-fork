use mod_api as api;

use api::{
    Flow, Hand, Hooks, HostSide, HostTransaction, InteractionResult, MenuClickedEvent,
    MenuClosedEvent, PlayerRef, Registrar, RegistrationContext, RightClickBlockEvent, ServerHost,
    Text,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

mod commands;
mod container;
mod convert;
mod lifecycle;
mod look;
mod parts;
mod storage;

use lifecycle::Settings;

use container::{
    BARREL, CHEST, Container, SHULKER, TRAPPED_CHEST, active_data, convert, open, replacement,
};
use parts::{
    ComparatorPart, MenuSessions, Session, TimerPart, TrappedRedstone, close_menus_at,
    notify_trapped_change,
};

#[derive(Default)]
pub struct Lootr {
    menus: MenuSessions,
    pending: Mutex<HashMap<u128, (Container, i64)>>,
    settings: Arc<Mutex<Settings>>,
    recheck: convert::Recheck,
}

impl Lootr {
    pub fn close_container_menus(
        &self,
        host: &mut dyn ServerHost,
        container: Container,
        selected: Option<u128>,
    ) {
        close_menus_at(host, &self.menus, container.level, container.pos, selected);
    }

    fn open_for(&self, host: &mut dyn ServerHost, player: PlayerRef, container: Container) {
        let settings = *self.settings.lock().unwrap();
        match open(host, container, player.uuid(), settings) {
            Ok(Some((window, generation))) => {
                let previous = self.menus.lock().unwrap().insert(
                    player.uuid(),
                    Session {
                        window,
                        generation,
                        container,
                    },
                );
                if let Some(previous) = previous {
                    notify_trapped_change(host, previous.container.level, previous.container.pos);
                }
                notify_trapped_change(host, container.level, container.pos);
            }
            Ok(None) => {}
            Err(()) => {
                let _ = player.tell(
                    host,
                    Text::literal("This Lootr container could not be opened."),
                );
            }
        }
    }

    fn apply_config(&self, config: &api::ConfigFile, initial: bool) {
        if config.mod_id == "lootr"
            && config.kind == api::ConfigKind::Server
            && config.file == lifecycle::CONFIG_FILE
        {
            let parsed = Settings::parse(&config.text);
            if initial || parsed.is_some() {
                *self.settings.lock().unwrap() = parsed.unwrap_or_default();
            }
        }
    }
}

#[api::horizon_mod]
impl Hooks for Lootr {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let kind = registrar
            .block_entity_type("lootr:personal_loot")
            .blocks(&[CHEST, TRAPPED_CHEST, BARREL, SHULKER])
            .build();
        registrar
            .block_entity_part(
                &kind,
                TimerPart {
                    settings: Arc::clone(&self.settings),
                    menus: Arc::clone(&self.menus),
                },
            )
            .expect("registered Lootr timer part");
        let trapped = registrar.block_key(TRAPPED_CHEST);
        registrar.block_part(
            trapped,
            TrappedRedstone {
                menus: Arc::clone(&self.menus),
            },
        );
        for block in [CHEST, TRAPPED_CHEST, BARREL, SHULKER] {
            let key = registrar.block_key(block);
            // Personal inventories belong to players, not to the block entity.
            // Expose no shared slots to hoppers or other item capabilities.
            registrar.block_container(&key, api::ModContainer::default());
            registrar.block_part(
                key,
                ComparatorPart {
                    settings: Arc::clone(&self.settings),
                },
            );
        }
    }

    fn register_configs(&self, _: HostSide<'_>, event: &mut api::RegisterConfigsEvent<'_>) {
        event.configs.push(
            api::Config::new("lootr", api::ConfigKind::Server, lifecycle::DEFAULT_CONFIG)
                .file(lifecycle::CONFIG_FILE),
        );
    }
    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut api::RegisterCommandsEvent<'_>,
    ) {
        commands::register(event);
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut api::RunModCommandEvent<'_>,
    ) -> Flow {
        commands::run(self, host, event)
    }

    fn config_loading(&self, host: HostSide<'_>, event: &mut api::ConfigLoadingEvent<'_>) {
        if matches!(host, HostSide::Server(_)) {
            self.apply_config(event.config, true);
        }
    }

    fn config_reloading(&self, host: HostSide<'_>, event: &mut api::ConfigReloadingEvent<'_>) {
        if matches!(host, HostSide::Server(_)) {
            self.apply_config(event.config, false);
        }
    }

    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        let click = event.click;
        if click.hand != Hand::Main || *event.use_block == api::TriState::False {
            return Flow::Continue;
        }
        let Some(player) = host.player(click.player) else {
            return Flow::Continue;
        };
        if player.is_spectator(host) != Some(false)
            || player.is_secondary_use_active(host) != Some(false)
        {
            return Flow::Continue;
        }
        let Some(level) = player.level(host) else {
            return Flow::Continue;
        };
        let pos = click.pos;
        let Some(block) = level.block(host, pos) else {
            return Flow::Continue;
        };
        let block = block.id(host);
        let (entity, converted) = match block.as_str() {
            CHEST | TRAPPED_CHEST | BARREL | SHULKER => (host.block_entity(level, pos), false),
            _ => match replacement(&block) {
                Some(target) => (convert(host, level, pos, target), true),
                None => (None, false),
            },
        };
        let Some(entity) = entity else {
            return Flow::Continue;
        };
        let container = Container { entity, level, pos };
        *event.cancellation_result = InteractionResult::SuccessServer;
        let mut pending = self.pending.lock().unwrap();
        if converted {
            if let Some(tick) = level.game_time(host) {
                // Horizon's generic chest screen binds to the last clicked block if it still
                // looks like a chest. Broadcast the conversion before sending the open screen.
                pending.insert(click.player, (container, tick.saturating_add(2)));
            }
        } else if !pending
            .get(&click.player)
            .is_some_and(|(queued, _)| queued.entity == entity)
        {
            pending.remove(&click.player);
            drop(pending);
            self.open_for(host, player, container);
        }
        Flow::Cancel
    }

    fn level_tick_post(&self, host: HostSide<'_>, event: &mut api::LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        let level = event.level;
        let Some(tick) = level.game_time(host) else {
            return;
        };
        let due: Vec<_> = self
            .pending
            .lock()
            .unwrap()
            .extract_if(|_, (container, at)| container.level == level && *at <= tick)
            .map(|(player, (container, _))| (player, container))
            .collect();
        for (uuid, container) in due {
            if let Some(player) = host.player(uuid)
                && container.still_reachable(host, player)
            {
                self.open_for(host, player, container);
            }
        }
    }

    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        let session = self.menus.lock().unwrap().get(&event.uuid).copied();
        let Some(session) = session.filter(|session| session.window == event.window) else {
            return;
        };
        let Some(player) = host.player(event.uuid) else {
            return;
        };
        if !session.container.still_reachable(host, player) {
            host.close_menu(event.uuid);
            return;
        }
        let Some(menu) = host.menu(event.uuid, event.window) else {
            return;
        };
        let settings = *self.settings.lock().unwrap();
        let Ok(Some((mut data, false))) = active_data(host, session.container, settings, false)
        else {
            host.close_menu(event.uuid);
            return;
        };
        if session.generation != lifecycle::generation(&data) {
            host.close_menu(event.uuid);
            return;
        }
        let Ok(mut slots) = storage::read_inventory(host, &data, event.uuid) else {
            host.close_menu(event.uuid);
            return;
        };

        if let Ok(slot) = usize::try_from(event.slot)
            && slot < storage::SLOTS
            && matches!(event.mode, 0 | 1)
            && matches!(event.button, 0 | 1)
            && let Some(stack) = slots[slot].clone()
        {
            let amount = if event.mode == 0 && event.button == 1 {
                1
            } else {
                stack.count()
            };
            let split = stack.split(amount);
            let mut updated = slots.clone();
            updated[slot] = split.remainder;
            let result = host.transaction(|host, _| {
                storage::set_inventory(host, &mut data, event.uuid, &updated)?;
                storage::replace(host, session.container.entity, data)?;
                player
                    .give_stack(host, split.taken.ok_or(())?)
                    .map_err(|_| ())
            });
            if result.is_ok() {
                slots = updated;
            }
        }
        // Send the authoritative contents, including the carried stack and player inventory.
        // This corrects client-side predictions for clicks the loot screen does not handle.
        if menu.container_id(host) == Some(event.window) {
            let _ = host.menu_set_items(event.uuid, event.window, slots);
        }
    }

    fn menu_closed(&self, host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        let mut menus = self.menus.lock().unwrap();
        let closed = if menus
            .get(&event.uuid)
            .is_some_and(|entry| entry.window == event.window)
        {
            menus.remove(&event.uuid)
        } else {
            None
        };
        drop(menus);
        if let Some(closed) = closed {
            notify_trapped_change(host, closed.container.level, closed.container.pos);
        }
    }

    fn player_logged_out(
        &self,
        host: &mut dyn ServerHost,
        event: &mut api::PlayerLoggedOutEvent<'_>,
    ) {
        let closed = self.menus.lock().unwrap().remove(&event.player);
        self.pending.lock().unwrap().remove(&event.player);
        if let Some(closed) = closed {
            notify_trapped_change(host, closed.container.level, closed.container.pos);
        }
    }

    fn chunk_load(&self, host: &mut dyn ServerHost, event: &mut api::ChunkLoadEvent<'_>) {
        if let Some(level) = host.level(event.dimension) {
            convert::convert_chunk(host, level, event.chunk);
            self.recheck.add(event.dimension, event.chunk);
        }
    }

    fn chunk_unload(&self, _: &mut dyn ServerHost, event: &mut api::ChunkUnloadEvent<'_>) {
        self.recheck.forget(event.dimension, event.chunk);
    }

    fn level_tick_pre(&self, host: HostSide<'_>, event: &mut api::LevelTickPreEvent) {
        if let HostSide::Server(host) = host {
            convert::recheck(host, event.level, &self.recheck);
        }
    }

    fn level_unload(&self, _: &mut dyn ServerHost, event: &mut api::LevelUnloadEvent<'_>) {
        self.recheck.take(event.dimension);
        self.menus
            .lock()
            .unwrap()
            .retain(|_, entry| entry.container.level.dimension_id() != event.dimension);
        self.pending
            .lock()
            .unwrap()
            .retain(|_, (container, _)| container.level.dimension_id() != event.dimension);
    }
}
