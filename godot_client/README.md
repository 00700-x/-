# 《幽冥停摆》Godot 4 客户端（路线 1 · 2.5D 实时 3D 三渲二 PoC）

本目录是 **《幽冥停摆》正式原生客户端（Windows & Android）** 的 Godot 4.8 表现层工程，底层 100% 复用纯 Rust 核心库 [`crates/game_core`](../crates/game_core)，通过 [`crates/game_godot`](../crates/game_godot) (`gdext 0.5.6`) 零复制桥接。

> **架构分工**：
> - `crates/game_core`：唯一权威逻辑源（移动、碰撞、判定、神敕构筑、AI、双路线导演、存档）；
> - `crates/game_app`（原有 Bevy 端）：保留作为浏览器端「极简线条框架预览器」；
> - `godot_client/`：正式游戏客户端的 2.5D 等轴测 3D 表现、水墨三渲二 `.gdshader`、刀光 VFX 与立绘演出 UI。

---

## 一、如何打开与本地运行

1. 前往 [godotengine.org/download](https://godotengine.org/download/) 下载免费的 **Godot 4.8 Standard 版**（不要选 .NET 版，免安装解压即用）。
2. 先编译对应平台的 Rust 桥接库并放到 `godot_client/bin/`：
   - **Windows (x64)**：
     ```powershell
     cargo build --release -p game_godot
     New-Item -ItemType Directory -Force godot_client/bin/windows | Out-Null
     Copy-Item target/release/game_godot.dll godot_client/bin/windows/game_godot.dll
     ```
   - **Linux (x64)**：
     ```bash
     cargo build --release -p game_godot
     mkdir -p godot_client/bin/linux
     cp target/release/libgame_godot.so godot_client/bin/linux/libgame_godot.so
     ```
3. 打开 Godot 4.8 编辑器 → **导入项目** → 选择 `godot_client/project.godot` → 按 `F5` 运行。

---

## 二、如何热替换你生成的 3D 模型与贴图（零改代码！）

按 [docs/art_prompts_route1.md](../docs/art_prompts_route1.md) 生成资产并转成 `.glb` / PBR 贴图后，直接放到下列路径即可自动覆盖灰模并套用 `shaders/ink_toon.gdshader` + `shaders/ink_outline.gdshader` 水墨三渲二效果：

| 资产 | 放置路径 |
|---|---|
| 主角「游方判官」 | `godot_client/assets/models/characters/hero.glb` |
| 练功木桩 | `godot_client/assets/models/enemies/training_dummy.glb` |
| 纸扎游卒 / 铜甲夜叉 | `godot_client/assets/models/enemies/paper_grunt.glb`、`bronze_yaksha.glb` |
| 白无常 / 黑无常 | `godot_client/assets/models/enemies/white_guard.glb`、`black_guard.glb` |
| 鬼市无缝地板 Albedo / Normal | `godot_client/assets/textures/floors/ghost_market_albedo.png`、`_normal.png` |

---

## 三、自动化无头回归测试（CI 与本地通用）

```bash
godot --headless --path godot_client --import --quit
godot --headless --path godot_client --script res://scripts/headless_smoke.gd
```
看到 `GODOT_POC_SMOKE_PASS` 即表示 Rust `YoumingCoreBridge`、`game_core` 实战/Boss 调度与 `main.tscn` 场景全部验证通过。
