/*
 * @Description: '《代谢奇点》脚本规则引擎最小实现（条件/冷却/去抖/日志动作）'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 16:24:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-12 16:39:00
 */

use crate::game::ResourceState;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum Metric {
    Energy,
    Matter,
    Knowledge,
    Organization,
    Entropy,
}

#[derive(Debug, Clone)]
pub enum Operator {
    Gt,
    Lt,
}

#[derive(Debug, Clone)]
pub struct Condition {
    pub metric: Metric,
    pub op: Operator,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub condition: Condition,
    pub action: String,
    pub cooldown_secs: u64,
    pub debounce_secs: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptEngine {
    last_fire_at: HashMap<String, u64>,
}

impl ScriptEngine {
    pub fn evaluate(
        &mut self,
        rules: &[Rule],
        resources: &ResourceState,
        now_seconds: u64,
    ) -> Vec<String> {
        let mut actions = Vec::new();

        for rule in rules {
            if !self.is_condition_match(&rule.condition, resources) {
                continue;
            }

            let last = self.last_fire_at.get(&rule.id).copied().unwrap_or(0);
            let gap = now_seconds.saturating_sub(last);
            let threshold = rule.cooldown_secs.max(rule.debounce_secs);
            if last != 0 && gap < threshold {
                continue;
            }

            self.last_fire_at.insert(rule.id.clone(), now_seconds);
            actions.push(rule.action.clone());
        }

        actions
    }

    fn is_condition_match(&self, cond: &Condition, res: &ResourceState) -> bool {
        let value = match cond.metric {
            Metric::Energy => res.energy,
            Metric::Matter => res.matter,
            Metric::Knowledge => res.knowledge,
            Metric::Organization => res.organization,
            Metric::Entropy => res.entropy,
        };

        match cond.op {
            Operator::Gt => value > cond.value,
            Operator::Lt => value < cond.value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Condition, Metric, Operator, Rule, ScriptEngine};
    use crate::game::ResourceState;

    #[test]
    fn should_apply_cooldown_and_debounce() {
        let mut engine = ScriptEngine::default();
        let rules = vec![Rule {
            id: "r1".to_string(),
            condition: Condition {
                metric: Metric::Entropy,
                op: Operator::Gt,
                value: 60.0,
            },
            action: "focus_relief".to_string(),
            cooldown_secs: 10,
            debounce_secs: 5,
        }];

        let res = ResourceState {
            energy: 50.0,
            matter: 50.0,
            knowledge: 20.0,
            organization: 10.0,
            entropy: 70.0,
        };

        let first = engine.evaluate(&rules, &res, 100);
        assert_eq!(first, vec!["focus_relief"]);

        let second = engine.evaluate(&rules, &res, 104);
        assert!(second.is_empty());

        let third = engine.evaluate(&rules, &res, 111);
        assert_eq!(third, vec!["focus_relief"]);
    }
}
