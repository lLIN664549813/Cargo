/*
 * @Description: '《代谢奇点》CLI 演示入口（Gate0/1 最小可运行循环）'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 16:24:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-13 13:20:00
 */

use metabolic_singularity::content::Content;
use metabolic_singularity::game::Game;
use metabolic_singularity::persistence::{CURRENT_SAVE_VERSION, SaveData, SaveManager};
use metabolic_singularity::script::{Condition, Metric, Operator, Rule};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let args = std::env::args().collect::<Vec<String>>();
    if args.get(1).is_some_and(|value| value == "validate-content") {
        return run_content_validation();
    }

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

    game.tick(200);
    if !game.state.breakthroughs.pending_choices.is_empty() {
        let pick = game.state.breakthroughs.pending_choices[0].clone();
        game.choose_breakthrough(&pick)?;
    }

    let save_dir = PathBuf::from("./runtime_save");
    let save_manager = SaveManager::new(&save_dir)?;
    let now = game.state.elapsed_seconds;
    let save_data = SaveData {
        save_version: CURRENT_SAVE_VERSION,
        game_state: game.state.clone(),
        created_at_unix: now,
        updated_at_unix: now,
        last_active_at_unix: now,
    };
    save_manager.save(&save_data)?;

    println!(
        "阶段={} 里程碑={} 突破={} 熵压={:.2}",
        game.state.stage,
        game.state.milestone_done.len(),
        game.state.breakthroughs.selected_cards.len(),
        game.state.resources.entropy
    );
    println!("存档已写入: ./runtime_save/save.json");

    Ok(())
}

fn run_content_validation() -> Result<(), String> {
    let content = Content::stage_one_two_full();
    let report = content.validation_report(Some(36));

    println!(
        "内容校验: 里程碑={} 卡牌总数={} I+II卡牌数={}",
        report.milestone_count, report.card_count, report.stage_one_two_card_count
    );

    if !report.warnings.is_empty() {
        println!("警告:");
        for warning in &report.warnings {
            println!("- {warning}");
        }
    }

    if report.is_ok() {
        println!("校验通过");
        Ok(())
    } else {
        println!("校验失败:");
        for err in &report.errors {
            println!("- {err}");
        }
        Err("内容校验未通过".to_string())
    }
}
