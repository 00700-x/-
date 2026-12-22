# 打包与发布指南（Windows & 手机端 Android / iOS）

## 一、通过 GitHub Actions 一键构建（推荐）

仓库已内置 [`.github/workflows/release.yml`](../.github/workflows/release.yml)，支持自动构建 **Windows x64** 和 **Android ARM64 APK**：

1. 打开 GitHub 仓库 → **Actions** → 选择 **Release Builds (Windows & Android)**。
2. 点击 **Run workflow**（或推送形如 `v0.1.0` 的 Git 标签自动触发）。
3. 等待构建完成后，在运行页面的 **Artifacts** 区域下载：
   - `youming-tingbai-windows-x64.zip`（解压后双击 `youming-tingbai.exe` 即可运行）
   - `youming-tingbai-android-arm64`（内含 `youming-tingbai.apk`，安装前需在安卓手机开启「允许未知来源应用」）

---

## 二、本地构建命令

### 1. Windows (`x86_64-pc-windows-msvc`)

在 Windows 电脑（已安装 Rust + Visual Studio Build Tools C++ 桌面开发组件）上运行：

```powershell
cargo build --release -p game_app --bin youming-tingbai
```

产物位于 `target/release/youming-tingbai.exe`，发布时请将仓库根目录的 `assets/` 文件夹一并放在同级目录下。

### 2. Android (`aarch64-linux-android` APK)

在安装好 Java 17、Android SDK (`platforms;android-34`、`build-tools;34.0.0`)、Android NDK (`26.3.11579264`) 并设置 `ANDROID_HOME` / `ANDROID_NDK_ROOT` 后运行：

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk --locked
cargo apk build --release -p game_app --lib
```

APK 产物位于 `target/release/apk/`。

> **说明**：`crates/game_app` 已配置为 `cdylib + rlib` 并使用 `#[bevy_main]` 入口，同时在 `Cargo.toml` 中声明了横屏（`landscape`）与 `com.youming.tingbai` 包名。所有 RON 配置表与 B 线美术资源已通过编译期嵌入打包，不依赖 APK 外部文件系统路径。

### 3. iOS（说明）

iOS 应用构建必须依赖 **macOS + Xcode + Apple Developer 签名证书**，无法在 Linux/Windows CI 环境直接打包。后续如需上架 iOS，可在 macOS 上参照 Bevy 官方 `examples/mobile/ios` 工程引入 `game_app` 静态库（`staticlib`）。

---

## 三、手机端操作说明

Android / iOS 端已默认启用 **触控虚拟摇杆（左侧半屏）+ 技能按键集群（右下角 `ATK`/`SPL`/`DSH`/`CST`/`HEX`）+ 自动索敌最近敌人**；桌面端默认隐藏，可按 `F4` 切换预览。
