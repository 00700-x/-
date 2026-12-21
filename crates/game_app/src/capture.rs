//! 开发期离屏截图工具：想定格的生态区 / 房间类型 / 帧数，把窗口画面存成 PNG 后自动退出。
//!
//! 通过环境变量 `TINGBAI_CAPTURE` 启用（未设置时不挂载任何截图系统，对正式运行零影响）：
//!
//! ```bash
//! TINGBAI_CAPTURE="biome=paper_village;kind=boss;out=/tmp/paper_village.png;frames=60" \
//!   cargo run -p game_app
//! ```
//!
//! - `biome`：ghost_market / blood_river / wrongful_city / senluo_palace /
//!   paper_village / shu_road / ruined_yaochi / south_gate
//! - `kind`：combat（默认）/ elite / shop / npc / boss
//! - `out`：截图输出路径（按扩展名决定 PNG / JPG）
//! - `frames`：启动后等待多少帧再截图（默认 60，约 1 秒，留给贴图解码、精灵同步与敌人入场）

use std::ops::Deref;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use game_core::room::layout::{BiomeId, RoomKind};
use game_core::state::RunFlow;

use crate::plugins::combat_sandbox::SandboxRes;

/// 一次截图请求
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct CaptureRequest {
    pub biome: BiomeId,
    pub kind: RoomKind,
    pub out: PathBuf,
    pub frames: u32,
}

impl CaptureRequest {
    /// 从 `TINGBAI_CAPTURE` 环境变量读取；未设置时返回 `None`
    pub fn from_env() -> Option<Self> {
        let raw = std::env::var("TINGBAI_CAPTURE").ok()?;
        match parse_capture_request(&raw) {
            Ok(req) => Some(req),
            Err(err) => panic!("[FATAL] TINGBAI_CAPTURE 配置非法: {err}（原值: {raw}）"),
        }
    }
}

fn parse_biome(name: &str) -> Result<BiomeId, String> {
    match name {
        "ghost_market" => Ok(BiomeId::GhostMarket),
        "blood_river" => Ok(BiomeId::BloodRiver),
        "wrongful_city" => Ok(BiomeId::WrongfulCity),
        "senluo_palace" => Ok(BiomeId::SenluoPalace),
        "paper_village" => Ok(BiomeId::PaperVillage),
        "shu_road" => Ok(BiomeId::ShuRoad),
        "ruined_yaochi" => Ok(BiomeId::RuinedYaochi),
        "south_gate" => Ok(BiomeId::SouthGate),
        other => Err(format!("未知 biome `{other}`")),
    }
}

fn parse_kind(name: &str) -> Result<RoomKind, String> {
    match name {
        "combat" => Ok(RoomKind::Combat),
        "elite" => Ok(RoomKind::Elite),
        "shop" => Ok(RoomKind::Shop),
        "npc" => Ok(RoomKind::Npc),
        "boss" => Ok(RoomKind::Boss),
        other => Err(format!("未知 kind `{other}`")),
    }
}

/// 解析 `key=value;key=value` 形式的截图配置
pub fn parse_capture_request(spec: &str) -> Result<CaptureRequest, String> {
    let mut biome: Option<BiomeId> = None;
    let mut kind = RoomKind::Combat;
    let mut out: Option<PathBuf> = None;
    let mut frames = 60u32;

    for part in spec.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            return Err(format!("片段 `{part}` 不是 key=value 形式"));
        };
        let value = value.trim();
        match key.trim() {
            "biome" => biome = Some(parse_biome(value)?),
            "kind" => kind = parse_kind(value)?,
            "out" => out = Some(PathBuf::from(value)),
            "frames" => {
                frames = value
                    .parse::<u32>()
                    .map_err(|e| format!("frames 非法 `{value}`: {e}"))?;
            }
            other => return Err(format!("未知字段 `{other}`")),
        }
    }

    Ok(CaptureRequest {
        biome: biome.ok_or_else(|| "缺少 biome=…".to_string())?,
        kind,
        out: out.ok_or_else(|| "缺少 out=…".to_string())?,
        frames: frames.max(4),
    })
}

pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        // 未设置环境变量时什么都不做，正式运行与测试完全不受影响
        if let Some(req) = CaptureRequest::from_env() {
            app.insert_resource(req)
                .add_systems(Startup, capture_setup)
                .add_systems(Update, capture_tick);
        }
    }
}

fn capture_setup(req: Res<CaptureRequest>, mut sandbox: ResMut<SandboxRes>) {
    let _ = sandbox.0.jump_to_biome(req.biome, req.kind);
    sandbox.0.state_stack.flow = match req.kind {
        RoomKind::Boss => RunFlow::RoomBoss,
        RoomKind::Shop => RunFlow::RoomShop,
        RoomKind::Npc => RunFlow::RoomNpc,
        RoomKind::Combat | RoomKind::Elite => RunFlow::RoomCombat,
    };
    info!(
        "[capture] 跳转 {}（{:?}），{} 帧后截图 -> {}",
        req.biome.display_name(),
        req.kind,
        req.frames,
        req.out.display()
    );
}

fn capture_tick(mut commands: Commands, req: Res<CaptureRequest>, mut elapsed: Local<u32>) {
    *elapsed += 1;
    if *elapsed != req.frames {
        return;
    }
    let out = req.out.clone();
    commands
        .spawn(Screenshot::primary_window())
        .observe(move |trigger: Trigger<ScreenshotCaptured>| {
            let captured = trigger.event().deref().clone();
            match captured.try_into_dynamic() {
                Ok(dynamic) => match dynamic.to_rgb8().save(&out) {
                    Ok(()) => info!("[capture] 截图已保存 {}", out.display()),
                    Err(e) => error!("[capture] 保存截图失败 {}: {e}", out.display()),
                },
                Err(e) => error!("[capture] 截图转换失败: {e}"),
            }
            // 保存动作是同步写盘的，这里直接退出进程，避免主循环继续推进导致画面变化
            std::process::exit(0);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_spec() {
        let req = parse_capture_request(
            "biome=paper_village;kind=boss;out=/tmp/a.png;frames=30",
        )
        .unwrap();
        assert_eq!(req.biome, BiomeId::PaperVillage);
        assert_eq!(req.kind, RoomKind::Boss);
        assert_eq!(req.out, PathBuf::from("/tmp/a.png"));
        assert_eq!(req.frames, 30);
    }

    #[test]
    fn defaults_kind_to_combat_and_clamps_frames() {
        let req = parse_capture_request("biome=south_gate;out=/tmp/b.png;frames=1").unwrap();
        assert_eq!(req.kind, RoomKind::Combat);
        assert_eq!(req.frames, 4);
    }

    #[test]
    fn rejects_missing_or_unknown_fields() {
        assert!(parse_capture_request("kind=boss;out=/tmp/a.png").is_err());
        assert!(parse_capture_request("biome=paper_village").is_err());
        assert!(parse_capture_request("biome=moon;out=/tmp/a.png").is_err());
        assert!(parse_capture_request("biome=paper_village;out=/tmp/a.png;zoom=2").is_err());
        assert!(parse_capture_request("biome=paper_village;out=/tmp/a.png;frames=abc").is_err());
    }

    #[test]
    fn parses_every_biome_and_kind_alias() {
        for (name, expected) in [
            ("ghost_market", BiomeId::GhostMarket),
            ("blood_river", BiomeId::BloodRiver),
            ("wrongful_city", BiomeId::WrongfulCity),
            ("senluo_palace", BiomeId::SenluoPalace),
            ("paper_village", BiomeId::PaperVillage),
            ("shu_road", BiomeId::ShuRoad),
            ("ruined_yaochi", BiomeId::RuinedYaochi),
            ("south_gate", BiomeId::SouthGate),
        ] {
            assert_eq!(parse_biome(name).unwrap(), expected);
        }
        for (name, expected) in [
            ("combat", RoomKind::Combat),
            ("elite", RoomKind::Elite),
            ("shop", RoomKind::Shop),
            ("npc", RoomKind::Npc),
            ("boss", RoomKind::Boss),
        ] {
            assert_eq!(parse_kind(name).unwrap(), expected);
        }
    }
}
