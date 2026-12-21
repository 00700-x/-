# 《幽冥停摆》

基于 **Rust + Bevy 0.15** 开发的水墨国风动作肉鸽游戏（Hades 1/2 架构灵感）。

## 项目结构

```text
crates/
  game_core/          # 零渲染纯逻辑核心（固定 60Hz、可确定性复现 SeededRngSet）
    src/boons/        # 六大神明总池（30 道神敕、prereq DAG、双重/传说/五行共鸣）
    src/combat/       # 5 阶段伤害管线 + Trace、输入缓冲、取消矩阵、4 种法器形态
    src/room/         # 双路线 8 大生态区、45 张手工房模板、RunDirector 调度器
    src/data_loader.rs# RON 配置表加载器（GameData，加载失败 fail-fast 并报行列号）
    src/hex_tree.rs   # 观星台 · 天机卦象星盘（镇山大印 5 节点分支）
    src/dialogue.rs   # 忘川茶肆优先级剧情对话系统（WorldFacts 驱动）
    src/meta.rs       # 命格符盘（容量上限）、人间香火渐进减伤、天劫契
    src/save.rs       # 原子写入版本化 RON 双存档（Schema v2，兼容 v1 迁移）
  game_app/           # Bevy 表现层（宣纸水墨着色器、程序化 WAV 音效、bevy_egui 中文 UI）
    src/plugins/      # 战斗沙盒、水墨 Shader、程序化音效、调试/构筑/星盘面板
    src/vfx_rng.rs    # 与核心逻辑隔离的视觉/音效随机源
assets/data/          # ★ 数据驱动：全部静态内容的唯一数据源
  boons.ron           # 30 道神敕（6 神明 + 双重/传说/五行共鸣）
  rooms.ron           # 45 张房间（Route A 21 + Route B 24，按生态区分组）
  dialogues.ron       # 29 条忘川茶肆对话
  arcana.ron          # 6 张命格符箓
  hex_tree.ron        # 5 个星位
tools/
  data_export/        # 从旧版硬编码构造函数导出 RON 基线（结构升级时可重跑）
  data_validator/     # CI/本地静态数据校验工具（读 RON，校验神敕/房间/对话/符箓/星盘）
docs/
  GDD.md              # 剧情与系统设计文档
```

## 数据驱动说明

所有静态内容（神敕、房间、对话、符箓、星位）均在 `assets/data/*.ron` 中维护，
逻辑代码只负责读取与执行，不再硬编码内容表。修改内容只需编辑对应 RON 文件，
无需改动 Rust 逻辑。

**编译期嵌入**：`game_core::data_loader` 通过 `include_str!` 在编译期把 5 张 RON
表嵌入二进制，运行时不读取任何外部文件。因此 Windows / Linux / Android 行为完全一致，
不存在「Android 上 cwd 不是项目根、APK 内 assets 不是普通文件路径」的加载失败问题。
改完 RON 后**重新编译**即可生效；`data_validator` 会校验磁盘 RON 与嵌入内容一致，
防止改了配置却运行旧二进制。配置写错时启动立即 fail-fast，报出数据源名与行列号。

路径无关性可用冒烟测试验证：
```bash
cargo build -p game_core --example embedded_smoke
cd /tmp && /path/to/target/debug/examples/embedded_smoke   # 应输出 OK
```

## 核心特性

- **双路线 · 八大生态区（45 张手工房间）**
  - **下行 · 闯九幽（Route A，21 室）**：鬼市灯街（黑白无常）→ 奈何血河（河伯化身）→ 枉死城（钟馗试炼）→ 森罗大殿（阎罗天子）
  - **上行 · 登天门（Route B，24 室）**：纸扎荒村（纸嫁衣）→ 雾锁蜀道（雾鹤仙）→ 破败瑶池（堕仙）→ 南天门（天兵统帅）
  - **双线专属杂兵**：下行用纸扎游卒/铜甲夜叉；上行按生态区生成纸扎傀儡（快速贴脸）、雾鹤雏（远程雾弹）、堕仙兵（重甲）、天兵（终局强攻），难度反差明显。
- **六大神明 · 30 道神敕**：雷部天尊（金雷）、司灶神君（火）、四海龙君（水）、山鬼·句芒（木）、后土娘娘（土）、太阴星君（阴月），含跨系双重神敕（`雷火炼殿`、`焦土惊雷`、`覆水成泥`、`地火熔岩`）、传说神敕与五行共鸣。下行神敕门产出雷/火，上行产出水/木/土/月，各线构筑方向收敛。
  - **木系「荆棘缠魂」（阵眼敕）**：奇门阵内敌人被强化束缚（减速更久），并持续被吸取真炁，按稀有度提升效果。
- **四种法器形态**：`判官笔 · 崔府君`、`判官笔 · 钟馗`、`铁扇`、`勾魂锁`。
- **天机卦象星盘（`F3`）**：精英与首领清房奖励星位点，强化「镇山大印」充能、范围、伤害、破甲与回血。
- **忘川茶肆 Hub & 双存档（v2）**：命格符盘、人间香火、天劫契、优先级对话、`save_meta.ron` / `save_run.ron` 原子保存（支持从 v1 自动迁移）。
- **宣纸水墨 Shader + 程序化音效 + Noto Serif CJK 中文字体**。

## 操作说明

| 按键 | 功能 |
| :--- | :--- |
| `WASD` / 方向键 | 移动 |
| `LMB` / `J` | 普攻（判官笔） |
| `RMB` / `K` | 特技（双刃/绝技） |
| `Q` / `E` | 奇门阵（Cast） |
| `Space` / `Shift` | 踏罡冲刺 / 疾跑 |
| `F` | 镇山大印（Hex） |
| `1` / `2` / `3` | 清房后选择出口门 |
| `Tab` | 打开/收起「当前构筑 · 神敕总览」 |
| `F1` | 打开/收起调试面板 |
| `F2` | 手动打开/关闭请神三选一 |
| `F3` | 打开/收起观星台 · 天机卦象星盘 |
| `H` | 切换 Hitbox 显示 |
| `R` | 重置当前房间 |

## 快速开始与校验

```bash
# 运行核心逻辑单元测试（零渲染依赖，0 warning）
cargo test -p game_core

# 运行静态数据校验工具（读 assets/data/*.ron）
cargo run -p data_validator

# 从硬编码基线重新导出 RON 配置表（结构升级时使用）
cargo run -p data_export

# 快速检查游戏客户端编译
cargo check -p game_app --features bevy/dynamic_linking

# 启动游戏（需要桌面图形环境）
cargo run -p game_app --features bevy/dynamic_linking
```
