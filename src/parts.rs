//! The block and block-entity parts of the Lootr containers: trapped-chest power, comparators, refresh and decay
//! timers, and the menus that players have open.

use crate::Container;
use crate::TRAPPED_CHEST;
use crate::api;
use crate::lifecycle::{Settings, Visit};
use api::{LevelRef, ServerHost};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub struct Session {
    pub window: i32,
    pub generation: i64,
    pub container: Container,
}

pub type MenuSessions = Arc<Mutex<HashMap<u128, Session>>>;

fn opener_count(sessions: &MenuSessions, dimension: &str, pos: [i32; 3]) -> i32 {
    sessions
        .lock()
        .unwrap()
        .values()
        .filter(|session| {
            session.container.level.dimension_id() == dimension && session.container.pos == pos
        })
        .count()
        .min(15) as i32
}

pub fn notify_trapped_change(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if level
        .block(host, pos)
        .is_none_or(|block| block.id(host) != TRAPPED_CHEST)
    {
        return;
    }
    if let Some(state) = level.block_state(host, pos) {
        let _ = level.update_neighbors(host, pos, state, api::NeighbourUpdate::Neighbours);
        if let Some(y) = pos[1].checked_sub(1) {
            let _ = level.update_neighbors(
                host,
                [pos[0], y, pos[2]],
                state,
                api::NeighbourUpdate::Neighbours,
            );
        }
    }
}

pub struct TrappedRedstone {
    pub menus: MenuSessions,
}

#[api::horizon_part]
impl api::BlockPart for TrappedRedstone {
    fn is_signal_source(&self, _: &dyn api::LevelHost, event: &mut api::IsSignalSourceEvent) {
        event.source = true;
    }

    fn block_signal(&self, _: &dyn api::LevelHost, event: &mut api::BlockSignalEvent) {
        let count = opener_count(
            &self.menus,
            event.dimension.key().id(),
            [event.pos.x, event.pos.y, event.pos.z],
        );
        event.signal = if !event.direct || event.face == api::Direction::Up {
            count
        } else {
            0
        };
    }
}

pub struct ComparatorPart {
    pub settings: Arc<Mutex<Settings>>,
}

#[api::horizon_part]
impl api::BlockPart for ComparatorPart {
    fn has_analog_output(&self, _: &dyn api::LevelHost, event: &mut api::HasAnalogOutputEvent) {
        event.output = true;
    }

    fn analog_output(&self, _: &dyn api::LevelHost, event: &mut api::AnalogOutputEvent) {
        event.output = i32::from(self.settings.lock().unwrap().power_comparators());
    }
}

pub fn close_menus_at(
    host: &mut dyn ServerHost,
    sessions: &MenuSessions,
    level: LevelRef,
    pos: [i32; 3],
    selected: Option<u128>,
) {
    let mut menus = sessions.lock().unwrap();
    let players: Vec<_> = menus
        .iter()
        .filter(|(uuid, session)| {
            selected.is_none_or(|player| player == **uuid)
                && session.container.level == level
                && session.container.pos == pos
        })
        .map(|(uuid, _)| *uuid)
        .collect();
    for player in &players {
        menus.remove(player);
    }
    drop(menus);
    for player in players {
        host.close_menu(player);
    }
    notify_trapped_change(host, level, pos);
}

pub struct TimerPart {
    pub settings: Arc<Mutex<Settings>>,
    pub menus: MenuSessions,
}

#[api::horizon_part]
impl api::BlockPart for TimerPart {}

#[api::horizon_part]
impl api::BlockEntityPart for TimerPart {
    /// Clients get who has looted the container (`look::OPENERS`), for its look.
    fn block_entity_update_tag(
        &self,
        event: &mut api::BlockEntityUpdateTagEvent<'_>,
    ) -> Option<api::Compound> {
        Some(crate::look::update_tag(&event.entity.nbt))
    }

    fn block_entity_submit(
        &self,
        host: &dyn api::ClientHost,
        event: &mut api::BlockEntitySubmitEvent<'_>,
    ) {
        crate::look::draw(host, event);
    }

    fn block_entity_ticks(&self, _: &dyn api::Host, event: &mut api::BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(
        &self,
        host: &mut dyn ServerHost,
        event: &mut api::BlockEntityTickEvent<'_>,
    ) {
        let Some(level) = host.level(host.dimension()) else {
            *event.reply = api::BlockEntityTickReply::Unchanged;
            return;
        };
        let Some(now) = level.game_time(host) else {
            *event.reply = api::BlockEntityTickReply::Unchanged;
            return;
        };
        let settings = *self.settings.lock().unwrap();
        match settings.visit(&mut event.entity.nbt, now, false) {
            Visit::Ready => *event.reply = api::BlockEntityTickReply::Unchanged,
            Visit::Changed => close_menus_at(host, &self.menus, level, event.pos, None),
            Visit::Decayed => {
                if level.remove_block(host, event.pos, false) {
                    close_menus_at(host, &self.menus, level, event.pos, None);
                }
                *event.reply = api::BlockEntityTickReply::Unchanged;
            }
        }
    }
}
