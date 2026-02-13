/*
 * @Description: '《代谢奇点》核心状态机：tick、里程碑、突破、瓶颈与重置'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 16:24:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-13 16:25:00
 */

use crate::content::{Card, CardEffect, Content, Faction, Rarity};
use crate::script::{Rule, ScriptEngine};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct ResourceState {
    pub energy: f64,
    pub matter: f64,
    pub knowledge: f64,
    pub organization: f64,
    pub entropy: f64,
}

#[derive(Debug, Clone)]
pub struct RateState {
    pub energy_per_sec: f64,
    pub matter_per_sec: f64,
    pub knowledge_per_sec: f64,
    pub organization_per_sec: f64,
    pub entropy_relief_per_sec: f64,
}

#[derive(Debug, Clone)]
pub struct TemplateProfile {
    pub id: String,
    pub name: String,
    pub energy_mult: f64,
    pub matter_mult: f64,
    pub knowledge_mult: f64,
    pub organization_mult: f64,
    pub entropy_relief_mult: f64,
}

#[derive(Debug, Clone)]
pub struct ProductionMultipliers {
    pub energy_mult: f64,
    pub matter_mult: f64,
    pub knowledge_mult: f64,
    pub organization_mult: f64,
    pub entropy_relief_mult: f64,
}

#[derive(Debug, Clone)]
pub struct FactionSynergy {
    pub faction: String,
    pub count: u32,
    pub bonus_mult: f64,
}

#[derive(Debug, Clone)]
pub struct QueueAction {
    pub id: u64,
    pub kind: QueueActionKind,
}

#[derive(Debug, Clone)]
pub enum QueueActionKind {
    SetTemplate(String),
    FocusGrowth,
    FocusRelief,
}

#[derive(Debug, Clone)]
pub struct QueuePolicyConfig {
    pub enabled: bool,
    pub entropy_high: f64,
    pub entropy_low: f64,
    pub growth_energy_floor: f64,
    pub growth_matter_floor: f64,
    pub decision_cooldown_secs: u64,
    pub last_decision_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bottleneck {
    Energy,
    Matter,
    Knowledge,
    Organization,
    Entropy,
    Stable,
}

#[derive(Debug, Clone)]
pub struct BreakthroughState {
    pub selected_cards: Vec<String>,
    pub unlocked_rerolls: u32,
    pub rerolls_left: u32,
    pub pending_choices: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct OfflinePool {
    pub seconds: u64,
    pub cap_seconds: u64,
}

#[derive(Debug, Clone)]
pub struct PendingEventState {
    pub id: String,
    pub name: String,
    pub risk_at_trigger: f64,
}

#[derive(Debug, Clone)]
struct StageThreeEventTemplate {
    id: &'static str,
    name: &'static str,
    risk_threshold: f64,
    risk_drop: f64,
    energy_delta: f64,
    matter_delta: f64,
    knowledge_delta: f64,
    organization_delta: f64,
    entropy_delta: f64,
    entropy_relief_delta: f64,
    reward_breakthrough: bool,
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub stage: u8,
    pub elapsed_seconds: u64,
    pub resources: ResourceState,
    pub rates: RateState,
    pub milestone_done: HashSet<String>,
    pub breakthroughs: BreakthroughState,
    pub scripts: Vec<Rule>,
    pub logs: Vec<String>,
    pub bottleneck: Bottleneck,
    pub card_faction_count: HashMap<String, u32>,
    pub offline_pool: OfflinePool,
    pub templates: HashMap<String, TemplateProfile>,
    pub active_template_id: String,
    pub action_queue: Vec<QueueAction>,
    pub next_queue_action_id: u64,
    pub queue_policy: QueuePolicyConfig,
    pub risk_pressure: f64,
    pub event_history: Vec<String>,
    pub last_event_at: u64,
    pub pending_event: Option<PendingEventState>,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub content: Content,
    pub state: GameState,
    script_engine: ScriptEngine,
}

impl Game {
    pub fn new(content: Content) -> Result<Self, String> {
        content.validate()?;

        Ok(Self {
            content,
            script_engine: ScriptEngine::default(),
            state: GameState {
                stage: 1,
                elapsed_seconds: 0,
                resources: ResourceState {
                    energy: 5.0,
                    matter: 3.0,
                    knowledge: 0.0,
                    organization: 0.0,
                    entropy: 10.0,
                },
                rates: RateState {
                    energy_per_sec: 1.2,
                    matter_per_sec: 0.9,
                    knowledge_per_sec: 0.3,
                    organization_per_sec: 0.05,
                    entropy_relief_per_sec: 0.04,
                },
                milestone_done: HashSet::new(),
                breakthroughs: BreakthroughState {
                    selected_cards: Vec::new(),
                    unlocked_rerolls: 0,
                    rerolls_left: 0,
                    pending_choices: Vec::new(),
                },
                scripts: Vec::new(),
                logs: Vec::new(),
                bottleneck: Bottleneck::Stable,
                card_faction_count: HashMap::new(),
                offline_pool: OfflinePool {
                    seconds: 0,
                    cap_seconds: 8 * 3600,
                },
                templates: default_templates(),
                active_template_id: "balanced".to_string(),
                action_queue: Vec::new(),
                next_queue_action_id: 1,
                queue_policy: default_queue_policy(),
                risk_pressure: 0.0,
                event_history: Vec::new(),
                last_event_at: 0,
                pending_event: None,
            },
        })
    }

    pub fn get_active_template(&self) -> Option<&TemplateProfile> {
        self.state.templates.get(&self.state.active_template_id)
    }

    pub fn slot_capacity(&self) -> u32 {
        let base = if self.state.stage >= 2 { 5 } else { 3 };
        base.max(self.state.breakthroughs.selected_cards.len() as u32)
    }

    pub fn slot_usage(&self) -> u32 {
        self.state.breakthroughs.selected_cards.len() as u32
    }

    pub fn get_faction_synergy(&self) -> Vec<FactionSynergy> {
        ["blue", "red", "green"]
            .iter()
            .map(|key| {
                let count = self
                    .state
                    .card_faction_count
                    .get(*key)
                    .copied()
                    .unwrap_or(0);
                FactionSynergy {
                    faction: (*key).to_string(),
                    count,
                    bonus_mult: synergy_bonus_mult(count),
                }
            })
            .collect()
    }

    pub fn current_production_multipliers(&self) -> ProductionMultipliers {
        let template = self
            .get_active_template()
            .cloned()
            .unwrap_or_else(default_balanced_template);

        let red = self
            .state
            .card_faction_count
            .get("red")
            .copied()
            .unwrap_or(0);
        let blue = self
            .state
            .card_faction_count
            .get("blue")
            .copied()
            .unwrap_or(0);
        let green = self
            .state
            .card_faction_count
            .get("green")
            .copied()
            .unwrap_or(0);

        let red_bonus = synergy_bonus_mult(red);
        let blue_bonus = synergy_bonus_mult(blue);
        let green_bonus = synergy_bonus_mult(green);

        ProductionMultipliers {
            energy_mult: template.energy_mult * red_bonus,
            matter_mult: template.matter_mult * red_bonus,
            knowledge_mult: template.knowledge_mult * blue_bonus,
            organization_mult: template.organization_mult * green_bonus,
            entropy_relief_mult: template.entropy_relief_mult * green_bonus,
        }
    }

    pub fn list_queue_actions(&self) -> Vec<QueueAction> {
        self.state.action_queue.clone()
    }

    pub fn enqueue_template_switch(&mut self, template_id: &str) -> Result<u64, String> {
        if !self.state.templates.contains_key(template_id) {
            return Err(format!("模板不存在: {template_id}"));
        }

        let action_id = self.state.next_queue_action_id;
        self.state.next_queue_action_id += 1;
        self.state.action_queue.push(QueueAction {
            id: action_id,
            kind: QueueActionKind::SetTemplate(template_id.to_string()),
        });
        self.state
            .logs
            .push(format!("队列新增: 切换模板 -> {template_id}"));
        Ok(action_id)
    }

    pub fn enqueue_focus_growth(&mut self) -> u64 {
        let action_id = self.state.next_queue_action_id;
        self.state.next_queue_action_id += 1;
        self.state.action_queue.push(QueueAction {
            id: action_id,
            kind: QueueActionKind::FocusGrowth,
        });
        self.state
            .logs
            .push("队列新增: 执行动作 -> focus_growth".to_string());
        action_id
    }

    pub fn enqueue_focus_relief(&mut self) -> u64 {
        let action_id = self.state.next_queue_action_id;
        self.state.next_queue_action_id += 1;
        self.state.action_queue.push(QueueAction {
            id: action_id,
            kind: QueueActionKind::FocusRelief,
        });
        self.state
            .logs
            .push("队列新增: 执行动作 -> focus_relief".to_string());
        action_id
    }

    pub fn remove_queue_action(&mut self, action_id: u64) -> Result<(), String> {
        if let Some(idx) = self
            .state
            .action_queue
            .iter()
            .position(|action| action.id == action_id)
        {
            self.state.action_queue.remove(idx);
            self.state.logs.push(format!("队列移除: {action_id}"));
            return Ok(());
        }
        Err(format!("队列项不存在: {action_id}"))
    }

    pub fn run_next_queue_action(&mut self) -> Result<(), String> {
        if self.state.action_queue.is_empty() {
            return Err("队列为空".to_string());
        }
        let action = self.state.action_queue.remove(0);
        self.execute_queue_action(action)
    }

    pub fn get_queue_policy(&self) -> QueuePolicyConfig {
        self.state.queue_policy.clone()
    }

    pub fn update_queue_policy(&mut self, policy: QueuePolicyConfig) -> Result<(), String> {
        validate_queue_policy(&policy)?;
        self.state.queue_policy.enabled = policy.enabled;
        self.state.queue_policy.entropy_high = policy.entropy_high;
        self.state.queue_policy.entropy_low = policy.entropy_low;
        self.state.queue_policy.growth_energy_floor = policy.growth_energy_floor;
        self.state.queue_policy.growth_matter_floor = policy.growth_matter_floor;
        self.state.queue_policy.decision_cooldown_secs = policy.decision_cooldown_secs;
        self.state.logs.push("队列策略已更新".to_string());
        Ok(())
    }

    pub fn list_templates(&self) -> Vec<TemplateProfile> {
        let mut all = self
            .state
            .templates
            .values()
            .cloned()
            .collect::<Vec<TemplateProfile>>();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all
    }

    pub fn set_active_template(&mut self, template_id: &str) -> Result<(), String> {
        if !self.state.templates.contains_key(template_id) {
            return Err(format!("模板不存在: {template_id}"));
        }
        self.state.active_template_id = template_id.to_string();
        self.state
            .logs
            .push(format!("切换模板: {}", self.state.active_template_id));
        Ok(())
    }

    pub fn upsert_template(&mut self, template: TemplateProfile) -> Result<(), String> {
        validate_template(&template)?;
        self.state.templates.insert(template.id.clone(), template);
        self.state.logs.push("模板已更新".to_string());
        Ok(())
    }

    pub fn remove_template(&mut self, template_id: &str) -> Result<(), String> {
        if template_id == self.state.active_template_id {
            return Err("不能删除当前正在使用的模板".to_string());
        }
        if self.state.templates.remove(template_id).is_none() {
            return Err(format!("模板不存在: {template_id}"));
        }
        self.state.logs.push(format!("删除模板: {template_id}"));
        Ok(())
    }

    pub fn register_script(&mut self, rule: Rule) {
        self.state.scripts.push(rule);
    }

    pub fn tick(&mut self, dt_seconds: u64) {
        for _ in 0..dt_seconds {
            self.state.elapsed_seconds += 1;
            self.process_queue_once();
            self.apply_script_rules();
            self.step_resources();
            self.update_bottleneck();
            self.update_risk_pressure();
            self.trigger_stage_three_event_if_needed();
            self.apply_queue_policy();
            self.check_milestones();
        }
    }

    pub fn apply_offline_seconds(&mut self, seconds: u64) {
        self.state.offline_pool.seconds =
            (self.state.offline_pool.seconds + seconds).min(self.state.offline_pool.cap_seconds);
    }

    pub fn consume_acceleration(&mut self, seconds: u64) {
        let actual = seconds.min(self.state.offline_pool.seconds);
        self.state.offline_pool.seconds -= actual;
        self.tick(actual);
    }

    pub fn trigger_breakthrough_choices(&mut self) {
        let choices = self.draw_breakthrough_cards(3);
        self.state.breakthroughs.pending_choices = choices.into_iter().map(|c| c.id).collect();
    }

    pub fn reroll_breakthrough_choices(&mut self) -> Result<(), String> {
        if self.state.breakthroughs.rerolls_left == 0 {
            return Err("当前没有可用重抽次数".to_string());
        }
        self.state.breakthroughs.rerolls_left -= 1;
        self.trigger_breakthrough_choices();
        Ok(())
    }

    pub fn choose_breakthrough(&mut self, card_id: &str) -> Result<(), String> {
        if self.state.pending_event.is_some() {
            return Err("存在待处理事件，请先选择事件处理策略".to_string());
        }
        if self.slot_usage() >= self.slot_capacity() {
            return Err(format!(
                "突破槽位已满（{}/{}），请先推进阶段扩容",
                self.slot_usage(),
                self.slot_capacity()
            ));
        }

        if !self
            .state
            .breakthroughs
            .pending_choices
            .iter()
            .any(|id| id == card_id)
        {
            return Err("选择的卡牌不在当前候选中".to_string());
        }

        let card = self
            .content
            .cards
            .iter()
            .find(|card| card.id == card_id)
            .cloned()
            .ok_or_else(|| format!("找不到卡牌: {card_id}"))?;

        self.apply_card_effects(&card);
        self.state
            .breakthroughs
            .selected_cards
            .push(card.id.clone());

        let faction_key = match card.faction {
            Faction::Blue => "blue",
            Faction::Red => "red",
            Faction::Green => "green",
        };
        let counter = self
            .state
            .card_faction_count
            .entry(faction_key.to_string())
            .or_insert(0);
        *counter += 1;

        self.state.breakthroughs.pending_choices.clear();
        self.state.logs.push(format!(
            "突破生效: {} ({}) 槽位 {}/{}",
            card.name,
            card.id,
            self.slot_usage(),
            self.slot_capacity()
        ));

        Ok(())
    }

    pub fn evolution_reset(&mut self) {
        self.state.logs.push("执行进化重置".to_string());
        self.state.resources.energy = 5.0;
        self.state.resources.matter = 3.0;
        self.state.resources.knowledge = 0.0;
        self.state.resources.organization = 0.0;
        self.state.resources.entropy = 8.0;
        self.state.stage = 1;
        self.state.risk_pressure = 0.0;
        self.state.pending_event = None;

        self.state.breakthroughs.rerolls_left = self.state.breakthroughs.unlocked_rerolls;
        self.state.offline_pool.seconds = self.state.offline_pool.seconds / 2;
    }

    pub fn resolve_stage_three_event(&mut self, choice: &str) -> Result<(), String> {
        let pending = self
            .state
            .pending_event
            .clone()
            .ok_or_else(|| "当前没有待处理事件".to_string())?;
        let templates = stage_three_event_templates();
        let event = templates
            .iter()
            .find(|item| item.id == pending.id)
            .ok_or_else(|| format!("事件模板不存在: {}", pending.id))?;

        let strategy = choice.trim().to_ascii_lowercase();
        let (
            strategy_text,
            risk_drop,
            energy_delta,
            matter_delta,
            knowledge_delta,
            organization_delta,
            entropy_delta,
            entropy_relief_delta,
        ) = match strategy.as_str() {
            "stabilize" => (
                "稳态处理",
                event.risk_drop + 2.0,
                event.energy_delta,
                event.matter_delta,
                event.knowledge_delta,
                event.organization_delta,
                event.entropy_delta - 1.5,
                event.entropy_relief_delta + 0.004,
            ),
            "overclock" => (
                "激进处理",
                (event.risk_drop - 2.0).max(3.0),
                event.energy_delta + 8.0,
                event.matter_delta + 6.0,
                event.knowledge_delta + 2.0,
                event.organization_delta - 2.0,
                event.entropy_delta + 4.0,
                event.entropy_relief_delta - 0.004,
            ),
            "contain" => (
                "隔离处置",
                event.risk_drop + 6.0,
                event.energy_delta - 6.0,
                event.matter_delta - 6.0,
                event.knowledge_delta - 1.0,
                event.organization_delta + 1.0,
                event.entropy_delta - 4.0,
                event.entropy_relief_delta + 0.008,
            ),
            _ => return Err("事件处理策略非法，可选 stabilize / overclock / contain".to_string()),
        };

        self.state.resources.energy =
            (self.state.resources.energy + energy_delta).clamp(0.0, 500.0);
        self.state.resources.matter =
            (self.state.resources.matter + matter_delta).clamp(0.0, 500.0);
        self.state.resources.knowledge =
            (self.state.resources.knowledge + knowledge_delta).clamp(0.0, 500.0);
        self.state.resources.organization =
            (self.state.resources.organization + organization_delta).clamp(0.0, 500.0);
        self.state.resources.entropy =
            (self.state.resources.entropy + entropy_delta).clamp(0.0, 200.0);
        self.state.rates.entropy_relief_per_sec =
            (self.state.rates.entropy_relief_per_sec + entropy_relief_delta).max(0.0);
        self.state.risk_pressure = (self.state.risk_pressure - risk_drop).clamp(0.0, 100.0);

        self.state
            .event_history
            .push(format!("{}:{}:{}", event.id, event.name, strategy_text));
        self.state.logs.push(format!(
            "阶段III事件处理: {} -> {}（风险 {:.1}）",
            event.name, strategy_text, self.state.risk_pressure
        ));
        self.state.pending_event = None;

        if event.reward_breakthrough && self.state.breakthroughs.pending_choices.is_empty() {
            self.trigger_breakthrough_choices();
            self.state
                .logs
                .push("事件奖励: 触发突破 3 选 1".to_string());
        }

        Ok(())
    }

    fn apply_script_rules(&mut self) {
        let actions = self.script_engine.evaluate(
            &self.state.scripts,
            &self.state.resources,
            self.state.elapsed_seconds,
        );
        for action in actions {
            if let Some(template_id) = action.strip_prefix("queue_template:") {
                self.enqueue_template_from_script(template_id);
                continue;
            }

            match action.as_str() {
                "focus_relief" => {
                    self.apply_focus_relief("脚本触发");
                }
                "focus_growth" => {
                    self.apply_focus_growth("脚本触发");
                }
                "queue_focus_growth" => {
                    self.enqueue_focus_growth_from_script();
                }
                "queue_focus_relief" => {
                    self.enqueue_focus_relief_from_script();
                }
                _ => {}
            }
        }
    }

    fn enqueue_template_from_script(&mut self, template_id: &str) {
        if template_id.is_empty() || self.state.active_template_id == template_id {
            return;
        }
        if self
            .state
            .action_queue
            .iter()
            .any(|action| matches!(&action.kind, QueueActionKind::SetTemplate(target) if target == template_id))
        {
            return;
        }
        if self.enqueue_template_switch(template_id).is_ok() {
            self.state
                .logs
                .push(format!("脚本触发: queue_template -> {template_id}"));
        }
    }

    fn enqueue_focus_growth_from_script(&mut self) {
        if self
            .state
            .action_queue
            .iter()
            .any(|action| matches!(&action.kind, QueueActionKind::FocusGrowth))
        {
            return;
        }
        self.enqueue_focus_growth();
        self.state
            .logs
            .push("脚本触发: queue_focus_growth".to_string());
    }

    fn enqueue_focus_relief_from_script(&mut self) {
        if self
            .state
            .action_queue
            .iter()
            .any(|action| matches!(&action.kind, QueueActionKind::FocusRelief))
        {
            return;
        }
        self.enqueue_focus_relief();
        self.state
            .logs
            .push("脚本触发: queue_focus_relief".to_string());
    }

    fn process_queue_once(&mut self) {
        if self.state.action_queue.is_empty() {
            return;
        }
        if self.state.pending_event.is_some() {
            return;
        }
        if !self.state.breakthroughs.pending_choices.is_empty() {
            return;
        }

        let action = self.state.action_queue.remove(0);
        if let Err(err) = self.execute_queue_action(action.clone()) {
            self.state
                .logs
                .push(format!("队列执行失败({}): {}", action.id, err));
        }
    }

    fn apply_queue_policy(&mut self) {
        if !self.state.queue_policy.enabled {
            return;
        }
        if self.state.pending_event.is_some() {
            return;
        }
        if !self.state.breakthroughs.pending_choices.is_empty() {
            return;
        }
        if self.state.queue_policy.last_decision_at != 0
            && self.state.elapsed_seconds
                < self.state.queue_policy.last_decision_at
                    + self.state.queue_policy.decision_cooldown_secs
        {
            return;
        }

        let mut target_template: Option<&str> = None;
        if self.state.resources.entropy >= self.state.queue_policy.entropy_high
            || matches!(self.state.bottleneck, Bottleneck::Entropy)
        {
            target_template = Some("entropy_guard");
        } else if self.state.resources.entropy <= self.state.queue_policy.entropy_low
            && (self.state.resources.energy <= self.state.queue_policy.growth_energy_floor
                || self.state.resources.matter <= self.state.queue_policy.growth_matter_floor)
        {
            target_template = Some("growth");
        }

        let Some(template_id) = target_template else {
            return;
        };
        if self.state.active_template_id == template_id {
            return;
        }
        if self
            .state
            .action_queue
            .iter()
            .any(|action| matches!(&action.kind, QueueActionKind::SetTemplate(target) if target == template_id))
        {
            return;
        }

        if self.enqueue_template_switch(template_id).is_ok() {
            self.state.queue_policy.last_decision_at = self.state.elapsed_seconds;
            self.state
                .logs
                .push(format!("队列策略触发: 自动入队模板 {}", template_id));
        }
    }

    fn execute_queue_action(&mut self, action: QueueAction) -> Result<(), String> {
        match action.kind {
            QueueActionKind::SetTemplate(template_id) => {
                self.set_active_template(&template_id)?;
                self.state
                    .logs
                    .push(format!("队列执行: 切换模板 -> {template_id}"));
                Ok(())
            }
            QueueActionKind::FocusGrowth => {
                self.apply_focus_growth("队列执行");
                Ok(())
            }
            QueueActionKind::FocusRelief => {
                self.apply_focus_relief("队列执行");
                Ok(())
            }
        }
    }

    fn apply_focus_growth(&mut self, source: &str) {
        self.state.rates.energy_per_sec += 0.03;
        self.state.rates.matter_per_sec += 0.02;
        self.state.logs.push(format!("{source}: focus_growth"));
    }

    fn apply_focus_relief(&mut self, source: &str) {
        self.state.rates.entropy_relief_per_sec += 0.01;
        self.state.logs.push(format!("{source}: focus_relief"));
    }

    fn step_resources(&mut self) {
        let multipliers = self.current_production_multipliers();
        let entropy_mult = 1.0 / (1.0 + self.state.resources.entropy / 100.0);

        self.state.resources.energy +=
            self.state.rates.energy_per_sec * entropy_mult * multipliers.energy_mult;
        self.state.resources.matter +=
            self.state.rates.matter_per_sec * entropy_mult * multipliers.matter_mult;
        self.state.resources.knowledge +=
            self.state.rates.knowledge_per_sec * entropy_mult * multipliers.knowledge_mult;
        self.state.resources.organization +=
            self.state.rates.organization_per_sec * entropy_mult * multipliers.organization_mult;

        let entropy_growth = 0.08 + (self.state.resources.organization * 0.0003);
        let entropy_relief =
            self.state.rates.entropy_relief_per_sec * multipliers.entropy_relief_mult;
        self.state.resources.entropy =
            (self.state.resources.entropy + entropy_growth - entropy_relief).clamp(0.0, 200.0);

        self.state.resources.energy = self.state.resources.energy.clamp(0.0, 500.0);
        self.state.resources.matter = self.state.resources.matter.clamp(0.0, 500.0);
        self.state.resources.knowledge = self.state.resources.knowledge.clamp(0.0, 500.0);
        self.state.resources.organization = self.state.resources.organization.clamp(0.0, 500.0);
    }

    fn update_risk_pressure(&mut self) {
        let entropy_factor = self.state.resources.entropy / 100.0;
        let bottleneck_bonus = if matches!(self.state.bottleneck, Bottleneck::Entropy) {
            0.22
        } else {
            0.0
        };
        let relief_factor = self.state.rates.entropy_relief_per_sec * 0.18;
        let delta = 0.03 + entropy_factor * 0.35 + bottleneck_bonus - relief_factor;
        self.state.risk_pressure = (self.state.risk_pressure + delta).clamp(0.0, 100.0);
    }

    fn trigger_stage_three_event_if_needed(&mut self) {
        if self.state.stage < 3 {
            return;
        }
        if !self.state.breakthroughs.pending_choices.is_empty() {
            return;
        }
        if self.state.pending_event.is_some() {
            return;
        }
        if self.state.elapsed_seconds < self.state.last_event_at + 30 {
            return;
        }

        let templates = stage_three_event_templates();
        let next_index = self.state.event_history.len() % templates.len();
        let event = &templates[next_index];
        if self.state.risk_pressure < event.risk_threshold {
            return;
        }

        self.state.pending_event = Some(PendingEventState {
            id: event.id.to_string(),
            name: event.name.to_string(),
            risk_at_trigger: self.state.risk_pressure,
        });
        self.state.last_event_at = self.state.elapsed_seconds;
        self.state.logs.push(format!(
            "阶段III事件待处理: {}（风险 {:.1}）",
            event.name, self.state.risk_pressure
        ));
    }

    fn update_bottleneck(&mut self) {
        let res = &self.state.resources;
        let bottleneck = if res.entropy > 80.0 {
            Bottleneck::Entropy
        } else if res.energy < 10.0 {
            Bottleneck::Energy
        } else if res.matter < 10.0 {
            Bottleneck::Matter
        } else if res.knowledge < 10.0 {
            Bottleneck::Knowledge
        } else if res.organization < 5.0 {
            Bottleneck::Organization
        } else {
            Bottleneck::Stable
        };
        self.state.bottleneck = bottleneck;
    }

    fn check_milestones(&mut self) {
        let mut triggered = Vec::new();
        let mut should_trigger_breakthrough = false;
        let mut milestone_logs = Vec::new();

        for milestone in &self.content.milestones {
            if self.state.milestone_done.contains(&milestone.id) {
                continue;
            }

            let t = &milestone.trigger;
            let r = &self.state.resources;
            if r.energy >= t.energy
                && r.matter >= t.matter
                && r.knowledge >= t.knowledge
                && r.organization >= t.organization
            {
                triggered.push(milestone.id.clone());
                if milestone.reward_breakthrough {
                    should_trigger_breakthrough = true;
                }
                milestone_logs.push(format!("达成里程碑: {}", milestone.id));
            }
        }

        for id in triggered {
            self.state.milestone_done.insert(id);
        }

        self.state.logs.extend(milestone_logs);

        if should_trigger_breakthrough {
            self.trigger_breakthrough_choices();
        }

        if self.state.milestone_done.contains("I-03") {
            self.state.stage = 2;
        }
        if self.state.milestone_done.contains("II-03") {
            self.state.stage = 3;
        }
    }

    fn draw_breakthrough_cards(&self, count: usize) -> Vec<Card> {
        let selected_ids: HashSet<_> = self
            .state
            .breakthroughs
            .selected_cards
            .iter()
            .cloned()
            .collect();

        let selected_conflicts: HashSet<String> = self
            .state
            .breakthroughs
            .selected_cards
            .iter()
            .flat_map(|id| {
                self.content
                    .cards
                    .iter()
                    .find(|c| c.id == *id)
                    .map(|c| c.conflicts.clone())
                    .unwrap_or_default()
            })
            .collect();

        let mut pool: Vec<Card> = self
            .content
            .cards
            .iter()
            .filter(|card| {
                card.stage <= self.state.stage
                    && !selected_ids.contains(&card.id)
                    && !card
                        .conflicts
                        .iter()
                        .any(|tag| selected_conflicts.contains(tag))
            })
            .cloned()
            .collect();

        pool.sort_by_key(|c| match c.rarity {
            Rarity::Key => 0,
            Rarity::Rare => 1,
            Rarity::Common => 2,
        });

        pool.into_iter().take(count).collect()
    }

    fn apply_card_effects(&mut self, card: &Card) {
        for effect in &card.effects {
            match effect {
                CardEffect::EnergyRateMult(v) => self.state.rates.energy_per_sec *= *v,
                CardEffect::MatterRateMult(v) => self.state.rates.matter_per_sec *= *v,
                CardEffect::KnowledgeRateMult(v) => self.state.rates.knowledge_per_sec *= *v,
                CardEffect::EntropyReliefFlat(v) => self.state.rates.entropy_relief_per_sec += *v,
                CardEffect::UnlockReroll => {
                    self.state.breakthroughs.unlocked_rerolls += 1;
                    self.state.breakthroughs.rerolls_left += 1;
                }
            }
        }
    }
}

pub fn derive_faction_count_from_selected_cards(selected_cards: &[String]) -> HashMap<String, u32> {
    let mut result = HashMap::new();
    for card_id in selected_cards {
        if card_id.contains("-B") {
            *result.entry("blue".to_string()).or_insert(0) += 1;
        } else if card_id.contains("-R") {
            *result.entry("red".to_string()).or_insert(0) += 1;
        } else if card_id.contains("-G") {
            *result.entry("green".to_string()).or_insert(0) += 1;
        }
    }
    result
}

fn synergy_bonus_mult(count: u32) -> f64 {
    if count >= 4 {
        1.2
    } else if count >= 2 {
        1.1
    } else {
        1.0
    }
}

pub fn default_balanced_template() -> TemplateProfile {
    TemplateProfile {
        id: "balanced".to_string(),
        name: "均衡模板".to_string(),
        energy_mult: 1.0,
        matter_mult: 1.0,
        knowledge_mult: 1.0,
        organization_mult: 1.0,
        entropy_relief_mult: 1.0,
    }
}

pub fn default_templates() -> HashMap<String, TemplateProfile> {
    let mut map = HashMap::new();
    let balanced = default_balanced_template();
    map.insert(balanced.id.clone(), balanced);
    map.insert(
        "growth".to_string(),
        TemplateProfile {
            id: "growth".to_string(),
            name: "增长模板".to_string(),
            energy_mult: 1.2,
            matter_mult: 1.2,
            knowledge_mult: 1.1,
            organization_mult: 0.9,
            entropy_relief_mult: 0.8,
        },
    );
    map.insert(
        "entropy_guard".to_string(),
        TemplateProfile {
            id: "entropy_guard".to_string(),
            name: "熵压防护".to_string(),
            energy_mult: 0.9,
            matter_mult: 0.9,
            knowledge_mult: 0.95,
            organization_mult: 1.0,
            entropy_relief_mult: 1.4,
        },
    );
    map
}

pub fn default_queue_policy() -> QueuePolicyConfig {
    QueuePolicyConfig {
        enabled: true,
        entropy_high: 72.0,
        entropy_low: 35.0,
        growth_energy_floor: 60.0,
        growth_matter_floor: 45.0,
        decision_cooldown_secs: 20,
        last_decision_at: 0,
    }
}

fn validate_template(template: &TemplateProfile) -> Result<(), String> {
    if template.id.trim().is_empty() {
        return Err("模板 id 不能为空".to_string());
    }
    if template.name.trim().is_empty() {
        return Err("模板名称不能为空".to_string());
    }
    if template.id.contains(',')
        || template.id.contains(';')
        || template.name.contains(',')
        || template.name.contains(';')
    {
        return Err("模板 id/名称不能包含 ',' 或 ';'".to_string());
    }
    for (field, value) in [
        ("energy_mult", template.energy_mult),
        ("matter_mult", template.matter_mult),
        ("knowledge_mult", template.knowledge_mult),
        ("organization_mult", template.organization_mult),
        ("entropy_relief_mult", template.entropy_relief_mult),
    ] {
        if !value.is_finite() || !(0.2..=3.0).contains(&value) {
            return Err(format!("模板字段 {field} 非法，范围应在 [0.2, 3.0]"));
        }
    }
    Ok(())
}

fn validate_queue_policy(policy: &QueuePolicyConfig) -> Result<(), String> {
    if !(10.0..=150.0).contains(&policy.entropy_high) {
        return Err("队列策略 entropy_high 范围应在 [10,150]".to_string());
    }
    if !(0.0..=100.0).contains(&policy.entropy_low) {
        return Err("队列策略 entropy_low 范围应在 [0,100]".to_string());
    }
    if policy.entropy_low >= policy.entropy_high {
        return Err("队列策略要求 entropy_low < entropy_high".to_string());
    }
    if !(0.0..=300.0).contains(&policy.growth_energy_floor) {
        return Err("队列策略 growth_energy_floor 范围应在 [0,300]".to_string());
    }
    if !(0.0..=300.0).contains(&policy.growth_matter_floor) {
        return Err("队列策略 growth_matter_floor 范围应在 [0,300]".to_string());
    }
    if !(1..=300).contains(&policy.decision_cooldown_secs) {
        return Err("队列策略 decision_cooldown_secs 范围应在 [1,300]".to_string());
    }
    Ok(())
}

fn stage_three_event_templates() -> [StageThreeEventTemplate; 12] {
    [
        StageThreeEventTemplate {
            id: "E-III-01",
            name: "局部失稳",
            risk_threshold: 35.0,
            risk_drop: 8.0,
            energy_delta: -8.0,
            matter_delta: -6.0,
            knowledge_delta: 3.0,
            organization_delta: 2.0,
            entropy_delta: 4.0,
            entropy_relief_delta: 0.0,
            reward_breakthrough: true,
        },
        StageThreeEventTemplate {
            id: "E-III-02",
            name: "紧急维护窗",
            risk_threshold: 38.0,
            risk_drop: 10.0,
            energy_delta: -6.0,
            matter_delta: -4.0,
            knowledge_delta: 0.0,
            organization_delta: 0.0,
            entropy_delta: -3.0,
            entropy_relief_delta: 0.01,
            reward_breakthrough: false,
        },
        StageThreeEventTemplate {
            id: "E-III-03",
            name: "灰度试验",
            risk_threshold: 42.0,
            risk_drop: 7.0,
            energy_delta: -3.0,
            matter_delta: -2.0,
            knowledge_delta: 6.0,
            organization_delta: 1.0,
            entropy_delta: 2.0,
            entropy_relief_delta: 0.0,
            reward_breakthrough: false,
        },
        StageThreeEventTemplate {
            id: "E-III-04",
            name: "链路拥堵",
            risk_threshold: 45.0,
            risk_drop: 9.0,
            energy_delta: -10.0,
            matter_delta: -8.0,
            knowledge_delta: 0.0,
            organization_delta: -2.0,
            entropy_delta: 5.0,
            entropy_relief_delta: 0.0,
            reward_breakthrough: true,
        },
        StageThreeEventTemplate {
            id: "E-III-05",
            name: "策略复盘",
            risk_threshold: 48.0,
            risk_drop: 11.0,
            energy_delta: 0.0,
            matter_delta: 0.0,
            knowledge_delta: 8.0,
            organization_delta: 4.0,
            entropy_delta: -2.0,
            entropy_relief_delta: 0.005,
            reward_breakthrough: false,
        },
        StageThreeEventTemplate {
            id: "E-III-06",
            name: "供应中断",
            risk_threshold: 52.0,
            risk_drop: 8.0,
            energy_delta: -12.0,
            matter_delta: -14.0,
            knowledge_delta: 0.0,
            organization_delta: -3.0,
            entropy_delta: 6.0,
            entropy_relief_delta: -0.005,
            reward_breakthrough: false,
        },
        StageThreeEventTemplate {
            id: "E-III-07",
            name: "跨域协同",
            risk_threshold: 56.0,
            risk_drop: 12.0,
            energy_delta: 6.0,
            matter_delta: 5.0,
            knowledge_delta: 4.0,
            organization_delta: 6.0,
            entropy_delta: -3.0,
            entropy_relief_delta: 0.01,
            reward_breakthrough: true,
        },
        StageThreeEventTemplate {
            id: "E-III-08",
            name: "审计风暴",
            risk_threshold: 60.0,
            risk_drop: 9.0,
            energy_delta: -7.0,
            matter_delta: -7.0,
            knowledge_delta: -2.0,
            organization_delta: -4.0,
            entropy_delta: 5.0,
            entropy_relief_delta: 0.0,
            reward_breakthrough: false,
        },
        StageThreeEventTemplate {
            id: "E-III-09",
            name: "快速迭代",
            risk_threshold: 65.0,
            risk_drop: 10.0,
            energy_delta: 4.0,
            matter_delta: 4.0,
            knowledge_delta: 10.0,
            organization_delta: 2.0,
            entropy_delta: 3.0,
            entropy_relief_delta: 0.0,
            reward_breakthrough: true,
        },
        StageThreeEventTemplate {
            id: "E-III-10",
            name: "舆情波动",
            risk_threshold: 70.0,
            risk_drop: 11.0,
            energy_delta: -9.0,
            matter_delta: -5.0,
            knowledge_delta: 0.0,
            organization_delta: -6.0,
            entropy_delta: 4.0,
            entropy_relief_delta: 0.0,
            reward_breakthrough: false,
        },
        StageThreeEventTemplate {
            id: "E-III-11",
            name: "自动化修复",
            risk_threshold: 75.0,
            risk_drop: 14.0,
            energy_delta: 3.0,
            matter_delta: 3.0,
            knowledge_delta: 5.0,
            organization_delta: 8.0,
            entropy_delta: -6.0,
            entropy_relief_delta: 0.015,
            reward_breakthrough: true,
        },
        StageThreeEventTemplate {
            id: "E-III-12",
            name: "系统震荡",
            risk_threshold: 80.0,
            risk_drop: 12.0,
            energy_delta: -15.0,
            matter_delta: -12.0,
            knowledge_delta: -4.0,
            organization_delta: -4.0,
            entropy_delta: 8.0,
            entropy_relief_delta: -0.01,
            reward_breakthrough: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use crate::content::Content;
    use crate::script::Rule;

    use super::{Game, TemplateProfile};

    #[test]
    fn should_trigger_milestones_and_breakthrough() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.tick(120);
        assert!(game.state.milestone_done.contains("I-01"));

        while !game.state.milestone_done.contains("I-02") {
            game.tick(10);
        }

        assert!(!game.state.breakthroughs.pending_choices.is_empty());
    }

    #[test]
    fn should_support_evolution_reset_with_card_persistence() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.tick(300);
        if game.state.breakthroughs.pending_choices.is_empty() {
            game.trigger_breakthrough_choices();
        }
        let pick = game.state.breakthroughs.pending_choices[0].clone();
        game.choose_breakthrough(&pick).expect("选择突破失败");

        let selected_before = game.state.breakthroughs.selected_cards.clone();
        game.apply_offline_seconds(1000);
        game.evolution_reset();

        assert_eq!(selected_before, game.state.breakthroughs.selected_cards);
        assert!(game.state.resources.energy <= 5.0);
        assert!(game.state.offline_pool.seconds <= 500);
    }

    #[test]
    fn should_filter_conflict_cards() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.state.stage = 1;
        game.state.breakthroughs.selected_cards = vec!["I-G02".to_string()];

        game.trigger_breakthrough_choices();

        assert!(
            game.state
                .breakthroughs
                .pending_choices
                .iter()
                .all(|id| id != "I-R04")
        );
    }

    #[test]
    fn should_switch_template_and_apply_multiplier() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.set_active_template("growth").expect("切换模板失败");

        let energy_before = game.state.resources.energy;
        game.tick(1);

        assert!(game.state.resources.energy > energy_before + 1.0);
        assert_eq!(game.state.active_template_id, "growth");
    }

    #[test]
    fn should_support_template_upsert_and_remove() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.upsert_template(TemplateProfile {
            id: "custom_1".to_string(),
            name: "自定义模板".to_string(),
            energy_mult: 1.1,
            matter_mult: 1.0,
            knowledge_mult: 1.0,
            organization_mult: 1.0,
            entropy_relief_mult: 1.1,
        })
        .expect("更新模板失败");

        game.set_active_template("custom_1").expect("切换模板失败");
        assert_eq!(game.state.active_template_id, "custom_1");

        game.set_active_template("balanced").expect("切换模板失败");
        game.remove_template("custom_1").expect("删除模板失败");
        assert!(
            !game
                .list_templates()
                .iter()
                .any(|template| template.id == "custom_1")
        );
    }

    #[test]
    fn should_enforce_slot_limit() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");

        for _ in 0..game.slot_capacity() {
            game.trigger_breakthrough_choices();
            let pick = game
                .state
                .breakthroughs
                .pending_choices
                .first()
                .cloned()
                .expect("缺少突破候选");
            game.choose_breakthrough(&pick).expect("选择突破失败");
        }

        game.trigger_breakthrough_choices();
        let pick = game
            .state
            .breakthroughs
            .pending_choices
            .first()
            .cloned()
            .expect("缺少突破候选");
        let err = game
            .choose_breakthrough(&pick)
            .expect_err("应当因为槽位满而失败");
        assert!(err.contains("槽位已满"));
    }

    #[test]
    fn should_apply_synergy_multiplier() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.state.card_faction_count.insert("red".to_string(), 2);

        let mult = game.current_production_multipliers();
        assert!(mult.energy_mult > 1.0);
        assert!(mult.matter_mult > 1.0);
    }

    #[test]
    fn should_enqueue_and_run_template_queue() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.enqueue_template_switch("growth").expect("入队失败");
        assert_eq!(game.state.active_template_id, "balanced");

        game.tick(1);
        assert_eq!(game.state.active_template_id, "growth");
        assert!(game.state.action_queue.is_empty());
    }

    #[test]
    fn should_enqueue_and_run_focus_growth_queue() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.state.queue_policy.enabled = false;
        let before_energy_rate = game.state.rates.energy_per_sec;
        let before_matter_rate = game.state.rates.matter_per_sec;

        game.enqueue_focus_growth();
        game.tick(1);

        assert!(game.state.rates.energy_per_sec > before_energy_rate);
        assert!(game.state.rates.matter_per_sec > before_matter_rate);
        assert!(game.state.action_queue.is_empty());
    }

    #[test]
    fn should_pause_queue_when_breakthrough_pending() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.enqueue_template_switch("growth").expect("入队失败");
        game.state.breakthroughs.pending_choices = vec!["I-B01".to_string()];

        game.tick(1);

        assert_eq!(game.state.active_template_id, "balanced");
        assert_eq!(game.state.action_queue.len(), 1);
    }

    #[test]
    fn should_enqueue_entropy_guard_by_queue_policy() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.state.active_template_id = "growth".to_string();
        game.state.resources.entropy = 90.0;

        game.tick(1);

        assert!(game
            .state
            .action_queue
            .iter()
            .any(|action| matches!(&action.kind, super::QueueActionKind::SetTemplate(target) if target == "entropy_guard")));
    }

    #[test]
    fn should_update_queue_policy() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        let mut policy = game.get_queue_policy();
        policy.enabled = false;
        policy.entropy_high = 80.0;
        policy.entropy_low = 25.0;
        game.update_queue_policy(policy.clone())
            .expect("更新策略失败");

        let current = game.get_queue_policy();
        assert!(!current.enabled);
        assert_eq!(current.entropy_high, 80.0);
        assert_eq!(current.entropy_low, 25.0);
    }

    #[test]
    fn should_enqueue_template_by_script_action() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.state.queue_policy.enabled = false;
        game.register_script(Rule {
            id: "script_queue_template".to_string(),
            condition: crate::script::Condition {
                metric: crate::script::Metric::Entropy,
                op: crate::script::Operator::Gt,
                value: 1.0,
            },
            action: "queue_template:entropy_guard".to_string(),
            cooldown_secs: 1,
            debounce_secs: 1,
        });

        game.tick(1);

        assert!(game
            .state
            .action_queue
            .iter()
            .any(|action| matches!(&action.kind, super::QueueActionKind::SetTemplate(target) if target == "entropy_guard")));
    }

    #[test]
    fn should_enqueue_focus_relief_by_script_action() {
        let mut game = Game::new(Content::stage_one_minimal()).expect("游戏初始化失败");
        game.state.queue_policy.enabled = false;
        game.register_script(Rule {
            id: "script_queue_focus_relief".to_string(),
            condition: crate::script::Condition {
                metric: crate::script::Metric::Entropy,
                op: crate::script::Operator::Gt,
                value: 1.0,
            },
            action: "queue_focus_relief".to_string(),
            cooldown_secs: 1,
            debounce_secs: 1,
        });

        game.tick(1);

        assert!(
            game.state
                .action_queue
                .iter()
                .any(|action| matches!(&action.kind, super::QueueActionKind::FocusRelief))
        );
    }

    #[test]
    fn should_enter_stage_three_after_stage_two_milestone() {
        let mut game = Game::new(Content::stage_one_two_full()).expect("游戏初始化失败");
        game.state.resources.energy = 320.0;
        game.state.resources.matter = 300.0;
        game.state.resources.knowledge = 240.0;
        game.state.resources.organization = 130.0;

        game.check_milestones();

        assert_eq!(game.state.stage, 3);
        assert!(game.state.milestone_done.contains("II-03"));
    }

    #[test]
    fn should_trigger_stage_three_event_when_risk_is_high() {
        let mut game = Game::new(Content::stage_one_two_full()).expect("游戏初始化失败");
        game.state.stage = 3;
        game.state.elapsed_seconds = 100;
        game.state.risk_pressure = 90.0;

        game.trigger_stage_three_event_if_needed();

        assert!(game.state.pending_event.is_some());
        assert!(game.state.last_event_at > 0);
        assert_eq!(game.state.event_history.len(), 0);
    }

    #[test]
    fn should_resolve_stage_three_event_and_record_history() {
        let mut game = Game::new(Content::stage_one_two_full()).expect("游戏初始化失败");
        game.state.stage = 3;
        game.state.elapsed_seconds = 100;
        game.state.risk_pressure = 90.0;
        game.trigger_stage_three_event_if_needed();

        game.resolve_stage_three_event("stabilize")
            .expect("事件处理失败");

        assert!(game.state.pending_event.is_none());
        assert_eq!(game.state.event_history.len(), 1);
        assert!(game.state.event_history[0].contains("稳态处理"));
        assert!(game.state.risk_pressure < 90.0);
    }

    #[test]
    fn should_support_contain_strategy_for_stage_three_event() {
        let mut game = Game::new(Content::stage_one_two_full()).expect("游戏初始化失败");
        game.state.stage = 3;
        game.state.elapsed_seconds = 100;
        game.state.risk_pressure = 90.0;
        game.trigger_stage_three_event_if_needed();

        let risk_before = game.state.risk_pressure;
        game.resolve_stage_three_event("contain")
            .expect("事件处理失败");

        assert!(game.state.pending_event.is_none());
        assert_eq!(game.state.event_history.len(), 1);
        assert!(game.state.event_history[0].contains("隔离处置"));
        assert!(game.state.risk_pressure < risk_before);
    }
}
