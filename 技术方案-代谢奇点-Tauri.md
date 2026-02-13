/*
 * @Description: ‘《代谢奇点》技术方案（Tauri：前端UI + Rust壳，正式开发用）’
 * @Version: 1.0
 * @Autor:'zhanglin'
 * @Date: 2026-02-12 00:00:00
 * @LastEditors: 'zhanglin'
 * @LastEditTime: 2026-02-12 00:00:00
 */

# 《代谢奇点》技术方案（Tauri：前端 UI + Rust 壳）

适用范围：Windows 单机桌面版（低打扰常驻、小窗、托盘、离线结算、可通关 1.0）  
上游文档：`GDD-代谢奇点-正式版.md`、`GDD-附录/阶段里程碑表-7阶段全表.md`、`GDD-附录/突破牌库附录-120张全表.md`、`开发流程-代谢奇点.md`

## 1. 方案目标（工程可落地）

- 低打扰：UI 低刷新、模拟与渲染解耦、后台资源占用可控。
- 数据驱动：里程碑/牌库/制度树/模组均以数据表描述，便于平衡与迭代。
- 可解释：瓶颈解释器与阻塞提示在“系统层”有可复现依据。
- 可回滚：存档自动备份 + 版本迁移 + 可复现 RNG（同种子同结果）。

## 2. 总体架构（建议）

建议采用“Rust 为权威状态源（Authoritative State），前端为展示与输入”的结构：

- Rust（`src-tauri`）：模拟引擎、存档/迁移、RNG、脚本执行/验证、数据加载与校验、后台 tick、系统集成（托盘/窗口）。
- 前端（WebView UI）：状态展示、编辑脚本与模板、突破选择、统计图表、设置面板。

通信方式：

- UI → Rust：`tauri::command`（请求/操作）  
- Rust → UI：事件推送（状态更新、日志、提示、成就/通关）

关键原则：

- UI 不直接“算”核心状态，只发意图（例如“选了哪张突破”“切哪个模板”“调整优先级”）。
- Rust 内部状态变更可复现、可测试、可序列化；UI 只渲染快照。

## 3. 模块拆分（Rust）

建议的模块边界（便于按 Gate 推进）：

1) `core::model`
   - `GameState`：全局状态（阶段、资源、速率、模块等级、突破已选、制度、脚本、离线、统计摘要）
   - `SettingsState`：用户设置（静音、离线策略、小窗模式、UI 刷新策略）

2) `core::sim`
   - `tick(dt)`：模拟推进（1s 或可配置）
   - 产出/转换/维护/吞吐/熵压计算
   - 阶段推进判定、里程碑触发

3) `core::bottleneck`
   - 瓶颈枚举与判定（净速率/溢出/吞吐/熵压等）
   - 解释输出结构：`{ bottleneck, contributors[], suggestions[] }`

4) `content`
   - 读取并校验：里程碑、卡牌、制度树、模组
   - 统一 ID 规范、引用完整性、冲突组校验

5) `core::cards`
   - 抽牌：权重、冲突过滤、重抽规则、随机种子
   - 已选牌的效果装配（rule modifiers）

6) `core::script`
   - 规则 DSL 解析（或 JSON 规则树）
   - 执行引擎（每 5s 评估一次、冷却、去抖）
   - 动作集合（focus/priority/toggle/template/queue/reserve）
   - 死循环/振荡保护（触发频率限制、冲突检测）

7) `persistence`
   - 存档读写（JSON/SQLite 二选一；建议先 JSON）
   - 自动保存与滚动备份（保留 3 个）
   - 迁移器（`saveVersion` → 当前版本）
   - 崩溃恢复（最近一次自动备份）

8) `platform`
   - 托盘菜单、窗口创建/切换（主窗/小窗）
   - 不抢焦点/置顶/透明/锁定位置（若 Tauri API/插件支持）
   - 系统通知（可选，默认关闭或极克制）

## 4. 模块拆分（前端）

建议前端以“面板驱动 + 快照渲染”为主：

- `state`：仅存 UI 状态（当前页、筛选、编辑中的脚本文本等）+ Rust 快照缓存
- `api`：封装调用 Rust command（`invoke`）与事件订阅
- `views`：资源面板、突破面板、脚本面板、制度面板、里程碑、统计、设置
- `components`：指标卡、占比条、规则编辑器、卡牌选择器、日志面板

刷新策略：

- 角落小窗：2fps（或仅事件驱动）
- 主窗口：10fps（或事件驱动 + 变更批处理）

## 5. 数据驱动内容（Schema 建议）

### 5.1 卡牌（cards）

建议字段（与附录表兼容）：

- `id: string`（如 `III-R04`）
- `name: string`
- `stage: 1..7`
- `faction: blue|red|green|end_a|end_b|end_c`
- `rarity: common|rare|key`
- `tags: string[]`
- `conflicts: string[]`（冲突标签或冲突组）
- `prereq: Expr`（条件表达式：阶段、已选、指标门槛等）
- `effects: Effect[]`（规则改写/加成/解锁动作）

`Effect` 设计建议：

- `AddMultiplier(target, value, condition?)`
- `ModifyRule(ruleId, params)`
- `UnlockAction(actionId)`
- `SetSoftcap(params)`
- `SetRngWeightMod(params)`（抽牌倾向）

> 关键：不要把效果写成自由文本；用结构化 effect，才能校验与测试。

### 5.2 里程碑（milestones）

- `id`（如 `V-08`）
- `stage`
- `kind: unlock|breakthrough|reset_hint|event`
- `condition: Expr`
- `rewards: Reward[]`（解锁、触发突破、开放系统）
- `hint: string`（用于 UI 引导，可选）

### 5.3 制度树（institutions）

- `id`
- `name`
- `cost`
- `requires: string[]`
- `exclusiveGroup?: string`
- `effects: Effect[]`

### 5.4 宇宙模组（modifiers）

- `id`
- `name`
- `conflicts?: string[]`
- `effects: Effect[]`

## 6. RNG 与可复现（必须先定）

### 6.1 需求

- 给定存档快照 + 种子 + 操作序列，抽牌结果必须可复现。
- UI 展示“随机性”时，必须避免多次渲染导致 RNG 消耗不一致。

### 6.2 实现建议

- Rust 维护一个 `RngState`（包含算法、seed、counter）。
- 抽牌使用“专用 RNG 流”（例如按用途分流：`rng_cards`, `rng_events`），避免互相污染。
- 所有 RNG 消耗点集中在 Rust 内（command/事件触发点），UI 不触碰 RNG。

## 7. 脚本系统（实现策略）

### 7.1 解析方案建议

优先方案：UI 编辑文本 DSL，但保存为“解析后的 AST（JSON）+ 原文”：

- `script.text`：用户可读
- `script.ast`：Rust 执行
- `script.errors`：解析错误与定位（行列号）

### 7.2 执行模型

- 每 5 秒评估一次（可配置），对每条规则：
  - 若条件满足且冷却到期：执行动作序列
  - 记录触发日志（用于可解释性与调参）
- 默认启用去抖：同一规则短时间重复触发将被抑制，并提示“抖动”

### 7.3 安全边界

- 禁止任意执行（不允许用户写 Rust/JS 代码）
- 条件与动作集合固定；参数范围校验（0..100、阈值 0..1 等）

## 8. 离线结算与加速池（实现点）

### 8.1 离线结算

- 存档写入 `lastActiveAt`
- 启动/恢复时计算 `offlineSeconds`
- 分段结算（例如每 60s 一段），避免大 dt 导致数值不稳定

### 8.2 加速池

- 离线累积池（上限）
- 在线消耗策略：
  - 连续 2x：每 tick 消耗池
  - 按需 5→10：以定时器/状态机控制
- 重置时按比例保留（进化/制度不同）

## 9. 存档策略（推荐先 JSON）

### 9.1 JSON vs SQLite

- JSON 优点：实现快、可导出/导入直观、易调试；缺点：大存档性能一般。
- SQLite 优点：结构化、增量写入；缺点：实现与迁移更重。

建议：1.0 先 JSON（配合备份与压缩），后期需要统计/回放再迁 SQLite。

### 9.2 必要字段

- `saveVersion`
- `gameState`（阶段、资源、模块、牌、制度、脚本、队列、离线、加速池）
- `rngState`
- `createdAt/updatedAt/lastActiveAt`

## 10. Windows 桌面集成（Tauri 关注点）

### 10.1 托盘

- 托盘菜单：打开主窗/切换小窗/切模板/静默/退出
- 托盘常驻策略：关闭窗口默认隐藏到托盘（可设置为真退出）

### 10.2 小窗（角落模式）

目标能力：

- 置顶（可选）
- 不抢焦点（尽量）
- 低刷新
- 可锁定位置/透明度

实现说明：不同 Tauri 版本与插件能力不同，建议先在 Gate 0 做“能力探测与降级策略”：

- 若无法做到“不抢焦点”：至少保证小窗不主动弹出，且支持一键隐藏。
- 若无法透明：用极简暗色背景代替。

## 11. 性能与节流（必须工程化）

- 模拟 tick 与 UI 渲染分离：tick 1s，UI 更新批处理（例如 200–500ms 汇总一次）。
- 前端渲染只渲染“快照差量”（或至少避免全量重绘）。
- 日志队列限长（例如 5000 条）并分级（进度/事件/调试）。

建议在 Gate 1 就加入基础性能监控（仅本地）：

- tick 耗时、UI 推送频率、渲染耗时（前端 performance API）

## 12. 测试策略（按 Gate）

必须做的自动化测试（Rust 优先）：

- 公式：effMult、throughputMult、软上限、成本递增
- 抽牌：冲突过滤、权重、重抽、同种子可复现
- 脚本：解析、冷却、去抖、动作边界
- 存档：读写一致性、迁移、离线结算
- 重置：进化/制度重置前后状态保持

前端测试（可选但建议）：

- 关键面板渲染（快照）
- 脚本编辑器的错误定位与提示

## 13. 目录结构建议（项目生成时对齐）

建议把“设计数据”直接纳入仓库：

- `docs/`：GDD 与附录（你当前已有这些 md）
- `content/`：`cards.json`、`milestones.json`、`institutions.json`、`modifiers.json`
- `src-tauri/`：Rust 核心
- `src/`：前端 UI

## 14. Gate 0 开工清单（你现在最需要补齐的技术细节）

- 明确：内容数据文件放在哪里（`content/`），运行时如何加载（打包为资源/或随安装目录）。
- 明确：RNG 算法与分流策略（cards/events 分流）。
- 明确：脚本 DSL 与 AST（字段、错误定位、执行频率与冷却）。
- 明确：窗口能力与降级策略（置顶/透明/不抢焦点是否能做到）。

