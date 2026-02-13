/*
 * @Description: '《代谢奇点》Tauri 程序入口'
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 17:18:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-12 17:21:00
 */

// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    metabolic_singularity_tauri_lib::run();
}
