/*
 * @Description: '《代谢奇点》存档系统：JSON 读写、滚动备份、版本迁移入口'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 16:24:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-13 16:10:00
 */

use crate::game::{
    GameState, PendingEventState, QueueAction, QueueActionKind, TemplateProfile,
    default_queue_policy, default_templates, derive_faction_count_from_selected_cards,
};
use std::fs;
use std::path::{Path, PathBuf};

pub const CURRENT_SAVE_VERSION: u32 = 1;

#[derive(Debug, Clone)]
pub struct SaveData {
    pub save_version: u32,
    pub game_state: GameState,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub last_active_at_unix: u64,
}

#[derive(Debug, Clone)]
pub struct SaveManager {
    save_path: PathBuf,
    backup_dir: PathBuf,
}

impl SaveManager {
    pub fn new(base_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(base_dir).map_err(|e| format!("创建存档目录失败: {e}"))?;
        let backup_dir = base_dir.join("backups");
        fs::create_dir_all(&backup_dir).map_err(|e| format!("创建备份目录失败: {e}"))?;

        Ok(Self {
            save_path: base_dir.join("save.json"),
            backup_dir,
        })
    }

    pub fn load(&self) -> Result<Option<SaveData>, String> {
        if !self.save_path.exists() {
            return Ok(None);
        }

        let mut data = self.read_save_file(&self.save_path)?;
        self.migrate_if_needed(&mut data)?;
        Ok(Some(data))
    }

    pub fn save(&self, data: &SaveData) -> Result<(), String> {
        if self.save_path.exists() {
            self.rotate_backup()?;
        }

        let text = self.serialize_save(data);
        fs::write(&self.save_path, text).map_err(|e| format!("写入存档失败: {e}"))?;
        Ok(())
    }

    fn rotate_backup(&self) -> Result<(), String> {
        for idx in (1..=3).rev() {
            let from = self.backup_dir.join(format!("save.{idx}.json"));
            if idx == 3 {
                if from.exists() {
                    fs::remove_file(from).map_err(|e| format!("删除旧备份失败: {e}"))?;
                }
                continue;
            }

            let to = self.backup_dir.join(format!("save.{}.json", idx + 1));
            if from.exists() {
                fs::rename(from, to).map_err(|e| format!("滚动备份失败: {e}"))?;
            }
        }

        if self.save_path.exists() {
            let first = self.backup_dir.join("save.1.json");
            fs::copy(&self.save_path, first).map_err(|e| format!("创建备份失败: {e}"))?;
        }

        Ok(())
    }

    fn migrate_if_needed(&self, data: &mut SaveData) -> Result<(), String> {
        if data.save_version > CURRENT_SAVE_VERSION {
            return Err("存档版本高于当前程序版本，无法读取".to_string());
        }

        if data.save_version < CURRENT_SAVE_VERSION {
            data.save_version = CURRENT_SAVE_VERSION;
        }

        Ok(())
    }

    fn serialize_save(&self, data: &SaveData) -> String {
        let selected = if data.game_state.breakthroughs.selected_cards.is_empty() {
            String::new()
        } else {
            data.game_state.breakthroughs.selected_cards.join("|")
        };

        let milestones = if data.game_state.milestone_done.is_empty() {
            String::new()
        } else {
            let mut all: Vec<String> = data.game_state.milestone_done.iter().cloned().collect();
            all.sort();
            all.join("|")
        };

        let templates = serialize_templates(&data.game_state.templates);
        let card_faction_count = serialize_card_faction_count(&data.game_state.card_faction_count);
        let queue_actions = serialize_queue_actions(&data.game_state.action_queue);
        let queue_policy = &data.game_state.queue_policy;

        format!(
            concat!(
                "save_version={}\n",
                "stage={}\n",
                "elapsed_seconds={}\n",
                "energy={:.6}\n",
                "matter={:.6}\n",
                "knowledge={:.6}\n",
                "organization={:.6}\n",
                "entropy={:.6}\n",
                "energy_per_sec={:.6}\n",
                "matter_per_sec={:.6}\n",
                "knowledge_per_sec={:.6}\n",
                "organization_per_sec={:.6}\n",
                "entropy_relief_per_sec={:.6}\n",
                "offline_seconds={}\n",
                "offline_cap_seconds={}\n",
                "selected_cards={}\n",
                "milestones={}\n",
                "card_faction_count={}\n",
                "active_template_id={}\n",
                "templates={}\n",
                "queue_actions={}\n",
                "next_queue_action_id={}\n",
                "queue_policy_enabled={}\n",
                "queue_policy_entropy_high={:.6}\n",
                "queue_policy_entropy_low={:.6}\n",
                "queue_policy_growth_energy_floor={:.6}\n",
                "queue_policy_growth_matter_floor={:.6}\n",
                "queue_policy_decision_cooldown_secs={}\n",
                "queue_policy_last_decision_at={}\n",
                "risk_pressure={:.6}\n",
                "event_history={}\n",
                "last_event_at={}\n",
                "pending_event_id={}\n",
                "pending_event_name={}\n",
                "pending_event_risk_at_trigger={:.6}\n",
                "created_at_unix={}\n",
                "updated_at_unix={}\n",
                "last_active_at_unix={}\n"
            ),
            data.save_version,
            data.game_state.stage,
            data.game_state.elapsed_seconds,
            data.game_state.resources.energy,
            data.game_state.resources.matter,
            data.game_state.resources.knowledge,
            data.game_state.resources.organization,
            data.game_state.resources.entropy,
            data.game_state.rates.energy_per_sec,
            data.game_state.rates.matter_per_sec,
            data.game_state.rates.knowledge_per_sec,
            data.game_state.rates.organization_per_sec,
            data.game_state.rates.entropy_relief_per_sec,
            data.game_state.offline_pool.seconds,
            data.game_state.offline_pool.cap_seconds,
            selected,
            milestones,
            card_faction_count,
            data.game_state.active_template_id,
            templates,
            queue_actions,
            data.game_state.next_queue_action_id,
            if queue_policy.enabled { 1 } else { 0 },
            queue_policy.entropy_high,
            queue_policy.entropy_low,
            queue_policy.growth_energy_floor,
            queue_policy.growth_matter_floor,
            queue_policy.decision_cooldown_secs,
            queue_policy.last_decision_at,
            data.game_state.risk_pressure,
            data.game_state.event_history.join("|"),
            data.game_state.last_event_at,
            data.game_state
                .pending_event
                .as_ref()
                .map(|value| value.id.clone())
                .unwrap_or_default(),
            data.game_state
                .pending_event
                .as_ref()
                .map(|value| value.name.clone())
                .unwrap_or_default(),
            data.game_state
                .pending_event
                .as_ref()
                .map(|value| value.risk_at_trigger)
                .unwrap_or(0.0),
            data.created_at_unix,
            data.updated_at_unix,
            data.last_active_at_unix
        )
    }

    fn read_save_file(&self, path: &Path) -> Result<SaveData, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("读取存档失败: {e}"))?;
        let mut map = std::collections::HashMap::<String, String>::new();
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }

        let get = |k: &str| -> Result<String, String> {
            map.get(k)
                .cloned()
                .ok_or_else(|| format!("存档字段缺失: {k}"))
        };
        let get_opt = |k: &str| -> Option<String> { map.get(k).cloned() };

        let parse_u32 = |k: &str| -> Result<u32, String> {
            get(k)?
                .parse::<u32>()
                .map_err(|e| format!("解析 {k} 失败: {e}"))
        };
        let parse_u64 = |k: &str| -> Result<u64, String> {
            get(k)?
                .parse::<u64>()
                .map_err(|e| format!("解析 {k} 失败: {e}"))
        };
        let parse_u8 = |k: &str| -> Result<u8, String> {
            get(k)?
                .parse::<u8>()
                .map_err(|e| format!("解析 {k} 失败: {e}"))
        };
        let parse_f64 = |k: &str| -> Result<f64, String> {
            get(k)?
                .parse::<f64>()
                .map_err(|e| format!("解析 {k} 失败: {e}"))
        };

        let selected_cards_text = get("selected_cards")?;
        let selected_cards = if selected_cards_text.is_empty() {
            Vec::new()
        } else {
            selected_cards_text
                .split('|')
                .map(std::string::ToString::to_string)
                .collect()
        };

        let milestones_text = get("milestones")?;
        let milestone_done = if milestones_text.is_empty() {
            std::collections::HashSet::new()
        } else {
            milestones_text
                .split('|')
                .map(std::string::ToString::to_string)
                .collect()
        };

        let card_faction_count = if let Some(text) = get_opt("card_faction_count") {
            if text.is_empty() {
                derive_faction_count_from_selected_cards(&selected_cards)
            } else {
                parse_card_faction_count(&text)?
            }
        } else {
            derive_faction_count_from_selected_cards(&selected_cards)
        };

        let templates = if let Some(templates_text) = get_opt("templates") {
            if templates_text.is_empty() {
                default_templates()
            } else {
                parse_templates(&templates_text)?
            }
        } else {
            default_templates()
        };

        let active_template_id = get_opt("active_template_id")
            .filter(|value| templates.contains_key(value))
            .or_else(|| {
                if templates.contains_key("balanced") {
                    Some("balanced".to_string())
                } else {
                    templates.keys().next().cloned()
                }
            })
            .ok_or_else(|| "存档模板数据为空".to_string())?;

        let action_queue = if let Some(text) = get_opt("queue_actions") {
            if text.is_empty() {
                Vec::new()
            } else {
                parse_queue_actions(&text)?
            }
        } else {
            Vec::new()
        };
        let next_queue_action_id = get_opt("next_queue_action_id")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or_else(|| {
                action_queue
                    .iter()
                    .map(|action| action.id)
                    .max()
                    .unwrap_or(0)
                    + 1
            });

        let mut queue_policy = default_queue_policy();
        if let Some(enabled) = get_opt("queue_policy_enabled") {
            queue_policy.enabled = enabled == "1" || enabled.eq_ignore_ascii_case("true");
        }
        if let Some(value) = get_opt("queue_policy_entropy_high") {
            queue_policy.entropy_high = value
                .parse::<f64>()
                .map_err(|e| format!("解析 queue_policy_entropy_high 失败: {e}"))?;
        }
        if let Some(value) = get_opt("queue_policy_entropy_low") {
            queue_policy.entropy_low = value
                .parse::<f64>()
                .map_err(|e| format!("解析 queue_policy_entropy_low 失败: {e}"))?;
        }
        if let Some(value) = get_opt("queue_policy_growth_energy_floor") {
            queue_policy.growth_energy_floor = value
                .parse::<f64>()
                .map_err(|e| format!("解析 queue_policy_growth_energy_floor 失败: {e}"))?;
        }
        if let Some(value) = get_opt("queue_policy_growth_matter_floor") {
            queue_policy.growth_matter_floor = value
                .parse::<f64>()
                .map_err(|e| format!("解析 queue_policy_growth_matter_floor 失败: {e}"))?;
        }
        if let Some(value) = get_opt("queue_policy_decision_cooldown_secs") {
            queue_policy.decision_cooldown_secs = value
                .parse::<u64>()
                .map_err(|e| format!("解析 queue_policy_decision_cooldown_secs 失败: {e}"))?;
        }
        if let Some(value) = get_opt("queue_policy_last_decision_at") {
            queue_policy.last_decision_at = value
                .parse::<u64>()
                .map_err(|e| format!("解析 queue_policy_last_decision_at 失败: {e}"))?;
        }

        let risk_pressure = get_opt("risk_pressure")
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0)
            .clamp(0.0, 100.0);
        let event_history = get_opt("event_history")
            .map(|text| {
                text.split('|')
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let last_event_at = get_opt("last_event_at")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let pending_event = if let Some(event_id) = get_opt("pending_event_id") {
            let event_id = event_id.trim().to_string();
            if event_id.is_empty() {
                None
            } else {
                let event_name = get_opt("pending_event_name").unwrap_or_default();
                let risk_at_trigger = get_opt("pending_event_risk_at_trigger")
                    .and_then(|value| value.parse::<f64>().ok())
                    .unwrap_or(risk_pressure)
                    .clamp(0.0, 100.0);
                Some(PendingEventState {
                    id: event_id,
                    name: event_name,
                    risk_at_trigger,
                })
            }
        } else {
            None
        };

        Ok(SaveData {
            save_version: parse_u32("save_version")?,
            game_state: GameState {
                stage: parse_u8("stage")?,
                elapsed_seconds: parse_u64("elapsed_seconds")?,
                resources: crate::game::ResourceState {
                    energy: parse_f64("energy")?,
                    matter: parse_f64("matter")?,
                    knowledge: parse_f64("knowledge")?,
                    organization: parse_f64("organization")?,
                    entropy: parse_f64("entropy")?,
                },
                rates: crate::game::RateState {
                    energy_per_sec: parse_f64("energy_per_sec")?,
                    matter_per_sec: parse_f64("matter_per_sec")?,
                    knowledge_per_sec: parse_f64("knowledge_per_sec")?,
                    organization_per_sec: parse_f64("organization_per_sec")?,
                    entropy_relief_per_sec: parse_f64("entropy_relief_per_sec")?,
                },
                milestone_done,
                breakthroughs: crate::game::BreakthroughState {
                    selected_cards,
                    unlocked_rerolls: 0,
                    rerolls_left: 0,
                    pending_choices: Vec::new(),
                },
                scripts: Vec::new(),
                logs: Vec::new(),
                bottleneck: crate::game::Bottleneck::Stable,
                card_faction_count,
                offline_pool: crate::game::OfflinePool {
                    seconds: parse_u64("offline_seconds")?,
                    cap_seconds: parse_u64("offline_cap_seconds")?,
                },
                templates,
                active_template_id,
                action_queue,
                next_queue_action_id,
                queue_policy,
                risk_pressure,
                event_history,
                last_event_at,
                pending_event,
            },
            created_at_unix: parse_u64("created_at_unix")?,
            updated_at_unix: parse_u64("updated_at_unix")?,
            last_active_at_unix: parse_u64("last_active_at_unix")?,
        })
    }
}

fn serialize_card_faction_count(
    card_faction_count: &std::collections::HashMap<String, u32>,
) -> String {
    let mut all = card_faction_count
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>();
    all.sort();
    all.join("|")
}

fn parse_card_faction_count(text: &str) -> Result<std::collections::HashMap<String, u32>, String> {
    let mut result = std::collections::HashMap::new();
    for item in text.split('|').filter(|value| !value.trim().is_empty()) {
        let (key, value) = item
            .split_once(':')
            .ok_or_else(|| "解析 card_faction_count 失败".to_string())?;
        let count = value
            .parse::<u32>()
            .map_err(|e| format!("解析 card_faction_count 值失败: {e}"))?;
        result.insert(key.to_string(), count);
    }
    Ok(result)
}

fn serialize_queue_actions(action_queue: &[QueueAction]) -> String {
    action_queue
        .iter()
        .map(|action| match &action.kind {
            QueueActionKind::SetTemplate(template_id) => {
                format!("{},set_template,{}", action.id, template_id)
            }
            QueueActionKind::FocusGrowth => format!("{},focus_growth,_", action.id),
            QueueActionKind::FocusRelief => format!("{},focus_relief,_", action.id),
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn parse_queue_actions(text: &str) -> Result<Vec<QueueAction>, String> {
    let mut queue = Vec::new();
    for item in text.split(';').filter(|value| !value.trim().is_empty()) {
        let parts = item.split(',').collect::<Vec<_>>();
        if parts.len() != 3 {
            return Err("解析队列项失败: 字段数不正确".to_string());
        }
        let id = parts[0]
            .parse::<u64>()
            .map_err(|e| format!("解析队列项 id 失败: {e}"))?;
        let kind = match parts[1] {
            "set_template" => QueueActionKind::SetTemplate(parts[2].to_string()),
            "focus_growth" => QueueActionKind::FocusGrowth,
            "focus_relief" => QueueActionKind::FocusRelief,
            _ => return Err("解析队列项失败: 不支持的动作类型".to_string()),
        };

        queue.push(QueueAction { id, kind });
    }
    Ok(queue)
}

fn serialize_templates(templates: &std::collections::HashMap<String, TemplateProfile>) -> String {
    let mut all = templates.values().cloned().collect::<Vec<_>>();
    all.sort_by(|a, b| a.id.cmp(&b.id));

    all.into_iter()
        .map(|template| {
            format!(
                "{},{},{:.6},{:.6},{:.6},{:.6},{:.6}",
                template.id,
                template.name,
                template.energy_mult,
                template.matter_mult,
                template.knowledge_mult,
                template.organization_mult,
                template.entropy_relief_mult
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn parse_templates(
    text: &str,
) -> Result<std::collections::HashMap<String, TemplateProfile>, String> {
    let mut templates = std::collections::HashMap::new();
    for item in text.split(';').filter(|value| !value.trim().is_empty()) {
        let parts = item.split(',').collect::<Vec<_>>();
        if parts.len() != 7 {
            return Err("解析模板失败: 字段数不正确".to_string());
        }
        let parse = |v: &str| -> Result<f64, String> {
            v.parse::<f64>()
                .map_err(|e| format!("解析模板倍率失败: {e}"))
        };

        let template = TemplateProfile {
            id: parts[0].to_string(),
            name: parts[1].to_string(),
            energy_mult: parse(parts[2])?,
            matter_mult: parse(parts[3])?,
            knowledge_mult: parse(parts[4])?,
            organization_mult: parse(parts[5])?,
            entropy_relief_mult: parse(parts[6])?,
        };
        templates.insert(template.id.clone(), template);
    }

    if templates.is_empty() {
        Ok(default_templates())
    } else {
        Ok(templates)
    }
}

#[cfg(test)]
mod tests {
    use super::{CURRENT_SAVE_VERSION, SaveData, SaveManager};
    use crate::content::Content;
    use crate::game::{Game, PendingEventState};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir() -> std::path::PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("系统时间异常")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("metabolic-singularity-test-{now}"));
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        dir
    }

    #[test]
    fn should_save_load_and_rotate_backups() {
        let temp = make_temp_dir();
        let mgr = SaveManager::new(&temp).expect("创建存档管理器失败");

        let game = Game::new(Content::stage_one_minimal()).expect("初始化游戏失败");
        let mut state = game.state.clone();
        state.active_template_id = "growth".to_string();
        state.card_faction_count.insert("red".to_string(), 2);
        state.action_queue.push(crate::game::QueueAction {
            id: 1,
            kind: crate::game::QueueActionKind::SetTemplate("growth".to_string()),
        });
        state.action_queue.push(crate::game::QueueAction {
            id: 2,
            kind: crate::game::QueueActionKind::FocusGrowth,
        });
        state.next_queue_action_id = 3;
        state.queue_policy.enabled = false;
        state.queue_policy.entropy_high = 80.0;
        state.risk_pressure = 44.0;
        state.event_history = vec!["E-III-01:局部失稳".to_string()];
        state.last_event_at = 120;
        state.pending_event = Some(PendingEventState {
            id: "E-III-02".to_string(),
            name: "紧急维护窗".to_string(),
            risk_at_trigger: 44.0,
        });

        for i in 0..5 {
            let save = SaveData {
                save_version: CURRENT_SAVE_VERSION,
                game_state: state.clone(),
                created_at_unix: 1,
                updated_at_unix: 2 + i,
                last_active_at_unix: 2 + i,
            };
            mgr.save(&save).expect("写入存档失败");
        }

        let loaded = mgr.load().expect("读取存档失败").expect("存档不存在");
        assert_eq!(loaded.save_version, CURRENT_SAVE_VERSION);
        assert_eq!(loaded.game_state.active_template_id, "growth");
        assert_eq!(loaded.game_state.card_faction_count.get("red"), Some(&2));
        assert_eq!(loaded.game_state.action_queue.len(), 2);
        assert_eq!(loaded.game_state.next_queue_action_id, 3);
        assert!(!loaded.game_state.queue_policy.enabled);
        assert_eq!(loaded.game_state.queue_policy.entropy_high, 80.0);
        assert_eq!(loaded.game_state.risk_pressure, 44.0);
        assert_eq!(loaded.game_state.event_history.len(), 1);
        assert_eq!(loaded.game_state.last_event_at, 120);
        assert!(loaded.game_state.pending_event.is_some());
        assert!(temp.join("backups/save.1.json").exists());
        assert!(temp.join("backups/save.2.json").exists());
        assert!(temp.join("backups/save.3.json").exists());

        let _ = std::fs::remove_dir_all(temp);
    }
}
