/*
 * @Description: '《代谢奇点》Tauri 桌面层命令：Gate1 会话交互与快照输出'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 17:18:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-13 16:25:00
 */

use metabolic_singularity::content::{Card, CardEffect, Content, Faction, Rarity};
use metabolic_singularity::game::{
    Bottleneck, Game, PendingEventState, QueueActionKind, QueuePolicyConfig, TemplateProfile,
};
use metabolic_singularity::script::{Condition, Metric, Operator, Rule};
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
fn init_gate1_session(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|e| format!("获取会话锁失败: {e}"))?;
    *guard = Some(Gate1Session::new()?);
    guard
        .as_ref()
        .map(Gate1Session::snapshot)
        .ok_or_else(|| "会话初始化失败".to_string())
}

#[tauri::command]
fn get_gate1_snapshot(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    with_session(&state, |session| Ok(session.snapshot()))
}

#[tauri::command]
fn run_gate1_ticks(state: State<'_, AppState>, seconds: u64) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        if !session.game.state.breakthroughs.pending_choices.is_empty() {
            return Err("存在待选择突破，请先完成 3 选 1 或重抽".to_string());
        }
        if session.game.state.pending_event.is_some() {
            return Err("存在待处理事件，请先选择事件处理策略".to_string());
        }
        session.game.tick(seconds.max(1));
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn resolve_stage3_event_gate3(
    state: State<'_, AppState>,
    choice: String,
) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.resolve_stage_three_event(&choice)?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn choose_gate1_breakthrough(state: State<'_, AppState>, card_id: String) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.choose_breakthrough(&card_id)?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn reroll_gate1_breakthrough(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.reroll_breakthrough_choices()?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn evolution_reset_gate1(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.evolution_reset();
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn set_active_template_gate2(state: State<'_, AppState>, template_id: String) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.set_active_template(&template_id)?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn upsert_template_gate2(state: State<'_, AppState>, template: UiTemplateInput) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.upsert_template(template.into_profile())?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn remove_template_gate2(state: State<'_, AppState>, template_id: String) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.remove_template(&template_id)?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn enqueue_template_queue_gate2(state: State<'_, AppState>, template_id: String) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.enqueue_template_switch(&template_id)?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn enqueue_focus_growth_queue_gate2(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.enqueue_focus_growth();
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn enqueue_focus_relief_queue_gate2(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.enqueue_focus_relief();
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn remove_queue_action_gate2(state: State<'_, AppState>, action_id: u64) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.remove_queue_action(action_id)?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn run_next_queue_action_gate2(state: State<'_, AppState>) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.run_next_queue_action()?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn update_queue_policy_gate2(
    state: State<'_, AppState>,
    policy: UiQueuePolicyInput,
) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        session.game.update_queue_policy(policy.into_config())?;
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn apply_script_preset_gate2(
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<UiSnapshot, String> {
    with_session(&state, |session| {
        let rules = script_preset_rules(&preset_id)?;
        session.game.state.scripts = rules;
        session
            .game
            .state
            .logs
            .push(format!("脚本模板已应用: {}", preset_id));
        Ok(session.snapshot())
    })
}

#[tauri::command]
fn run_gate1_regression(seconds: u64) -> Result<RegressionReport, String> {
    let mut session = Gate1Session::new()?;
    let target_seconds = if seconds == 0 {
        1800
    } else {
        seconds.clamp(300, 7200)
    };

    let mut reset_count = 0_u32;
    let mut first_reset_at_seconds: Option<u64> = None;
    let mut last_reset_elapsed = 0_u64;
    let mut anomalies = Vec::new();
    let mut highlights = Vec::new();

    for _ in 0..target_seconds {
        if session.game.state.pending_event.is_some() {
            session
                .game
                .resolve_stage_three_event("stabilize")
                .map_err(|e| format!("回归自动处理事件失败: {e}"))?;
            if highlights.len() < 10 {
                highlights.push("自动处理阶段III事件: stabilize".to_string());
            }
        }

        if !session.game.state.breakthroughs.pending_choices.is_empty() {
            let pick = session.game.state.breakthroughs.pending_choices[0].clone();
            session
                .game
                .choose_breakthrough(&pick)
                .map_err(|e| format!("回归自动选牌失败: {e}"))?;
            if highlights.len() < 10 {
                highlights.push(format!("自动选择突破: {pick}"));
            }
        }

        session.game.tick(1);
        detect_regression_anomalies(&session.game, &mut anomalies);

        if session.game.state.stage >= 2
            && session
                .game
                .state
                .elapsed_seconds
                .saturating_sub(last_reset_elapsed)
                >= 30
        {
            session.game.evolution_reset();
            reset_count += 1;
            last_reset_elapsed = session.game.state.elapsed_seconds;
            if first_reset_at_seconds.is_none() {
                first_reset_at_seconds = Some(last_reset_elapsed);
            }
            if highlights.len() < 10 {
                highlights.push(format!("触发进化重置: t={}s", last_reset_elapsed));
            }
        }

        if anomalies.len() >= 8 {
            break;
        }
    }

    if first_reset_at_seconds.is_none() {
        anomalies.push("在回归时长内未完成一次进化重置".to_string());
    }

    if let Some(value) = first_reset_at_seconds {
        if value < 1800 && highlights.len() < 10 {
            highlights.push(format!(
                "首次重置 {}s，快于 30 分钟目标窗口，当前节奏偏快",
                value
            ));
        }
    }

    let pass = anomalies.is_empty()
        && first_reset_at_seconds
            .map(|value| value <= 3600)
            .unwrap_or(false);

    Ok(RegressionReport {
        simulated_seconds: target_seconds,
        elapsed_seconds: session.game.state.elapsed_seconds,
        pass,
        reset_count,
        first_reset_at_seconds,
        final_stage: session.game.state.stage,
        milestone_count: session.game.state.milestone_done.len() as u32,
        selected_card_count: session.game.state.breakthroughs.selected_cards.len() as u32,
        bottleneck: explain_bottleneck(&session.game).0,
        anomalies,
        highlights,
        logs: session.game.state.logs.iter().rev().take(30).cloned().collect(),
    })
}

fn detect_regression_anomalies(game: &Game, anomalies: &mut Vec<String>) {
    let resources = &game.state.resources;

    if !(resources.energy.is_finite()
        && resources.matter.is_finite()
        && resources.knowledge.is_finite()
        && resources.organization.is_finite()
        && resources.entropy.is_finite())
    {
        push_unique(anomalies, "资源出现 NaN/Inf，数值系统异常");
    }

    if resources.energy < 0.0
        || resources.matter < 0.0
        || resources.knowledge < 0.0
        || resources.organization < 0.0
    {
        push_unique(anomalies, "资源出现负值，可能存在状态回退或公式异常");
    }

    if !(0.0..=200.0).contains(&resources.entropy) {
        push_unique(anomalies, "熵压超出约束范围 [0, 200]");
    }

    if game.state.breakthroughs.pending_choices.len() > 3 {
        push_unique(anomalies, "突破候选数超过 3，抽牌约束异常");
    }

    if game.state.stage == 0 || game.state.stage > 7 {
        push_unique(anomalies, "阶段编号越界，状态机异常");
    }

    if !(0.0..=100.0).contains(&game.state.risk_pressure) {
        push_unique(anomalies, "风险值超出约束范围 [0, 100]");
    }
}

fn push_unique(target: &mut Vec<String>, message: &str) {
    if !target.iter().any(|item| item == message) {
        target.push(message.to_string());
    }
}

fn with_session<T>(state: &State<'_, AppState>, op: impl FnOnce(&mut Gate1Session) -> Result<T, String>) -> Result<T, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|e| format!("获取会话锁失败: {e}"))?;

    if guard.is_none() {
        *guard = Some(Gate1Session::new()?);
    }

    let session = guard
        .as_mut()
        .ok_or_else(|| "会话不存在".to_string())?;
    op(session)
}

struct AppState {
    session: Mutex<Option<Gate1Session>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            session: Mutex::new(None),
        }
    }
}

struct Gate1Session {
    game: Game,
}

impl Gate1Session {
    fn new() -> Result<Self, String> {
        let mut game = Game::new(Content::stage_one_two_full())?;
        game.register_script(Rule {
            id: "entropy_guard".to_string(),
            condition: Condition {
                metric: Metric::Entropy,
                op: Operator::Gt,
                value: 55.0,
            },
            action: "focus_relief".to_string(),
            cooldown_secs: 10,
            debounce_secs: 5,
        });
        Ok(Self { game })
    }

    fn snapshot(&self) -> UiSnapshot {
        let (bottleneck, bottleneck_reason) = explain_bottleneck(&self.game);
        let multipliers = self.game.current_production_multipliers();
        let entropy_mult = 1.0 / (1.0 + self.game.state.resources.entropy / 100.0);
        let pending_choices = self
            .game
            .state
            .breakthroughs
            .pending_choices
            .iter()
            .filter_map(|card_id| self.game.content.cards.iter().find(|card| &card.id == card_id))
            .map(UiCardChoice::from_card)
            .collect();
        let pending_event = self
            .game
            .state
            .pending_event
            .as_ref()
            .map(UiPendingEvent::from_state);

        let mut milestones = self
            .game
            .state
            .milestone_done
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        milestones.sort();

        UiSnapshot {
            stage: self.game.state.stage,
            elapsed_seconds: self.game.state.elapsed_seconds,
            milestone_count: self.game.state.milestone_done.len() as u32,
            milestones,
            selected_cards: self.game.state.breakthroughs.selected_cards.clone(),
            pending_choices,
            pending_event,
            rerolls_left: self.game.state.breakthroughs.rerolls_left,
            unlocked_rerolls: self.game.state.breakthroughs.unlocked_rerolls,
            bottleneck,
            bottleneck_reason,
            energy: self.game.state.resources.energy,
            matter: self.game.state.resources.matter,
            knowledge: self.game.state.resources.knowledge,
            organization: self.game.state.resources.organization,
            entropy: self.game.state.resources.entropy,
            net_rates: UiNetRates {
                energy_per_sec: self.game.state.rates.energy_per_sec
                    * entropy_mult
                    * multipliers.energy_mult,
                matter_per_sec: self.game.state.rates.matter_per_sec
                    * entropy_mult
                    * multipliers.matter_mult,
                knowledge_per_sec: self.game.state.rates.knowledge_per_sec
                    * entropy_mult
                    * multipliers.knowledge_mult,
                organization_per_sec: self.game.state.rates.organization_per_sec
                    * entropy_mult
                    * multipliers.organization_mult,
                entropy_delta_per_sec: 0.08
                    + (self.game.state.resources.organization * 0.0003)
                    - self.game.state.rates.entropy_relief_per_sec * multipliers.entropy_relief_mult,
            },
            slot_capacity: self.game.slot_capacity(),
            slot_used: self.game.slot_usage(),
            faction_synergy: self
                .game
                .get_faction_synergy()
                .iter()
                .map(UiFactionSynergy::from_state)
                .collect(),
            queue_actions: self
                .game
                .list_queue_actions()
                .iter()
                .map(UiQueueAction::from_state)
                .collect(),
            queue_policy: UiQueuePolicy::from_config(&self.game.get_queue_policy()),
            script_rule_count: self.game.state.scripts.len(),
            risk_pressure: self.game.state.risk_pressure,
            event_count: self.game.state.event_history.len() as u32,
            last_event: self.game.state.event_history.last().cloned().unwrap_or_default(),
            recent_events: self
                .game
                .state
                .event_history
                .iter()
                .rev()
                .take(8)
                .cloned()
                .collect(),
            active_template_id: self.game.state.active_template_id.clone(),
            templates: self
                .game
                .list_templates()
                .iter()
                .map(UiTemplate::from_profile)
                .collect(),
            offline_seconds: self.game.state.offline_pool.seconds,
            offline_cap_seconds: self.game.state.offline_pool.cap_seconds,
            logs: self.game.state.logs.iter().rev().take(12).cloned().collect(),
        }
    }
}

fn explain_bottleneck(game: &Game) -> (String, String) {
    let resources = &game.state.resources;
    let rates = &game.state.rates;
    let entropy_mult = 1.0 / (1.0 + resources.entropy / 100.0);
    let multipliers = game.current_production_multipliers();

    let bottleneck_text = match game.state.bottleneck {
        Bottleneck::Energy => "能量",
        Bottleneck::Matter => "物质",
        Bottleneck::Knowledge => "知识",
        Bottleneck::Organization => "组织度",
        Bottleneck::Entropy => "熵压",
        Bottleneck::Stable => "稳定",
    }
    .to_string();

    if resources.entropy > 80.0 {
        return (
            bottleneck_text,
            format!(
                "熵压 {:.2} 偏高，增长系数被压制到 {:.3}；优先提高熵缓解（当前 {:.3}/s）。",
                resources.entropy,
                entropy_mult,
                rates.entropy_relief_per_sec * multipliers.entropy_relief_mult
            ),
        );
    }

    if resources.energy >= 499.0
        || resources.matter >= 499.0
        || resources.knowledge >= 499.0
        || resources.organization >= 499.0
    {
        return (
            bottleneck_text,
            "部分资源接近上限（500），继续堆产出收益下降；建议转向短板资源或推进里程碑。"
                .to_string(),
        );
    }

    let reason = match game.state.bottleneck {
        Bottleneck::Energy => format!(
            "能量储备偏低（{:.2}），净速率 {:.3}/s；优先提升能量相关突破或脚本策略。",
            resources.energy,
            rates.energy_per_sec * entropy_mult * multipliers.energy_mult
        ),
        Bottleneck::Matter => format!(
            "物质储备偏低（{:.2}），净速率 {:.3}/s；优先补足物质链路。",
            resources.matter,
            rates.matter_per_sec * entropy_mult * multipliers.matter_mult
        ),
        Bottleneck::Knowledge => format!(
            "知识储备偏低（{:.2}），净速率 {:.3}/s；优先补知识增益。",
            resources.knowledge,
            rates.knowledge_per_sec * entropy_mult * multipliers.knowledge_mult
        ),
        Bottleneck::Organization => format!(
            "组织度偏低（{:.2}），净速率 {:.3}/s；组织不足会拖慢阶段推进。",
            resources.organization,
            rates.organization_per_sec * entropy_mult * multipliers.organization_mult
        ),
        Bottleneck::Entropy => "熵压正在成为主要瓶颈，请优先抑制熵增长。".to_string(),
        Bottleneck::Stable => "当前短板不明显，可继续推进里程碑并准备下一次突破。".to_string(),
    };

    (bottleneck_text, reason)
}

#[derive(serde::Serialize)]
struct UiSnapshot {
    stage: u8,
    elapsed_seconds: u64,
    milestone_count: u32,
    milestones: Vec<String>,
    selected_cards: Vec<String>,
    pending_choices: Vec<UiCardChoice>,
    pending_event: Option<UiPendingEvent>,
    rerolls_left: u32,
    unlocked_rerolls: u32,
    bottleneck: String,
    bottleneck_reason: String,
    energy: f64,
    matter: f64,
    knowledge: f64,
    organization: f64,
    entropy: f64,
    net_rates: UiNetRates,
    slot_capacity: u32,
    slot_used: u32,
    faction_synergy: Vec<UiFactionSynergy>,
    queue_actions: Vec<UiQueueAction>,
    queue_policy: UiQueuePolicy,
    script_rule_count: usize,
    risk_pressure: f64,
    event_count: u32,
    last_event: String,
    recent_events: Vec<String>,
    active_template_id: String,
    templates: Vec<UiTemplate>,
    offline_seconds: u64,
    offline_cap_seconds: u64,
    logs: Vec<String>,
}

#[derive(serde::Serialize)]
struct UiPendingEvent {
    id: String,
    name: String,
    risk_at_trigger: f64,
}

impl UiPendingEvent {
    fn from_state(state: &PendingEventState) -> Self {
        Self {
            id: state.id.clone(),
            name: state.name.clone(),
            risk_at_trigger: state.risk_at_trigger,
        }
    }
}

#[derive(serde::Serialize)]
struct UiTemplate {
    id: String,
    name: String,
    energy_mult: f64,
    matter_mult: f64,
    knowledge_mult: f64,
    organization_mult: f64,
    entropy_relief_mult: f64,
}

impl UiTemplate {
    fn from_profile(profile: &TemplateProfile) -> Self {
        Self {
            id: profile.id.clone(),
            name: profile.name.clone(),
            energy_mult: profile.energy_mult,
            matter_mult: profile.matter_mult,
            knowledge_mult: profile.knowledge_mult,
            organization_mult: profile.organization_mult,
            entropy_relief_mult: profile.entropy_relief_mult,
        }
    }
}

#[derive(serde::Serialize)]
struct UiFactionSynergy {
    faction: String,
    count: u32,
    bonus_mult: f64,
}

#[derive(serde::Serialize)]
struct UiQueueAction {
    id: u64,
    kind: String,
    target: String,
    summary: String,
}

#[derive(serde::Serialize)]
struct UiQueuePolicy {
    enabled: bool,
    entropy_high: f64,
    entropy_low: f64,
    growth_energy_floor: f64,
    growth_matter_floor: f64,
    decision_cooldown_secs: u64,
    last_decision_at: u64,
}

impl UiQueuePolicy {
    fn from_config(config: &QueuePolicyConfig) -> Self {
        Self {
            enabled: config.enabled,
            entropy_high: config.entropy_high,
            entropy_low: config.entropy_low,
            growth_energy_floor: config.growth_energy_floor,
            growth_matter_floor: config.growth_matter_floor,
            decision_cooldown_secs: config.decision_cooldown_secs,
            last_decision_at: config.last_decision_at,
        }
    }
}

impl UiQueueAction {
    fn from_state(state: &metabolic_singularity::game::QueueAction) -> Self {
        match &state.kind {
            QueueActionKind::SetTemplate(template_id) => Self {
                id: state.id,
                kind: "set_template".to_string(),
                target: template_id.clone(),
                summary: format!("切换模板 -> {}", template_id),
            },
            QueueActionKind::FocusGrowth => Self {
                id: state.id,
                kind: "focus_growth".to_string(),
                target: "-".to_string(),
                summary: "执行动作 -> focus_growth".to_string(),
            },
            QueueActionKind::FocusRelief => Self {
                id: state.id,
                kind: "focus_relief".to_string(),
                target: "-".to_string(),
                summary: "执行动作 -> focus_relief".to_string(),
            },
        }
    }
}

impl UiFactionSynergy {
    fn from_state(state: &metabolic_singularity::game::FactionSynergy) -> Self {
        Self {
            faction: faction_key_text(&state.faction).to_string(),
            count: state.count,
            bonus_mult: state.bonus_mult,
        }
    }
}

#[derive(serde::Deserialize)]
struct UiTemplateInput {
    id: String,
    name: String,
    energy_mult: f64,
    matter_mult: f64,
    knowledge_mult: f64,
    organization_mult: f64,
    entropy_relief_mult: f64,
}

impl UiTemplateInput {
    fn into_profile(self) -> TemplateProfile {
        TemplateProfile {
            id: self.id,
            name: self.name,
            energy_mult: self.energy_mult,
            matter_mult: self.matter_mult,
            knowledge_mult: self.knowledge_mult,
            organization_mult: self.organization_mult,
            entropy_relief_mult: self.entropy_relief_mult,
        }
    }
}

#[derive(serde::Deserialize)]
struct UiQueuePolicyInput {
    enabled: bool,
    entropy_high: f64,
    entropy_low: f64,
    growth_energy_floor: f64,
    growth_matter_floor: f64,
    decision_cooldown_secs: u64,
}

impl UiQueuePolicyInput {
    fn into_config(self) -> QueuePolicyConfig {
        QueuePolicyConfig {
            enabled: self.enabled,
            entropy_high: self.entropy_high,
            entropy_low: self.entropy_low,
            growth_energy_floor: self.growth_energy_floor,
            growth_matter_floor: self.growth_matter_floor,
            decision_cooldown_secs: self.decision_cooldown_secs,
            last_decision_at: 0,
        }
    }
}

#[derive(serde::Serialize)]
struct RegressionReport {
    simulated_seconds: u64,
    elapsed_seconds: u64,
    pass: bool,
    reset_count: u32,
    first_reset_at_seconds: Option<u64>,
    final_stage: u8,
    milestone_count: u32,
    selected_card_count: u32,
    bottleneck: String,
    anomalies: Vec<String>,
    highlights: Vec<String>,
    logs: Vec<String>,
}

#[derive(serde::Serialize)]
struct UiNetRates {
    energy_per_sec: f64,
    matter_per_sec: f64,
    knowledge_per_sec: f64,
    organization_per_sec: f64,
    entropy_delta_per_sec: f64,
}

#[derive(serde::Serialize)]
struct UiCardChoice {
    id: String,
    name: String,
    faction: String,
    rarity: String,
    effects: Vec<String>,
}

impl UiCardChoice {
    fn from_card(card: &Card) -> Self {
        Self {
            id: card.id.clone(),
            name: card.name.clone(),
            faction: faction_text(&card.faction).to_string(),
            rarity: rarity_text(&card.rarity).to_string(),
            effects: card.effects.iter().map(effect_text).collect(),
        }
    }
}

fn faction_text(faction: &Faction) -> &'static str {
    match faction {
        Faction::Blue => "蓝",
        Faction::Red => "红",
        Faction::Green => "绿",
    }
}

fn rarity_text(rarity: &Rarity) -> &'static str {
    match rarity {
        Rarity::Common => "普通",
        Rarity::Rare => "稀有",
        Rarity::Key => "关键",
    }
}

fn effect_text(effect: &CardEffect) -> String {
    match effect {
        CardEffect::EnergyRateMult(v) => format!("能量速率 x{v:.2}"),
        CardEffect::MatterRateMult(v) => format!("物质速率 x{v:.2}"),
        CardEffect::KnowledgeRateMult(v) => format!("知识速率 x{v:.2}"),
        CardEffect::EntropyReliefFlat(v) => format!("熵缓解 +{v:.3}/s"),
        CardEffect::UnlockReroll => "解锁 1 次重抽".to_string(),
    }
}

fn faction_key_text(faction_key: &str) -> &str {
    match faction_key {
        "blue" => "蓝",
        "red" => "红",
        "green" => "绿",
        _ => "未知",
    }
}

fn script_preset_rules(preset_id: &str) -> Result<Vec<Rule>, String> {
    let id = preset_id.trim();
    let rules = match id {
        "off" => Vec::new(),
        "balanced_auto" => vec![
            Rule {
                id: "preset_balanced_entropy_high".to_string(),
                condition: Condition {
                    metric: Metric::Entropy,
                    op: Operator::Gt,
                    value: 72.0,
                },
                action: "queue_template:entropy_guard".to_string(),
                cooldown_secs: 20,
                debounce_secs: 8,
            },
            Rule {
                id: "preset_balanced_entropy_low".to_string(),
                condition: Condition {
                    metric: Metric::Entropy,
                    op: Operator::Lt,
                    value: 35.0,
                },
                action: "queue_template:growth".to_string(),
                cooldown_secs: 20,
                debounce_secs: 8,
            },
            Rule {
                id: "preset_balanced_energy_low".to_string(),
                condition: Condition {
                    metric: Metric::Energy,
                    op: Operator::Lt,
                    value: 60.0,
                },
                action: "queue_focus_growth".to_string(),
                cooldown_secs: 15,
                debounce_secs: 6,
            },
        ],
        "relief_priority" => vec![
            Rule {
                id: "preset_relief_entropy_high".to_string(),
                condition: Condition {
                    metric: Metric::Entropy,
                    op: Operator::Gt,
                    value: 60.0,
                },
                action: "queue_focus_relief".to_string(),
                cooldown_secs: 12,
                debounce_secs: 6,
            },
            Rule {
                id: "preset_relief_template_guard".to_string(),
                condition: Condition {
                    metric: Metric::Entropy,
                    op: Operator::Gt,
                    value: 75.0,
                },
                action: "queue_template:entropy_guard".to_string(),
                cooldown_secs: 20,
                debounce_secs: 8,
            },
        ],
        "growth_priority" => vec![
            Rule {
                id: "preset_growth_matter_low".to_string(),
                condition: Condition {
                    metric: Metric::Matter,
                    op: Operator::Lt,
                    value: 55.0,
                },
                action: "queue_focus_growth".to_string(),
                cooldown_secs: 12,
                debounce_secs: 6,
            },
            Rule {
                id: "preset_growth_entropy_low".to_string(),
                condition: Condition {
                    metric: Metric::Entropy,
                    op: Operator::Lt,
                    value: 40.0,
                },
                action: "queue_template:growth".to_string(),
                cooldown_secs: 20,
                debounce_secs: 8,
            },
        ],
        _ => {
            return Err(format!(
                "不支持的脚本模板: {}（可选：off/balanced_auto/relief_priority/growth_priority）",
                id
            ))
        }
    };
    Ok(rules)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            init_gate1_session,
            get_gate1_snapshot,
            run_gate1_ticks,
            resolve_stage3_event_gate3,
            choose_gate1_breakthrough,
            reroll_gate1_breakthrough,
            evolution_reset_gate1,
            set_active_template_gate2,
            upsert_template_gate2,
            remove_template_gate2,
            enqueue_template_queue_gate2,
            enqueue_focus_growth_queue_gate2,
            enqueue_focus_relief_queue_gate2,
            remove_queue_action_gate2,
            run_next_queue_action_gate2,
            update_queue_policy_gate2,
            apply_script_preset_gate2,
            run_gate1_regression
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
