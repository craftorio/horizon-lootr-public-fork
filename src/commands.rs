//! The operator commands: `/lootr status|reset-all|reset-player|decay <pos>`.

use crate::api;
use crate::container::{BARREL, CHEST, Container, SHULKER, TRAPPED_CHEST};
use crate::{Lootr, lifecycle, storage};
use api::{Flow, ServerHost, Text};

pub fn register(event: &mut api::RegisterCommandsEvent<'_>) {
    event.commands.extend([
        api::Command::op("lootr status <pos:block_pos>", 2),
        api::Command::op("lootr reset-all <pos:block_pos>", 2),
        api::Command::op("lootr reset-player <pos:block_pos> <player:player>", 2),
        api::Command::op("lootr decay <pos:block_pos>", 2),
    ]);
}

pub fn run(
    lootr: &Lootr,
    host: &mut dyn ServerHost,
    event: &mut api::RunModCommandEvent<'_>,
) -> Flow {
    let [root, action] = &event.command.literals[..] else {
        return Flow::Continue;
    };
    if root != "lootr" {
        return Flow::Continue;
    }
    let respond = |host: &mut dyn ServerHost, message: String| {
        let _ = host.commands().feedback(Text::literal(message));
    };
    if event.source.permission().level() < 2 {
        respond(host, "Lootr commands require operator level 2.".into());
        return Flow::Cancel;
    }
    let Some(api::CommandArgumentValue::BlockPos(pos)) = event.command.argument("pos") else {
        respond(host, "A block position is required.".into());
        return Flow::Cancel;
    };
    let dimension = host.dimension().to_owned();
    let Some(level) = host.level(&dimension) else {
        respond(host, "The command dimension is not loaded.".into());
        return Flow::Cancel;
    };
    if level.dimension() != event.command.dimension {
        respond(host, "The command dimension is unavailable.".into());
        return Flow::Cancel;
    }
    let Some(block) = level.block(host, *pos) else {
        respond(host, "The target block is not loaded.".into());
        return Flow::Cancel;
    };
    if !matches!(
        block.id(host).as_str(),
        CHEST | TRAPPED_CHEST | BARREL | SHULKER
    ) {
        respond(
            host,
            "The target is not a converted Lootr container.".into(),
        );
        return Flow::Cancel;
    }
    let Some(entity) = host.block_entity(level, *pos) else {
        respond(host, "The Lootr block entity is unavailable.".into());
        return Flow::Cancel;
    };
    let Some(mut data) = entity.data(host) else {
        respond(host, "The Lootr data could not be read.".into());
        return Flow::Cancel;
    };
    let container = Container {
        entity,
        level,
        pos: *pos,
    };
    let location = format!("{dimension} {} {} {}", pos[0], pos[1], pos[2]);
    match action.as_str() {
        "status" => {
            let (refresh, decay) = lifecycle::deadlines(&data);
            respond(
                host,
                format!(
                    "Lootr {location}: {} claims, refresh at {}, decay at {}.",
                    storage::claimed_players(&data),
                    refresh.map_or("disabled".into(), |tick| tick.to_string()),
                    decay.map_or("disabled".into(), |tick| tick.to_string())
                ),
            );
        }
        "reset-all" => {
            storage::clear_inventories(&mut data);
            lifecycle::advance_generation(&mut data);
            if storage::replace(host, entity, data).is_ok() {
                lootr.close_container_menus(host, container, None);
                respond(host, format!("Reset all personal loot at {location}."));
            } else {
                respond(host, "The Lootr reset could not be saved.".into());
            }
        }
        "reset-player" => {
            let Some(api::CommandArgumentValue::Player(player)) = event.command.argument("player")
            else {
                respond(host, "An online player is required.".into());
                return Flow::Cancel;
            };
            let uuid = player.uuid();
            if !storage::remove_inventory(&mut data, uuid) {
                respond(host, "That player has not claimed this container.".into());
            } else if storage::replace(host, entity, data).is_ok() {
                lootr.close_container_menus(host, container, Some(uuid));
                respond(
                    host,
                    format!("Reset that player's personal loot at {location}."),
                );
            } else {
                respond(host, "The Lootr reset could not be saved.".into());
            }
        }
        "decay" => {
            if level.remove_block(host, *pos, false) {
                lootr.close_container_menus(host, container, None);
                respond(host, format!("Removed Lootr container at {location}."));
            } else {
                respond(host, "The Lootr container could not be removed.".into());
            }
        }
        _ => return Flow::Continue,
    }
    Flow::Cancel
}

#[cfg(test)]
mod command_tests {
    use super::*;
    use api::Hooks;
    use api::testing::FakeHost;

    #[test]
    fn operator_commands_are_registered_at_level_two() {
        let mut host = FakeHost::new();
        let mut commands = Vec::new();
        crate::Lootr::default().register_commands(
            &mut host,
            &mut api::RegisterCommandsEvent {
                commands: &mut commands,
            },
        );
        assert_eq!(commands.len(), 4);
        assert!(commands.iter().all(|command| command.level == 2));
        assert!(
            commands.iter().any(
                |command| command.usage == "lootr reset-player <pos:block_pos> <player:player>"
            )
        );
    }
}
