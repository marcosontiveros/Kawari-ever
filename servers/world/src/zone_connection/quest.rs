//! Quests!

use crate::{
    Event, ItemInfoQuery, ZoneConnection,
    common::adjust_quest_id,
    event::{EventHandler, dispatch_event},
    hunting_log::{
        HuntingLogData, HuntingLogUpdate, is_unlocked, rank_complete_flags, rank_kill_counts,
        record_kill,
    },
    inventory::{CrystalKind, Item, Storage},
    lua::LuaPlayer,
    zone_connection::PersistentQuest,
};
use kawari::{
    common::{
        ERR_INVENTORY_ADD_FAILED, HandlerId, HandlerType, ObjectId, ObjectTypeId, ObjectTypeKind,
    },
    constants::COMPLETED_QUEST_BITMASK_SIZE,
    ipc::zone::{
        ActiveQuest, EventType, QuestActiveList, QuestTracker, ServerZoneIpcData,
        ServerZoneIpcSegment, TrackedQuest,
    },
};

impl ZoneConnection {
    pub async fn send_active_quests(&mut self) {
        let mut quests = Vec::new();
        for quest in &self.player_data.quest.active.0 {
            quests.push(ActiveQuest {
                id: quest.id,
                sequence: quest.sequence,
                accept_classjob: quest.accept_classjob,
                variables: quest.variables,
                ..Default::default()
            });
        }

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::QuestActiveList(QuestActiveList {
            quests,
        }));
        self.send_ipc_self(ipc).await;
    }

    pub async fn send_quest_information(&mut self) {
        self.send_active_quests().await;

        // quest complete list
        {
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::QuestCompleteList {
                completed_quests: self.player_data.quest.completed.data.clone(),
                unlocked_map_markers: self.player_data.quest.unlocked_map_markers.data.clone(),
            });
            self.send_ipc_self(ipc).await;
        }

        // legacy quest complete list
        {
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::LegacyQuestList {
                bitmask: self.player_data.quest.completed_legacy.data.clone(),
            });
            self.send_ipc_self(ipc).await;
        }

        // levequest complete list
        {
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::LevequestCompleteList {
                completed_levequests: self.player_data.quest.completed_levequests.data.clone(),
                unk2: Vec::default(),
            });
            self.send_ipc_self(ipc).await;
        }

        self.send_quest_tracker().await;
    }

    /// Writes the quest data to the database right away, so a crash doesn't lose quest progress.
    /// Only the quests are saved, because a full character commit is slow enough to desync us with the client.
    pub fn save_progress(&mut self) {
        let mut database = self.database.lock();
        database.commit_quests(&self.player_data);
    }

    pub async fn accept_quest(&mut self, id: u32) {
        let adjusted_id = adjust_quest_id(id);

        // Accepting a quest that's already active would add it to the journal twice
        if self.find_active_quest(id).is_some() {
            tracing::warn!("Tried to accept quest {adjusted_id}, but it's already active!");
            return;
        }

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::AcceptQuest {
            quest_id: adjusted_id,
        });
        self.send_ipc_self(ipc).await;

        // Add it to our own internal data model, then update the journal for its slot
        self.player_data.quest.active.0.push(PersistentQuest {
            id: adjusted_id as u16,
            sequence: 0xFF,
            variables: [0; 6],
            accept_classjob: self.player_data.classjob.current_class as u8,
        });
        let index = self.player_data.quest.active.0.len() - 1;
        self.send_quest_update(index).await;

        self.send_quest_tracker().await;
        self.save_progress();
    }

    pub async fn finish_quest(&mut self, id: u32, optional_reward: Option<usize>) {
        let adjusted_id = adjust_quest_id(id);

        // Remove it from our internal data model
        let removed_index = self
            .player_data
            .quest
            .active
            .0
            .iter()
            .position(|x| x.id == adjusted_id as u16);
        if let Some(index) = removed_index {
            self.player_data.quest.active.0.remove(index);
        }

        // Grant rewards
        let rewards;
        {
            let mut game_data = self.game_data.lock();
            rewards = game_data.get_quest_rewards(id);
        }

        // Add gil
        // TODO: send log message
        self.player_data.inventory.currency.get_slot_mut(0).quantity = self
            .player_data
            .inventory
            .currency
            .get_slot_mut(0)
            .quantity
            .saturating_add_unsigned(rewards.1);
        self.send_inventory().await;

        // Add exp
        self.add_exp(rewards.0 as i32).await;

        // Add item rewards
        let item_rewards;
        {
            let mut game_data = self.game_data.lock();
            item_rewards = game_data
                .get_quest_item_rewards(id, optional_reward)
                .into_iter()
                .filter_map(|(item_id, quantity)| {
                    let item = game_data
                        .get_item_info(ItemInfoQuery::ById(item_id))
                        .map(|info| Item::new(&info, quantity as i32));
                    if item.is_none() {
                        tracing::warn!("Quest reward item {item_id} doesn't exist, skipping it!");
                    }
                    item
                })
                .collect::<Vec<_>>();
        }
        // Take away the key items that belonged to this quest, like retail (Making a Name's Peculiar Herbs)
        {
            let game_data = self.game_data.lock();
            for index in 0..self.player_data.inventory.key_items.max_slots() {
                let slot = self
                    .player_data
                    .inventory
                    .key_items
                    .get_slot_mut(index as u16);
                if !slot.is_empty_slot() && game_data.get_key_item_quest(slot.item_id) == Some(id) {
                    *slot = Item::default();
                }
            }
        }

        // Crystals (like Making a Name's Earth Shards) go to their own container
        let crystal_rewards;
        {
            let mut game_data = self.game_data.lock();
            crystal_rewards = game_data.get_quest_crystal_rewards(id);
        }
        for (item_id, count) in &crystal_rewards {
            let Some(kind) = CrystalKind::from_repr(*item_id) else {
                tracing::warn!("Quest reward crystal {item_id} isn't a crystal, skipping it!");
                continue;
            };
            let slot = self.player_data.inventory.crystals.get_item_for_id(kind);
            slot.item_id = *item_id;
            slot.quantity = slot.quantity.saturating_add(*count as i32);
        }
        if item_rewards.is_empty() {
            // Otherwise it's sent after adding the items
            self.send_inventory().await;
        }

        if !item_rewards.is_empty() {
            for item in item_rewards {
                let item_id = item.item_id;
                if self
                    .player_data
                    .inventory
                    .add_in_next_free_slot(item)
                    .is_none()
                {
                    tracing::error!("Failed to add quest reward item {item_id}, inventory full?");
                    self.send_notice(ERR_INVENTORY_ADD_FAILED).await;
                }
            }
            self.send_inventory().await;
        }

        // Clear its journal slot, like retail (it used to always clear slot 0, removing another quest)
        if let Some(index) = removed_index {
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateQuest {
                index: index as u8,
                quest: ActiveQuest::default(),
            });
            self.send_ipc_self(ipc).await;

            // The quests after it moved down a slot here, so resend the list to keep the client in sync
            if index < self.player_data.quest.active.0.len() {
                self.send_active_quests().await;
            }
        }

        self.player_data.quest.completed.set(adjusted_id);

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::FinishQuest {
            quest_id: adjusted_id as u16,
            flag1: 1,
            flag2: 1,
        });
        self.send_ipc_self(ipc).await;

        self.send_quest_tracker().await;
        self.save_progress();
    }

    pub async fn finish_all_quests(&mut self) {
        self.player_data.quest.completed.data = vec![0xFF; COMPLETED_QUEST_BITMASK_SIZE];
        self.send_quest_information().await;
    }

    pub async fn send_quest_tracker(&mut self) {
        // Right now we don't support tracking, so just send the first five quests.
        let mut tracked_quests = [TrackedQuest::default(); 5];
        for (i, _) in self.player_data.quest.active.0.iter().take(5).enumerate() {
            tracked_quests[i] = TrackedQuest {
                active: true,
                quest_index: i as u8,
            };
        }

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::QuestTracker(QuestTracker {
            tracked_quests,
        }));
        self.send_ipc_self(ipc).await;
    }

    pub async fn cancel_quest(&mut self, id: u32) {
        let adjusted_id = adjust_quest_id(id);

        // Remove it from our internal data model (every copy, in case it was accepted twice)
        self.player_data
            .quest
            .active
            .0
            .retain(|x| x.id != adjusted_id as u16);

        // TODO: inform the player, im not sure what this looks like in retail

        self.send_active_quests().await;
        self.send_quest_tracker().await;
        self.save_progress();
    }

    /// Finds the index of an active quest, given its full (unadjusted) id.
    fn find_active_quest(&self, id: u32) -> Option<usize> {
        let adjusted_id = adjust_quest_id(id) as u16;
        self.player_data
            .quest
            .active
            .0
            .iter()
            .position(|x| x.id == adjusted_id)
    }

    /// Sends the current state of the active quest at `index` to the client.
    async fn send_quest_update(&mut self, index: usize) {
        let quest = &self.player_data.quest.active.0[index];
        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateQuest {
            index: index as u8,
            quest: ActiveQuest {
                id: quest.id,
                sequence: quest.sequence,
                accept_classjob: quest.accept_classjob,
                variables: quest.variables,
                ..Default::default()
            },
        });
        self.send_ipc_self(ipc).await;
    }

    pub async fn set_quest_sequence(&mut self, id: u32, sequence: u8) {
        let Some(index) = self.find_active_quest(id) else {
            tracing::warn!(
                "Tried to set the sequence of quest {}, but it's not active!",
                adjust_quest_id(id)
            );
            return;
        };

        self.player_data.quest.active.0[index].sequence = sequence;
        tracing::info!(
            "Quest {} (index {index}) sequence set to {sequence}",
            adjust_quest_id(id)
        );
        self.send_quest_update(index).await;

        self.send_quest_tracker().await;
        self.save_progress();
    }

    /// Sets the quest-specific variables (UI8A to UI8F), such as kill counters.
    pub async fn set_quest_variables(&mut self, id: u32, variables: [u8; 6]) {
        let Some(index) = self.find_active_quest(id) else {
            tracing::warn!(
                "Tried to set the variables of quest {}, but it's not active!",
                adjust_quest_id(id)
            );
            return;
        };

        self.player_data.quest.active.0[index].variables = variables;
        tracing::info!(
            "Quest {} (index {index}) variables set to {variables:02X?}",
            adjust_quest_id(id)
        );
        self.send_quest_update(index).await;

        self.send_quest_tracker().await;
        self.save_progress();
    }

    /// Shows a quest progress message on screen, such as "Wharf Rat 1/3".
    /// `id` is the quest's full (unadjusted) id, and `args` holds up to two values (for kills: current and total).
    pub async fn send_quest_notice(&mut self, id: u32, notice_id: u8, args: &[u32]) {
        // Like retail, the bigger packet is only used when there are more than 2 values
        let ipc = if args.len() > 2 {
            let mut values = [0u32; 4];
            for (value, new_value) in values.iter_mut().zip(args) {
                *value = *new_value;
            }
            ServerZoneIpcSegment::new(ServerZoneIpcData::QuestNotice4 {
                handler_id: id,
                notice_id,
                num_args: args.len().min(4) as u8,
                args: values,
            })
        } else {
            let mut values = [0u32; 2];
            for (value, new_value) in values.iter_mut().zip(args) {
                *value = *new_value;
            }
            ServerZoneIpcSegment::new(ServerZoneIpcData::QuestNotice {
                handler_id: id,
                notice_id,
                num_args: args.len() as u8,
                args: values,
            })
        };
        self.send_ipc_self(ipc).await;
    }

    /// Called when this player killed an enemy, so active quests can update their objectives.
    pub async fn on_enemy_killed(
        &mut self,
        base_id: u32,
        name_id: u32,
        lua_player: &mut LuaPlayer,
        events: &mut Vec<(Box<dyn EventHandler>, Event)>,
    ) {
        let quest_ids: Vec<u16> = self
            .player_data
            .quest
            .active
            .0
            .iter()
            .map(|quest| quest.id)
            .collect();

        lua_player.player_data = self.player_data.clone();

        let actor_id = self.player_data.character.actor_id;
        for quest_id in quest_ids {
            let handler_id = HandlerId::new(HandlerType::Quest, quest_id);

            // Loading a quest script is slow, and taking too long here desyncs us with the client.
            // So only run scripts for quests that list this enemy (ENEMY0, ENEMY1, ...) in their Excel data.
            let targets_enemy = {
                let mut game_data = self.game_data.lock();
                game_data
                    .get_quest_variables(handler_id.0)
                    .iter()
                    .any(|(name, value)| name.starts_with("ENEMY") && *value == base_id)
            };
            if !targets_enemy {
                continue;
            }

            if let Some(quest) = self
                .player_data
                .quest
                .active
                .0
                .iter()
                .find(|quest| quest.id == quest_id)
            {
                tracing::info!(
                    "Enemy (base {base_id}, name {name_id}) killed, running quest {quest_id} (sequence {}, variables {:02X?})",
                    quest.sequence,
                    quest.variables
                );
            }

            let Some(handler) = dispatch_event(
                handler_id,
                None,
                self.game_data.clone(),
                self,
                actor_id,
                None,
                self.database.clone(),
            ) else {
                continue;
            };

            let event = Event {
                id: handler_id,
                event_type: EventType::BattleReward,
                event_arg: 0,
                condition: handler.condition(),
                actor_id: ObjectTypeId {
                    object_id: actor_id,
                    object_type: ObjectTypeKind::None,
                },
            };
            handler
                .on_enemy_killed(&event, lua_player, base_id, name_id)
                .await;
        }

        // Apply whatever the quest scripts requested
        lua_player.queued_tasks.append(&mut self.queued_tasks);
        self.process_lua_player(lua_player, events).await;
        lua_player.player_data = self.player_data.clone();
    }

    /// Called when this player uses an action on something that isn't an actor the server spawned,
    /// like a quest NPC. Retail then starts an `ActionResult` event for the quest that asked for it
    /// (Heavy Swing on the NPCs in the Marauder quest, for example).
    pub async fn on_action_used(
        &mut self,
        target: ObjectTypeId,
        action_id: u32,
        lua_player: &mut LuaPlayer,
        events: &mut Vec<(Box<dyn EventHandler>, Event)>,
    ) {
        if !events.is_empty() {
            return;
        }

        // Retail's events use the layout id (like 0x3D3DB9 for the rocks in the Marauder quest).
        // If the client targeted a spawned event object by its actor id, use its layout id instead.
        let mut target = target;
        if let Some(layout_id) = self.cached_eobj_layout_ids.get(&target.object_id) {
            target.object_id = ObjectId(*layout_id);
        }

        // Only layout objects (NPCs, event objects): enemies and players have much bigger ids
        if target.object_id.0 == 0 || target.object_id.0 >= 0x1000_0000 {
            return;
        }

        let quest_ids: Vec<u16> = self
            .player_data
            .quest
            .active
            .0
            .iter()
            .map(|quest| quest.id)
            .collect();

        lua_player.player_data = self.player_data.clone();

        let actor_id = self.player_data.character.actor_id;
        for quest_id in quest_ids {
            let handler_id = HandlerId::new(HandlerType::Quest, quest_id);
            let Some(handler) = dispatch_event(
                handler_id,
                None,
                self.game_data.clone(),
                self,
                actor_id,
                None,
                self.database.clone(),
            ) else {
                continue;
            };

            if !handler.wants_action_result(lua_player, target, action_id) {
                continue;
            }

            tracing::info!("Action {action_id} used on {target:?}, running quest {quest_id}");

            if self
                .start_event(
                    target,
                    handler_id,
                    EventType::ActionResult,
                    action_id,
                    events,
                    lua_player,
                )
                .await
                && let Some(event) = events.last()
            {
                event
                    .0
                    .on_action_result(&event.1, target, action_id, lua_player)
                    .await;
            }
            return;
        }
    }

    /// Counts a kill for the current classjob's hunting log, and gives the entry's EXP when complete.
    /// Retail sends this right after the enemy is defeated, before the EXP for the kill itself.
    pub async fn record_hunting_log_kill(&mut self, name_id: u32) {
        let classjob = self.player_data.classjob.current_class as u8;
        let Some(category) = self.game_data.lock().get_hunting_log_category(classjob) else {
            return;
        };
        // Like retail, kills only count once the class's first quest unlocked its hunting log
        if !is_unlocked(category, |quest| {
            self.player_data.quest.completed.contains(quest)
        }) {
            return;
        }

        let mut data = HuntingLogData::from_json(&self.player_data.hunting_log.data);
        let progress = data.logs.entry(category).or_default();
        let rank_before = progress.rank;
        let updates = {
            let game_data = self.game_data.lock();
            record_kill(progress, category, name_id, |id| {
                game_data.get_hunting_log_entry(id)
            })
        };
        if updates.is_empty() {
            return;
        }
        // The counts of the rank the kill counted for, even if it just finished it
        let mut counts_progress = progress.clone();
        counts_progress.rank = rank_before;
        let kill_counts = rank_kill_counts(&counts_progress, category);
        let complete_flags = {
            let game_data = self.game_data.lock();
            rank_complete_flags(&counts_progress, category, |id| {
                game_data.get_hunting_log_entry(id)
            })
        };
        self.player_data.hunting_log.data = data.to_json();

        for update in updates {
            match update {
                HuntingLogUpdate::Kill {
                    entry,
                    target_index,
                    kills,
                } => {
                    self.actor_control_self(
                        kawari::ipc::zone::ActorControlCategory::HuntingLogKill {
                            entry,
                            target_index,
                            kills,
                            unk: 0,
                        },
                    )
                    .await;
                }
                HuntingLogUpdate::EntryComplete {
                    entry,
                    needed,
                    reward_exp,
                } => {
                    self.actor_control_self(
                        kawari::ipc::zone::ActorControlCategory::HuntingLogEntryComplete {
                            entry,
                            needed,
                        },
                    )
                    .await;
                    if reward_exp > 0 {
                        self.add_exp(reward_exp as i32).await;
                    }
                }
                HuntingLogUpdate::RankComplete { rank } => {
                    // TODO: retail surely shows something here, it isn't captured yet
                    tracing::info!("Hunting log {category}: rank {} complete", rank + 1);
                }
            }
        }

        // Then all the counts of the rank, like retail
        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::HuntingLogCategory {
            context_id: 0,
            rank: rank_before,
            category_index: (category - 1) as u8,
            kill_counts,
            complete_flags,
            is_new_flags: u32::MAX,
        });
        self.send_ipc_self(ipc).await;
    }

    /// Sends every hunting log at login, like retail: one `HuntingLogCategory` for each (0 to 11),
    /// with context 0xFFFFFFFF.
    pub async fn send_hunting_log_information(&mut self) {
        const HUNTING_LOGS: u8 = 12;
        let data = HuntingLogData::from_json(&self.player_data.hunting_log.data);
        for category_index in 0..HUNTING_LOGS {
            let category = category_index as u32 + 1;
            let ipc = match data.logs.get(&category) {
                Some(progress) => {
                    let complete_flags = {
                        let game_data = self.game_data.lock();
                        rank_complete_flags(progress, category, |id| {
                            game_data.get_hunting_log_entry(id)
                        })
                    };
                    ServerZoneIpcData::HuntingLogCategory {
                        context_id: u32::MAX,
                        rank: progress.rank,
                        category_index,
                        kill_counts: rank_kill_counts(progress, category),
                        complete_flags,
                        is_new_flags: u32::MAX,
                    }
                }
                // TODO: the last one isn't a class's. Retail sends this for a character that never used it.
                None if category_index == HUNTING_LOGS - 1 => {
                    let mut kill_counts = [0u8; 40];
                    for chunk in kill_counts.chunks_mut(4) {
                        chunk.copy_from_slice(&[0, 0, 255, 255]);
                    }
                    ServerZoneIpcData::HuntingLogCategory {
                        context_id: u32::MAX,
                        rank: 0,
                        category_index,
                        kill_counts,
                        complete_flags: 0x0001_8C63_18C6_318C,
                        is_new_flags: 0xFF,
                    }
                }
                None => ServerZoneIpcData::HuntingLogCategory {
                    context_id: u32::MAX,
                    rank: 0,
                    category_index,
                    kill_counts: [0; 40],
                    complete_flags: 0,
                    is_new_flags: u32::MAX,
                },
            };
            self.send_ipc_self(ServerZoneIpcSegment::new(ipc)).await;
        }
    }

    pub async fn incomplete_quest(&mut self, id: u32) {
        let adjusted_id = adjust_quest_id(id);
        self.player_data.quest.completed.clear(adjusted_id);
        self.send_quest_information().await;
    }

    pub async fn incomplete_all_quests(&mut self) {
        self.player_data.quest.completed.data = vec![0x0; COMPLETED_QUEST_BITMASK_SIZE];
        self.send_quest_information().await;
    }

    pub fn record_fate_completion(&mut self) {
        let mut game_data = self.game_data.lock();
        if let Some(row) = game_data.get_fate_progress_ui_row(self.player_data.volatile.zone_id) {
            self.player_data.quest.shared_fates.0[row as usize] += 1;
        }
    }
}
