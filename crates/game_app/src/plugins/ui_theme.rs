//! 统一水墨国风设计系统（UI/UX Pro Max Design Tokens + Hallmark Anti-Slop Primitives）
//!
//! 为 Bevy HUD、移动端触控 UI、以及全部 `bevy_egui` 覆盖界面提供单一真值源：
//! - 宣纸三层明度阶梯（底纸 / 亮面题笺 / 压凹底槽）
//! - 浓墨/淡墨高对比排版（WCAG AA+）
//! - 朱砂 / 泥金 / 石青 / 黛蓝语义色标
//! - 跨平台内嵌中文字体（Bevy UI + egui 共享，Web/Android/Windows 零方块）

use bevy::prelude::*;
use bevy_egui::egui;
use game_core::boons::graph::BoonRarity;
use game_core::room::layout::DoorReward;

/// 编译期嵌入的水墨子集中文字体（供 Web / Android / 桌面 HUD & egui 共享）
pub const EMBEDDED_CJK_FONT: &[u8] =
    include_bytes!("../../../../assets/fonts/ink_cjk_subset.ttf");

/// Bevy UI 共享中文字体句柄（在 PreStartup 注册，供 Startup HUD & 触控按钮使用）
#[derive(Resource, Clone)]
pub struct UiFontHandle(pub Handle<Font>);

pub struct UiThemePlugin;

impl Plugin for UiThemePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, register_embedded_ui_font);
    }
}

fn register_embedded_ui_font(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let handle = match Font::try_from_bytes(EMBEDDED_CJK_FONT.to_vec()) {
        Ok(font) => fonts.add(font),
        Err(err) => {
            warn!(error = ?err, "加载内嵌 Bevy UI 中文字体失败，回退默认字体");
            Handle::default()
        }
    };
    commands.insert_resource(UiFontHandle(handle));
}

// ============================================================================
// Color Tokens (egui::Color32) — 宣纸 / 浓墨 / 朱砂 / 泥金 / 石青 / 黛蓝
// ============================================================================

pub mod palette {
    use bevy::prelude::Color;
    use bevy_egui::egui::Color32;

    // 宣纸明度三阶（Surface Elevation）
    pub const PAPER_BASE: Color32 = Color32::from_rgba_premultiplied(244, 239, 229, 248);
    pub const PAPER_ELEVATED: Color32 = Color32::from_rgb(250, 246, 238);
    pub const PAPER_SUNKEN: Color32 = Color32::from_rgb(233, 225, 209);
    pub const PAPER_HOVER: Color32 = Color32::from_rgb(227, 217, 198);

    // 浓墨与细线（Contrast > 12:1 / 6.5:1）
    pub const INK_PRIMARY: Color32 = Color32::from_rgb(28, 25, 23);
    pub const INK_SECONDARY: Color32 = Color32::from_rgb(84, 77, 69);
    pub const INK_MUTED: Color32 = Color32::from_rgb(120, 110, 98);
    pub const INK_HAIRLINE: Color32 = Color32::from_rgb(198, 185, 163);
    pub const INK_BORDER: Color32 = Color32::from_rgb(92, 83, 73);

    // 语义强调色（克制且贴合水墨国画颜料）
    pub const VERMILION: Color32 = Color32::from_rgb(181, 48, 36);
    pub const VERMILION_SOFT: Color32 = Color32::from_rgb(245, 228, 224);
    pub const GOLD_GILDED: Color32 = Color32::from_rgb(162, 114, 34);
    pub const GOLD_SOFT: Color32 = Color32::from_rgb(246, 237, 216);
    pub const JADE_TEAL: Color32 = Color32::from_rgb(35, 107, 110);
    pub const JADE_SOFT: Color32 = Color32::from_rgb(225, 239, 238);
    pub const INDIGO_NIGHT: Color32 = Color32::from_rgb(46, 58, 89);
    pub const INDIGO_SOFT: Color32 = Color32::from_rgb(228, 232, 241);
    pub const PAPER_TEXT_LIGHT: Color32 = Color32::from_rgb(252, 248, 240);

    // 稀有度色标（在宣纸亮底均保持 >= 4.5:1 对比度）
    pub const RARITY_COMMON: Color32 = Color32::from_rgb(92, 84, 75);
    pub const RARITY_RARE: Color32 = Color32::from_rgb(39, 93, 138);
    pub const RARITY_EPIC: Color32 = Color32::from_rgb(106, 60, 130);
    pub const RARITY_HEROIC: Color32 = Color32::from_rgb(181, 48, 36);
    pub const RARITY_DUO: Color32 = Color32::from_rgb(155, 106, 26);

    // Bevy Color 等价色值（用于战斗 HUD 与移动端触控）
    pub const BEVY_PAPER_PANEL: Color = Color::srgba(0.96, 0.94, 0.89, 0.84);
    pub const BEVY_PAPER_SOFT: Color = Color::srgba(0.95, 0.92, 0.86, 0.72);
    pub const BEVY_PAPER_LIGHT: Color = Color::srgba(0.99, 0.97, 0.94, 0.96);
    pub const BEVY_INK_DEEP: Color = Color::srgba(0.11, 0.10, 0.09, 0.95);
    pub const BEVY_INK_MID: Color = Color::srgba(0.33, 0.30, 0.27, 0.90);
    pub const BEVY_INK_BORDER: Color = Color::srgba(0.24, 0.22, 0.20, 0.65);
    pub const BEVY_INK_TRACK: Color = Color::srgba(0.11, 0.10, 0.09, 0.14);
    pub const BEVY_VERMILION: Color = Color::srgba(0.71, 0.19, 0.14, 0.92);
    pub const BEVY_VERMILION_BTN: Color = Color::srgba(0.71, 0.19, 0.14, 0.86);
    pub const BEVY_JADE: Color = Color::srgba(0.14, 0.42, 0.43, 0.92);
    pub const BEVY_GOLD: Color = Color::srgba(0.65, 0.46, 0.15, 0.92);
    pub const BEVY_GOLD_BTN: Color = Color::srgba(0.76, 0.56, 0.20, 0.84);
}

pub fn rarity_color(rarity: BoonRarity) -> egui::Color32 {
    match rarity {
        BoonRarity::Common => palette::RARITY_COMMON,
        BoonRarity::Rare => palette::RARITY_RARE,
        BoonRarity::Epic => palette::RARITY_EPIC,
        BoonRarity::Heroic => palette::RARITY_HEROIC,
    }
}

pub fn deity_display(god: &str) -> (&'static str, egui::Color32) {
    match god {
        "thunder" => ("雷部天尊", palette::GOLD_GILDED),
        "stove" => ("司灶神君", palette::VERMILION),
        "dragon" => ("四海龙君", palette::JADE_TEAL),
        "wood" => ("山鬼·句芒", egui::Color32::from_rgb(56, 108, 62)),
        "moon" => ("太阴星君", palette::INDIGO_NIGHT),
        "earth" => ("后土娘娘", egui::Color32::from_rgb(122, 86, 48)),
        "duo" => ("双重共鸣", palette::RARITY_DUO),
        _ => ("冥府神明", palette::INK_SECONDARY),
    }
}

pub fn door_accent_color(reward: DoorReward) -> egui::Color32 {
    match reward {
        DoorReward::BoonThunder => palette::GOLD_GILDED,
        DoorReward::BoonStove => palette::VERMILION,
        DoorReward::BoonDragon => palette::JADE_TEAL,
        DoorReward::BoonWood => egui::Color32::from_rgb(56, 108, 62),
        DoorReward::BoonEarth => egui::Color32::from_rgb(122, 86, 48),
        DoorReward::BoonMoon => palette::INDIGO_NIGHT,
        DoorReward::CentaurHeart => palette::VERMILION,
        DoorReward::PomOfPower => palette::RARITY_EPIC,
        DoorReward::DaedalusHammer => palette::GOLD_GILDED,
        DoorReward::IncenseCoin => palette::GOLD_GILDED,
        DoorReward::HealTea => palette::JADE_TEAL,
        DoorReward::Shop => palette::INDIGO_NIGHT,
        DoorReward::Npc => palette::RARITY_EPIC,
        DoorReward::Boss => palette::VERMILION,
        DoorReward::NextBiome => palette::JADE_TEAL,
        DoorReward::NoReward => palette::INK_SECONDARY,
    }
}

// ============================================================================
// Reusable Hallmark-Compliant egui UI Primitives
// ============================================================================

/// 印章式单行徽章（朱砂 / 泥金 / 黛蓝），无脉冲圆点、无斜体
pub fn seal_badge(ui: &mut egui::Ui, text: &str, bg: egui::Color32, fg: egui::Color32) {
    egui::Frame::none()
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, fg.linear_multiply(0.35)))
        .rounding(egui::Rounding::same(3.0))
        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .color(fg)
                    .strong()
                    .size(11.5),
            );
        });
}

/// 区块眉题：左侧朱砂竖线 + 浓墨粗体 + 右侧细墨分隔线
pub fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 14.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, egui::Rounding::same(1.0), palette::VERMILION);
        ui.label(
            egui::RichText::new(title)
                .color(palette::INK_PRIMARY)
                .strong()
                .size(13.5),
        );
    });
    ui.add_space(2.0);
}

/// 宣纸单层卡片容器（拒绝过度嵌套与荧光描边）
pub fn paper_card(
    bg: egui::Color32,
    border: egui::Color32,
    padding: egui::Margin,
) -> egui::Frame {
    egui::Frame::none()
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(padding)
}

/// 朱砂/语义主操作按钮（清晰视觉重心，触控友好高度）
pub fn primary_cta_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: egui::Color32,
    min_size: egui::Vec2,
) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(palette::PAPER_TEXT_LIGHT)
            .strong(),
    )
    .fill(fill)
    .stroke(egui::Stroke::new(1.0_f32, palette::INK_PRIMARY))
    .rounding(egui::Rounding::same(4.0))
    .min_size(min_size);
    ui.add(btn)
}

/// 宣纸次级操作按钮
pub fn secondary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    min_size: egui::Vec2,
) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).color(palette::INK_PRIMARY))
        .fill(palette::PAPER_ELEVATED)
        .stroke(egui::Stroke::new(1.0_f32, palette::INK_BORDER))
        .rounding(egui::Rounding::same(4.0))
        .min_size(min_size);
    ui.add_enabled(enabled, btn)
}

/// 账册式单格指标（用于 Hub 顶部与结算总览）
pub fn metric_cell(ui: &mut egui::Ui, label: &str, value: &str, accent: egui::Color32) {
    paper_card(
        palette::PAPER_ELEVATED,
        palette::INK_HAIRLINE,
        egui::Margin::symmetric(8.0, 5.0),
    )
    .show(ui, |ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(label)
                    .color(palette::INK_MUTED)
                    .size(11.0),
            );
            ui.label(
                egui::RichText::new(value)
                    .color(accent)
                    .strong()
                    .size(15.0),
            );
        });
    });
}

/// 墨框容量进度条（神识容量 / 星盘进度）
pub fn capacity_gauge(
    ui: &mut egui::Ui,
    used: usize,
    cap: usize,
    fill: egui::Color32,
    height: f32,
) {
    let frac = if cap == 0 {
        0.0
    } else {
        (used as f32 / cap as f32).clamp(0.0, 1.0)
    };
    let desired = egui::vec2(ui.available_width().max(80.0), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(3.0), palette::PAPER_SUNKEN);
    painter.rect_stroke(
        rect,
        egui::Rounding::same(3.0),
        egui::Stroke::new(1.0_f32, palette::INK_HAIRLINE),
    );
    if frac > 0.0 {
        let filled = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.min.x + rect.width() * frac, rect.max.y),
        );
        painter.rect_filled(filled, egui::Rounding::same(2.5), fill);
    }
}
