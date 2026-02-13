/*
 * @Description: '《代谢奇点》数据定义与内容加载（里程碑/突破牌/校验报告）'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 16:24:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-13 14:35:00
 */

use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Faction {
    Blue,
    Red,
    Green,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Rare,
    Key,
}

#[derive(Debug, Clone)]
pub struct ResourceThreshold {
    pub energy: f64,
    pub matter: f64,
    pub knowledge: f64,
    pub organization: f64,
}

#[derive(Debug, Clone)]
pub struct Milestone {
    pub id: String,
    pub stage: u8,
    pub trigger: ResourceThreshold,
    pub reward_breakthrough: bool,
    pub hint: String,
}

#[derive(Debug, Clone)]
pub enum CardEffect {
    EnergyRateMult(f64),
    MatterRateMult(f64),
    KnowledgeRateMult(f64),
    EntropyReliefFlat(f64),
    UnlockReroll,
}

#[derive(Debug, Clone)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub stage: u8,
    pub faction: Faction,
    pub rarity: Rarity,
    pub conflicts: Vec<String>,
    pub effects: Vec<CardEffect>,
}

#[derive(Debug, Clone)]
pub struct Content {
    pub milestones: Vec<Milestone>,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone)]
pub struct ContentValidationReport {
    pub milestone_count: usize,
    pub card_count: usize,
    pub stage_one_two_card_count: usize,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl ContentValidationReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

impl Content {
    pub fn validate(&self) -> Result<(), String> {
        let report = self.validation_report(None);
        if report.errors.is_empty() {
            Ok(())
        } else {
            Err(report.errors.join("；"))
        }
    }

    pub fn validation_report(
        &self,
        expected_stage_one_two_cards: Option<usize>,
    ) -> ContentValidationReport {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        let mut milestone_ids = HashSet::new();
        for milestone in &self.milestones {
            if !milestone_ids.insert(milestone.id.clone()) {
                errors.push(format!("里程碑 ID 重复: {}", milestone.id));
            }
            if !(1..=7).contains(&milestone.stage) {
                errors.push(format!("里程碑阶段非法: {}", milestone.id));
            }
        }

        let mut card_ids = HashSet::new();
        let mut conflict_usage: HashMap<String, usize> = HashMap::new();
        for card in &self.cards {
            if !card_ids.insert(card.id.clone()) {
                errors.push(format!("卡牌 ID 重复: {}", card.id));
            }
            if !(1..=7).contains(&card.stage) {
                errors.push(format!("卡牌阶段非法: {}", card.id));
            }
            if card.effects.is_empty() {
                warnings.push(format!("卡牌未配置效果: {}", card.id));
            }
            for tag in &card.conflicts {
                *conflict_usage.entry(tag.clone()).or_insert(0) += 1;
            }
        }

        for (tag, count) in &conflict_usage {
            if *count == 1 {
                warnings.push(format!("冲突组仅出现 1 次: {}", tag));
            }
        }

        if self.cards.is_empty() || self.milestones.is_empty() {
            errors.push("内容数据不能为空".to_string());
        }

        let stage_one_two_card_count = self.cards.iter().filter(|card| card.stage <= 2).count();
        if let Some(expected) = expected_stage_one_two_cards {
            if stage_one_two_card_count != expected {
                errors.push(format!(
                    "阶段 I+II 卡牌数量不匹配，期望 {}，实际 {}",
                    expected, stage_one_two_card_count
                ));
            }
        }

        ContentValidationReport {
            milestone_count: self.milestones.len(),
            card_count: self.cards.len(),
            stage_one_two_card_count,
            errors,
            warnings,
        }
    }

    pub fn stage_one_minimal() -> Self {
        Self {
            milestones: stage_one_milestones(),
            cards: stage_one_cards(),
        }
    }

    pub fn stage_one_two_full() -> Self {
        let mut milestones = stage_one_milestones();
        milestones.extend(stage_two_milestones());

        let mut cards = stage_one_cards();
        cards.extend(stage_two_cards());

        Self { milestones, cards }
    }
}

fn stage_one_milestones() -> Vec<Milestone> {
    vec![
        Milestone {
            id: "I-01".to_string(),
            stage: 1,
            trigger: ResourceThreshold {
                energy: 10.0,
                matter: 5.0,
                knowledge: 0.0,
                organization: 0.0,
            },
            reward_breakthrough: false,
            hint: "先建立能量与物质正净速率".to_string(),
        },
        Milestone {
            id: "I-02".to_string(),
            stage: 1,
            trigger: ResourceThreshold {
                energy: 25.0,
                matter: 20.0,
                knowledge: 8.0,
                organization: 0.0,
            },
            reward_breakthrough: true,
            hint: "知识达到门槛，触发首次突破".to_string(),
        },
        Milestone {
            id: "I-03".to_string(),
            stage: 1,
            trigger: ResourceThreshold {
                energy: 60.0,
                matter: 45.0,
                knowledge: 25.0,
                organization: 8.0,
            },
            reward_breakthrough: true,
            hint: "组织度形成，解锁重置准备".to_string(),
        },
    ]
}

fn stage_two_milestones() -> Vec<Milestone> {
    vec![
        Milestone {
            id: "II-01".to_string(),
            stage: 2,
            trigger: ResourceThreshold {
                energy: 140.0,
                matter: 120.0,
                knowledge: 70.0,
                organization: 20.0,
            },
            reward_breakthrough: true,
            hint: "组织化生产初成，触发阶段 II 突破".to_string(),
        },
        Milestone {
            id: "II-02".to_string(),
            stage: 2,
            trigger: ResourceThreshold {
                energy: 220.0,
                matter: 190.0,
                knowledge: 130.0,
                organization: 55.0,
            },
            reward_breakthrough: true,
            hint: "协同网络成型，突破候选质量提升".to_string(),
        },
        Milestone {
            id: "II-03".to_string(),
            stage: 2,
            trigger: ResourceThreshold {
                energy: 300.0,
                matter: 280.0,
                knowledge: 220.0,
                organization: 120.0,
            },
            reward_breakthrough: true,
            hint: "阶段 II 收束，准备进入风险事件阶段".to_string(),
        },
    ]
}

fn stage_one_cards() -> Vec<Card> {
    vec![
        card(
            "I-B01",
            "闭环代谢",
            1,
            Faction::Blue,
            Rarity::Common,
            vec!["ClosedLoop"],
            vec![CardEffect::KnowledgeRateMult(1.25)],
        ),
        card(
            "I-B03",
            "低耗催化",
            1,
            Faction::Blue,
            Rarity::Rare,
            vec![],
            vec![CardEffect::EntropyReliefFlat(0.03)],
        ),
        card(
            "I-B04",
            "精准分流",
            1,
            Faction::Blue,
            Rarity::Common,
            vec!["Autonomy"],
            vec![CardEffect::UnlockReroll],
        ),
        card(
            "I-R01",
            "快速复制",
            1,
            Faction::Red,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::EnergyRateMult(1.20),
                CardEffect::MatterRateMult(1.20),
            ],
        ),
        card(
            "I-R02",
            "过载雏形",
            1,
            Faction::Red,
            Rarity::Rare,
            vec!["Overdrive"],
            vec![CardEffect::EnergyRateMult(1.35)],
        ),
        card(
            "I-G02",
            "资源回收",
            1,
            Faction::Green,
            Rarity::Common,
            vec!["ConversionLock"],
            vec![CardEffect::KnowledgeRateMult(1.15)],
        ),
        card(
            "I-G03",
            "温和软上限",
            1,
            Faction::Green,
            Rarity::Rare,
            vec![],
            vec![
                CardEffect::MatterRateMult(1.10),
                CardEffect::EntropyReliefFlat(0.01),
            ],
        ),
        card(
            "I-G04",
            "自适应催化",
            1,
            Faction::Green,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::EnergyRateMult(1.10),
                CardEffect::KnowledgeRateMult(1.10),
            ],
        ),
        card(
            "I-R04",
            "吞噬吸收",
            1,
            Faction::Red,
            Rarity::Common,
            vec!["ConversionLock"],
            vec![CardEffect::MatterRateMult(1.18)],
        ),
    ]
}

fn stage_two_cards() -> Vec<Card> {
    vec![
        card(
            "II-B01",
            "并行工坊",
            2,
            Faction::Blue,
            Rarity::Common,
            vec![],
            vec![CardEffect::KnowledgeRateMult(1.18)],
        ),
        card(
            "II-B02",
            "稳定路由",
            2,
            Faction::Blue,
            Rarity::Common,
            vec!["CentralizedControl"],
            vec![CardEffect::EntropyReliefFlat(0.02)],
        ),
        card(
            "II-B03",
            "统一调度",
            2,
            Faction::Blue,
            Rarity::Rare,
            vec!["Autonomy"],
            vec![
                CardEffect::KnowledgeRateMult(1.22),
                CardEffect::EntropyReliefFlat(0.01),
            ],
        ),
        card(
            "II-B04",
            "认知压缩",
            2,
            Faction::Blue,
            Rarity::Rare,
            vec![],
            vec![CardEffect::KnowledgeRateMult(1.30)],
        ),
        card(
            "II-B05",
            "共享规范",
            2,
            Faction::Blue,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::MatterRateMult(1.08),
                CardEffect::KnowledgeRateMult(1.12),
            ],
        ),
        card(
            "II-B06",
            "流程模板",
            2,
            Faction::Blue,
            Rarity::Common,
            vec![],
            vec![CardEffect::UnlockReroll],
        ),
        card(
            "II-B07",
            "语义索引",
            2,
            Faction::Blue,
            Rarity::Common,
            vec!["DataScatter"],
            vec![CardEffect::KnowledgeRateMult(1.16)],
        ),
        card(
            "II-B08",
            "低噪编排",
            2,
            Faction::Blue,
            Rarity::Rare,
            vec![],
            vec![CardEffect::EntropyReliefFlat(0.025)],
        ),
        card(
            "II-B09",
            "结构缓存",
            2,
            Faction::Blue,
            Rarity::Key,
            vec!["VolatileGrowth"],
            vec![
                CardEffect::KnowledgeRateMult(1.28),
                CardEffect::EntropyReliefFlat(0.015),
            ],
        ),
        card(
            "II-R01",
            "工业复制",
            2,
            Faction::Red,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::EnergyRateMult(1.15),
                CardEffect::MatterRateMult(1.15),
            ],
        ),
        card(
            "II-R02",
            "高压注入",
            2,
            Faction::Red,
            Rarity::Rare,
            vec!["GreenStability"],
            vec![CardEffect::EnergyRateMult(1.30)],
        ),
        card(
            "II-R03",
            "极速装配",
            2,
            Faction::Red,
            Rarity::Common,
            vec![],
            vec![CardEffect::MatterRateMult(1.22)],
        ),
        card(
            "II-R04",
            "超频产线",
            2,
            Faction::Red,
            Rarity::Rare,
            vec!["EntropyFirst", "Overdrive"],
            vec![
                CardEffect::EnergyRateMult(1.24),
                CardEffect::MatterRateMult(1.24),
            ],
        ),
        card(
            "II-R05",
            "中心化压榨",
            2,
            Faction::Red,
            Rarity::Common,
            vec!["CentralizedControl"],
            vec![CardEffect::EnergyRateMult(1.18)],
        ),
        card(
            "II-R06",
            "吞吐转移",
            2,
            Faction::Red,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::MatterRateMult(1.17),
                CardEffect::KnowledgeRateMult(1.05),
            ],
        ),
        card(
            "II-R07",
            "快速置换",
            2,
            Faction::Red,
            Rarity::Common,
            vec!["DataScatter"],
            vec![
                CardEffect::EnergyRateMult(1.12),
                CardEffect::MatterRateMult(1.12),
            ],
        ),
        card(
            "II-R08",
            "短链燃烧",
            2,
            Faction::Red,
            Rarity::Rare,
            vec!["EntropyFirst"],
            vec![CardEffect::EnergyRateMult(1.26)],
        ),
        card(
            "II-R09",
            "爆发编译",
            2,
            Faction::Red,
            Rarity::Key,
            vec!["LongTailStability"],
            vec![
                CardEffect::EnergyRateMult(1.22),
                CardEffect::MatterRateMult(1.20),
            ],
        ),
        card(
            "II-G01",
            "维护管线",
            2,
            Faction::Green,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::EntropyReliefFlat(0.02),
                CardEffect::KnowledgeRateMult(1.08),
            ],
        ),
        card(
            "II-G02",
            "低损调节",
            2,
            Faction::Green,
            Rarity::Common,
            vec![],
            vec![CardEffect::EntropyReliefFlat(0.025)],
        ),
        card(
            "II-G03",
            "回收网络",
            2,
            Faction::Green,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::MatterRateMult(1.12),
                CardEffect::KnowledgeRateMult(1.10),
            ],
        ),
        card(
            "II-G04",
            "缓冲阀门",
            2,
            Faction::Green,
            Rarity::Rare,
            vec!["VolatileGrowth"],
            vec![CardEffect::EntropyReliefFlat(0.03)],
        ),
        card(
            "II-G05",
            "冗余结构",
            2,
            Faction::Green,
            Rarity::Common,
            vec![],
            vec![
                CardEffect::KnowledgeRateMult(1.12),
                CardEffect::EntropyReliefFlat(0.01),
            ],
        ),
        card(
            "II-G06",
            "稳态供给",
            2,
            Faction::Green,
            Rarity::Common,
            vec!["GreenStability"],
            vec![
                CardEffect::MatterRateMult(1.10),
                CardEffect::EntropyReliefFlat(0.015),
            ],
        ),
        card(
            "II-G07",
            "熵压旁路",
            2,
            Faction::Green,
            Rarity::Rare,
            vec![],
            vec![CardEffect::EntropyReliefFlat(0.035)],
        ),
        card(
            "II-G08",
            "长尾稳态",
            2,
            Faction::Green,
            Rarity::Rare,
            vec!["LongTailStability"],
            vec![
                CardEffect::KnowledgeRateMult(1.14),
                CardEffect::EntropyReliefFlat(0.02),
            ],
        ),
        card(
            "II-G09",
            "生态闭环",
            2,
            Faction::Green,
            Rarity::Key,
            vec!["ClosedLoop"],
            vec![
                CardEffect::MatterRateMult(1.14),
                CardEffect::KnowledgeRateMult(1.14),
                CardEffect::EntropyReliefFlat(0.02),
            ],
        ),
    ]
}

fn card(
    id: &str,
    name: &str,
    stage: u8,
    faction: Faction,
    rarity: Rarity,
    conflicts: Vec<&str>,
    effects: Vec<CardEffect>,
) -> Card {
    Card {
        id: id.to_string(),
        name: name.to_string(),
        stage,
        faction,
        rarity,
        conflicts: conflicts.into_iter().map(|tag| tag.to_string()).collect(),
        effects,
    }
}

#[cfg(test)]
mod tests {
    use super::Content;

    #[test]
    fn should_build_stage_one_two_with_36_cards() {
        let content = Content::stage_one_two_full();
        let report = content.validation_report(Some(36));

        assert!(report.errors.is_empty());
        assert_eq!(report.stage_one_two_card_count, 36);
        assert!(
            !report
                .warnings
                .iter()
                .any(|warning| warning.contains("ClosedLoop") || warning.contains("Overdrive"))
        );
    }
}
