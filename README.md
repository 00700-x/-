# 《幽冥停摆》

基于 **Rust + Bevy 0.15** 开发的水墨国风动作肉鸽游戏（Hades 1/2 架构灵感）。

## 在线游玩与下载安装（Web / Windows / Android）

| 平台 | 直链入口（推荐） | 备用入口 / 构建页 | 使用说明 |
| :--- | :--- | :--- | :--- |
| **网页版 (Web / WASM)** | [**点击直接网页游玩 (GitHub Pages)**](https://00700-x.github.io/-/) | [Pages 部署工作流](https://github.com/00700-x/-/actions/workflows/pages.yml) | 电脑与手机浏览器免安装直玩（需在仓库 Settings → Pages 启用 GitHub Actions）；进度自动保存在浏览器本地 |
| **Windows (x64)** | [youming-tingbai-windows-x64.zip](https://github.com/00700-x/-/releases/latest/download/youming-tingbai-windows-x64.zip) | [全部 Releases](https://github.com/00700-x/-/releases) | 解压后双击 `youming-tingbai.exe` 运行 |
| **Android (ARM64)** | [youming-tingbai.apk](https://github.com/00700-x/-/releases/latest/download/youming-tingbai.apk) | [全部 Releases](https://github.com/00700-x/-/releases) | 允许安装未知来源应用后直接安装；内置虚拟摇杆与全界面屏幕适配 |

> 全部历史版本可在 [GitHub Releases](https://github.com/00700-x/-/releases) 查看；如需自行打包或了解 iOS 说明，见 [`docs/PACKAGING.md`](docs/PACKAGING.md)。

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
    src/plugins/      # 战斗沙盒、水墨 Shader、B 线真实美术（route_b_art）、程序化音效、调试/构筑/星盘面板
    src/capture.rs    # 开发期离屏截图工具（环境变量 TINGBAI_CAPTURE，未设置时零开销）
    src/vfx_rng.rs    # 与核心逻辑隔离的视觉/音效随机源
assets/data/          # ★ 数据驱动：全部静态内容的唯一数据源
  boons.ron           # 30 道神敕（6 神明 + 双重/传说/五行共鸣）
  rooms.ron           # 45 张房间（Route A 21 + Route B 24，按生态区分组）
  dialogues.ron       # 29 条忘川茶肆对话
  arcana.ron          # 6 张命格符箓
  hex_tree.ron        # 5 个星位
assets/textures/      # ★ 真实美术立绘（编译期嵌入，见 docs/ART.md）
  route_b/            # B 线 4 杂兵 + 4 Boss（透明底 PNG）
  hero/               # 主角「墨衣行者」（双线共用）
assets/rooms/route_b/ # B 线 4 张生态区战斗底图（1400×820 JPEG）
assets/shaders/       # 宣纸暗角 / 纸纹 Shader
tools/
  data_export/        # 从旧版硬编码构造函数导出 RON 基线（结构升级时可重跑）
  data_validator/     # CI/本地静态数据校验工具（读 RON，校验神敕/房间/对话/符箓/星盘）
  art_pipeline/       # B 线美术后处理管线（原始大图 → 规范精灵 / 底图）
docs/
  GDD.md              # 剧情与系统设计文档
  ART.md              # 美术资源清单、生产管线与运行时接入说明
  机制待优化点.md     # 机制层审查：20 条待优化项（P0/P1/P2）与 GDD 差距对照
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

## B 线真实美术（上行 · 登天门）

Route B 四个生态区与全部 8 个专属敌人（4 杂兵 + 4 Boss）及主角已换上真实立绘，不再是占位圆：

- **素材**：`assets/textures/route_b/` 8 张透明底立绘（杂兵 320²、Boss 512²）、`assets/textures/hero/ink_wanderer.png` 主角立绘、
  `assets/rooms/route_b/` 4 张 1400×820 生态区战斗底图（纸扎荒村 / 雾锁蜀道 / 破败瑶池 / 南天门）。清单、画面说明与生产管线见 [`docs/ART.md`](docs/ART.md)。
- **编译期嵌入**：`game_app::plugins::route_b_art` 同样用 `include_bytes!` 把图片编进二进制、启动时用 `image` 解码为 `Image` 资产，
  运行时不依赖工作目录或 APK 内文件路径；启动即校验每张图尺寸与规范画布一致，解码失败直接 fail-fast。
- **渲染层级**：生态区底图 `z = -20`（在水墨暗角 / 纸纹层之下，接受宣纸叠加）→ 宣纸层 `z = 80` → 角色精灵 `z ≈ 90`（在暗角层之上，保证弹幕下可读）；
  破甲环、硬直 / 蓄力预警、血条护甲条等 Gizmos 状态提示仍绘制在最上层，血条自动抬到精灵头顶之上。
- **精灵同步**：对象池按帧同步（不随敌人增删反复生成销毁）；`flip_x` 跟随朝向，受击闪白、硬直压暗、主角受击 / 无敌帧换色。
  敌人的破甲、减速、业火、镇岳印等状态环与预警提示保持不变；Route B 底图自带灯笼，故不再叠加原灯笼占位圆。
- **Route A**：敌人暂无立绘，仍走 `combat_sandbox::draw_enemy_placeholder` 的 Gizmos 占位圆；主角立绘双线共用。
- **素材管线**：`python3 tools/art_pipeline/process_route_b_art.py <原始大图目录>` 可把文生图原图重新处理为规范素材（去留白、底部对齐、等比缩放、底图裁切压缩）。

实机画面可用离屏截图工具验证（`TINGBAI_CAPTURE` 未设置时不挂载任何系统）：
```bash
TINGBAI_CAPTURE="biome=south_gate;kind=boss;out=/tmp/south_gate_boss.png;frames=75" cargo run -p game_app
# biome: ghost_market / blood_river / wrongful_city / senluo_palace /
#        paper_village / shu_road / ruined_yaochi / south_gate
# kind : combat（默认）/ elite / shop / npc / boss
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
- **B 线真实美术**：4 杂兵 + 4 Boss + 主角立绘与 4 张生态区战斗底图，全部编译期嵌入二进制（见上文「B 线真实美术」与 `docs/ART.md`）。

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

# 运行表现层单元测试（B 线美术嵌入解码 / 尺寸 / 翻转 / 着色、截图配置解析）
cargo test -p game_app --lib

# 运行静态数据校验工具（读 assets/data/*.ron）
cargo run -p data_validator

# 从硬编码基线重新导出 RON 配置表（结构升级时使用）
cargo run -p data_export

# 快速检查游戏客户端编译
cargo check -p game_app --features bevy/dynamic_linking

# 启动游戏（需要桌面图形环境）
cargo run -p game_app --features bevy/dynamic_linking
```
