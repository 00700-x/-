use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin};
use game_core::boons::graph::BoonRarity;
use game_core::combat::weapon::WeaponAspectId;
use game_core::dialogue::HUB_NPCS;
use game_core::room::layout::RoomKind;
use game_core::state::RunFlow;

use crate::plugins::combat_sandbox::{SandboxRes, ViewState};
use crate::save_store::SavePaths;

#[derive(Resource, Default)]
pub struct DebugUiState {
    pub open: bool,
    pub build_open: bool,
    pub selected_rarity: usize,
    pub fonts_loaded: bool,
}

pub struct DebugPanelPlugin;

impl Plugin for DebugPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin)
            .init_resource::<DebugUiState>()
            .add_systems(
                Update,
                (
                    ensure_cjk_font,
                    sync_egui_responsive_style,
                    toggle_debug_keys,
                    draw_hub_overlay,
                    draw_arcana_overlay,
                    draw_hex_tree_overlay,
                    draw_build_overlay,
                    draw_dialogue_overlay,
                    draw_door_bar,
                    draw_shop_or_npc_overlay,
                    draw_boon_draft_overlay,
                    draw_settlement_overlay,
                    draw_debug_panel,
                ),
            );
    }
}

const EMBEDDED_CJK_FONT: &[u8] =
    include_bytes!("../../../../assets/fonts/ink_cjk_subset.ttf");

fn install_cjk_font(ctx: &egui::Context, bytes: Vec<u8>) {
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("cjk_ink".to_owned(), egui::FontData::from_owned(bytes));
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "cjk_ink".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("cjk_ink".to_owned());
    ctx.set_fonts(fonts);
}

/// 自动探测并加载系统中文字体（优先 Noto Serif CJK；网页端或无系统字体时自动使用内置子集中文字体）
fn ensure_cjk_font(mut contexts: EguiContexts, mut ui_state: ResMut<DebugUiState>) {
    if ui_state.fonts_loaded {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    ui_state.fonts_loaded = true;

    apply_ink_wash_theme(ctx);

    #[cfg(not(target_arch = "wasm32"))]
    {
        let candidates = [
            // Android 系统字体
            "/system/fonts/NotoSerifCJK-Regular.ttc",
            "/system/fonts/NotoSansCJK-Regular.ttc",
            "/system/fonts/DroidSansFallback.ttf",
            // Linux 系统字体
            "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            // Windows 系统字体
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\simsun.ttc",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                install_cjk_font(ctx, bytes);
                info!(path, "已为 bevy_egui 加载系统中文字体");
                return;
            }
        }
    }

    install_cjk_font(ctx, EMBEDDED_CJK_FONT.to_vec());
    info!("已为 bevy_egui 加载内置水墨子集中文字体");
}

/// 水墨国风 egui 主题：宣纸底、浓墨字、朱砂印、泥金描边
fn apply_ink_wash_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    let paper = egui::Color32::from_rgba_unmultiplied(244, 239, 228, 242);
    let paper_dim = egui::Color32::from_rgba_unmultiplied(232, 224, 208, 238);
    let paper_hover = egui::Color32::from_rgb(225, 214, 194);
    let ink = egui::Color32::from_rgb(32, 30, 28);
    let ink_soft = egui::Color32::from_rgb(66, 61, 56);
    let vermilion = egui::Color32::from_rgb(186, 52, 42);
    let gold = egui::Color32::from_rgb(176, 132, 56);

    visuals.window_fill = paper;
    visuals.panel_fill = paper_dim;
    visuals.extreme_bg_color = egui::Color32::from_rgb(237, 231, 219);
    visuals.faint_bg_color = egui::Color32::from_rgba_unmultiplied(48, 44, 40, 14);
    visuals.override_text_color = Some(ink);
    visuals.window_rounding = egui::Rounding::same(4.0);
    visuals.menu_rounding = egui::Rounding::same(3.0);
    visuals.window_stroke = egui::Stroke::new(1.5_f32, ink_soft);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(2.0, 3.0),
        blur: 10.0,
        spread: 0.0,
        color: egui::Color32::from_rgba_unmultiplied(24, 20, 18, 60),
    };

    visuals.selection.bg_fill = vermilion;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(252, 248, 240));

    visuals.widgets.noninteractive.bg_fill = paper_dim;
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(168, 156, 138));
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(3.0);

    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(236, 228, 212);
    visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(236, 228, 212);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, ink_soft);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.inactive.rounding = egui::Rounding::same(3.0);

    visuals.widgets.hovered.bg_fill = paper_hover;
    visuals.widgets.hovered.weak_bg_fill = paper_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, gold);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.2_f32, vermilion);
    visuals.widgets.hovered.rounding = egui::Rounding::same(3.0);

    visuals.widgets.active.bg_fill = vermilion;
    visuals.widgets.active.weak_bg_fill = vermilion;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, ink);
    visuals.widgets.active.fg_stroke =
        egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(252, 248, 240));
    visuals.widgets.active.rounding = egui::Rounding::same(3.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.wrap_mode = Some(egui::TextWrapMode::Wrap);
    ctx.set_style(style);
}

#[derive(Clone, Copy)]
struct ScreenFit {
    width: f32,
    max_height: f32,
    compact: bool,
}

/// 根据当前屏幕尺寸计算适配的弹窗宽高，确保任何手机横竖屏都不裁剪溢出
fn fit_window(ctx: &egui::Context, ideal_width: f32, max_height_ratio: f32) -> ScreenFit {
    let rect = ctx.screen_rect();
    let compact = rect.height() < 540.0 || rect.width() < 960.0;
    let margin_x = if compact { 28.0 } else { 40.0 };
    let margin_y = if compact { 20.0 } else { 48.0 };
    let width = (rect.width() - margin_x).clamp(240.0, ideal_width);
    let max_height = ((rect.height() - margin_y) * max_height_ratio).max(160.0);
    ScreenFit {
        width,
        max_height,
        compact,
    }
}

/// 动态适配移动端 / 紧凑屏幕的 egui 间距与字号
fn sync_egui_responsive_style(mut contexts: EguiContexts, mut last_compact: Local<Option<bool>>) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let rect = ctx.screen_rect();
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let compact = rect.height() < 540.0 || rect.width() < 960.0;
    if *last_compact == Some(compact) {
        return;
    }
    *last_compact = Some(compact);

    let mut style = (*ctx.style()).clone();
    style.wrap_mode = Some(egui::TextWrapMode::Wrap);
    if compact {
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 5.0);
        style.spacing.window_margin = egui::Margin::symmetric(10.0, 8.0);
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(11.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(15.5, egui::FontFamily::Proportional),
        );
    } else {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.window_margin = egui::Margin::same(12.0);
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(18.0, egui::FontFamily::Proportional),
        );
    }
    ctx.set_style(style);
}

fn toggle_debug_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut ui: ResMut<DebugUiState>,
    mut sandbox: ResMut<SandboxRes>,
) {
    if keys.just_pressed(KeyCode::F1) {
        ui.open = !ui.open;
    }
    if keys.just_pressed(KeyCode::F2) {
        if sandbox.0.draft_pending {
            sandbox.0.close_draft();
        } else {
            sandbox.0.open_boon_draft(None);
        }
    }
    if keys.just_pressed(KeyCode::F3) {
        if sandbox.0.hex_tree_open {
            sandbox.0.close_hex_tree();
        } else if !matches!(sandbox.0.state_stack.flow, RunFlow::Hub | RunFlow::Settlement) {
            sandbox.0.open_hex_tree();
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        ui.build_open = !ui.build_open;
    }
    if sandbox.0.active_dialogue.is_some()
        && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter))
    {
        sandbox.0.advance_dialogue();
    }
}

/// 忘川茶肆 · 往生渡 Hub 界面
fn draw_hub_overlay(
    mut contexts: EguiContexts,
    mut sandbox: ResMut<SandboxRes>,
    mut save_paths: ResMut<SavePaths>,
) {
    if sandbox.0.state_stack.flow != RunFlow::Hub
        || sandbox.0.active_dialogue.is_some()
        || sandbox.0.arcana_open
        || sandbox.0.hex_tree_open
    {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut talk_npc: Option<&'static str> = None;
    let mut start_run = false;
    let mut continue_run = false;
    let mut open_arcana = false;
    let mut expand_arcana = false;
    let mut toggle_incense: Option<bool> = None;
    let mut toggle_oath: Option<bool> = None;

    let has_run_save = save_paths.pending_run_save.is_some();
    let fit = fit_window(ctx, 560.0, 0.94);

    egui::Window::new("忘川茶肆 · 往生渡 (Hub)")
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("hub_scroll")
                .max_height((fit.max_height - 38.0).max(120.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.label("岁星轮回仪停摆，游方判官每一次战死都会被拽回后院还魂汤池。");
                    ui.label(format!(
                        "累计出巡：{} 次 | 魂归汤池：{} 次 | 功德香火：{} | 减伤：{:.0}%",
                        sandbox.0.facts.get_counter("runs_count"),
                        sandbox.0.facts.get_counter("death_count"),
                        sandbox.0.meta_settings.merit,
                        sandbox.0.meta_settings.damage_reduction() * 100.0
                    ));
                    ui.separator();

                    ui.strong("茶肆常驻人物（优先级剧情对话）：");
                    ui.horizontal_wrapped(|ui| {
                        for (id, name) in HUB_NPCS {
                            if ui.button(format!("与「{name}」交谈")).clicked() {
                                talk_npc = Some(*id);
                            }
                        }
                    });

                    ui.separator();
                    ui.strong("欧冶子炉台（切换法器与器灵）：");
                    let mut chosen_weapon: Option<WeaponAspectId> = None;
                    ui.horizontal_wrapped(|ui| {
                        for &w in WeaponAspectId::ALL {
                            let selected = sandbox.0.weapon_aspect == w;
                            if ui
                                .selectable_label(selected, w.display_name())
                                .on_hover_text(w.summary())
                                .clicked()
                            {
                                chosen_weapon = Some(w);
                            }
                        }
                    });
                    ui.small(sandbox.0.weapon_aspect.summary());

                    ui.separator();
                    ui.strong("出巡前筹备：");
                    let used = sandbox.0.arcana_board.used_capacity(&sandbox.0.arcana_catalog);
                    let cap = sandbox.0.arcana_board.capacity;
                    let merit = sandbox.0.meta_settings.merit;
                    let can_expand = cap < game_core::meta::MetaSettings::ARCANA_MAX_CAPACITY
                        && merit >= game_core::meta::MetaSettings::ARCANA_EXPAND_COST;
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(format!("命格符盘（神识 {used}/{cap}）")).clicked() {
                            open_arcana = true;
                        }
                        let expand_label =
                            if cap >= game_core::meta::MetaSettings::ARCANA_MAX_CAPACITY {
                                "神识已满级".to_owned()
                            } else {
                                format!(
                                    "扩充神识 +1（耗 {} 功德）",
                                    game_core::meta::MetaSettings::ARCANA_EXPAND_COST
                                )
                            };
                        if ui
                            .add_enabled(can_expand, egui::Button::new(expand_label))
                            .clicked()
                        {
                            expand_arcana = true;
                        }
                    });
                    ui.small("提示：观星台 · 天机卦象星盘为局内星盘，出巡后可按 F3 或点右上角 STAR 开启。");

                    let mut incense = sandbox.0.meta_settings.incense_mode_enabled;
                    if ui
                        .checkbox(
                            &mut incense,
                            "开启「人间香火」（每次战死 +2% 永久减伤，上限 80%）",
                        )
                        .changed()
                    {
                        toggle_incense = Some(incense);
                    }

                    let mut oath = sandbox.0.meta_settings.oath_hard_armor;
                    if ui
                        .checkbox(
                            &mut oath,
                            "签署「天劫契 · 重甲」（敌人气血与护甲 +30%，结算功德 +50%）",
                        )
                        .changed()
                    {
                        toggle_oath = Some(oath);
                    }

                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("启程 · 下行闯九幽（鬼市灯街）").clicked() {
                            sandbox.0.selected_route =
                                game_core::room::layout::RouteId::Underworld;
                            start_run = true;
                        }
                        if ui.button("启程 · 上行登天门（纸扎荒村）").clicked() {
                            sandbox.0.selected_route =
                                game_core::room::layout::RouteId::HeavenGate;
                            start_run = true;
                        }
                        if has_run_save {
                            let resume_label = save_paths
                                .pending_run_save
                                .as_ref()
                                .map(|s| {
                                    format!("断点续玩 · {} 第{}室", s.biome.display_name(), s.depth)
                                })
                                .unwrap_or_else(|| "断点续玩 (save_run.ron)".into());
                            if ui.button(resume_label).clicked() {
                                continue_run = true;
                            }
                        }
                    });

                    if let Some(w) = chosen_weapon {
                        sandbox.0.set_weapon_aspect(w);
                    }
                });
        });

    if let Some(npc) = talk_npc {
        sandbox.0.open_npc_dialogue(npc);
    }
    if open_arcana {
        sandbox.0.arcana_open = true;
    }
    if expand_arcana {
        sandbox.0.expand_arcana_capacity();
    }
    if let Some(en) = toggle_incense {
        sandbox.0.set_incense_mode(en);
    }
    if let Some(o) = toggle_oath {
        sandbox.0.meta_settings.oath_hard_armor = o;
        sandbox.0.save_dirty_meta = true;
    }
    if start_run {
        sandbox.0.start_new_run();
    } else if continue_run {
        if let Some(run) = save_paths.pending_run_save.take() {
            sandbox.0.apply_run_save(run);
        }
    }
}

/// 命格符盘（容量上限天赋盘）
fn draw_arcana_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.arcana_open {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut toggle_id: Option<String> = None;
    let mut close = false;
    let used = sandbox.0.arcana_board.used_capacity(&sandbox.0.arcana_catalog);
    let cap = sandbox.0.arcana_board.capacity;

    let fit = fit_window(ctx, 480.0, 0.92);
    egui::Window::new(format!("命格符盘（神识 {used}/{cap}）"))
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.small("受神识容量上限限制，请取舍最契合本局打法的符箓。");
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("arcana_scroll")
                .max_height((fit.max_height - 96.0).max(100.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for card in &sandbox.0.arcana_catalog {
                        let eq = sandbox.0.arcana_board.is_equipped(&card.id);
                        ui.horizontal(|ui| {
                            let prefix = if eq { "●" } else { "○" };
                            ui.vertical(|ui| {
                                ui.strong(format!("{prefix} {}（神识 {}）", card.name, card.cost));
                                ui.small(&card.desc);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn = if eq { "卸下" } else { "镶嵌" };
                                let can_equip = eq || used + card.cost <= cap;
                                if ui.add_enabled(can_equip, egui::Button::new(btn)).clicked() {
                                    toggle_id = Some(card.id.clone());
                                }
                            });
                        });
                        ui.separator();
                    }
                });
            if ui.button("完成并返回茶肆").clicked() {
                close = true;
            }
        });

    if let Some(id) = toggle_id {
        sandbox.0.toggle_arcana_card(&id);
    }
    if close {
        sandbox.0.arcana_open = false;
    }
}

/// 观星台 · 天机卦象星盘（Overlay::HexTree）
fn draw_hex_tree_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.hex_tree_open {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut unlock_id: Option<String> = None;
    let mut close = false;
    let pts = sandbox.0.hex_tree.star_points;
    let fit = fit_window(ctx, 500.0, 0.92);

    egui::Window::new(format!("观星台 · 天机卦象（星位点：{pts}）"))
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.small("斩灭精英或首领可获星位点，用来点亮「镇山大印」星盘分支。");
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("hex_tree_scroll")
                .max_height((fit.max_height - 96.0).max(100.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for node in &sandbox.0.hex_catalog {
                        let unlocked = sandbox.0.hex_tree.is_unlocked(&node.id);
                        let can_unlock = sandbox.0.hex_tree.can_unlock(node);
                        let req_text = if node.requires_any.is_empty() {
                            "根节点（无前置）".to_owned()
                        } else {
                            let names: Vec<String> = node
                                .requires_any
                                .iter()
                                .map(|rid| {
                                    sandbox
                                        .0
                                        .hex_catalog
                                        .iter()
                                        .find(|n| n.id == *rid)
                                        .map(|n| n.name.clone())
                                        .unwrap_or_else(|| rid.clone())
                                })
                                .collect();
                            format!("前置（任一）：{}", names.join(" / "))
                        };
                        ui.horizontal(|ui| {
                            let prefix = if unlocked { "★" } else { "☆" };
                            ui.vertical(|ui| {
                                ui.strong(format!(
                                    "{prefix} {}（消耗 {} 星位）",
                                    node.name, node.cost
                                ));
                                ui.small(&node.desc);
                                ui.small(req_text);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if unlocked {
                                    ui.label("已点亮");
                                } else if ui
                                    .add_enabled(can_unlock, egui::Button::new("点亮星位"))
                                    .clicked()
                                {
                                    unlock_id = Some(node.id.clone());
                                }
                            });
                        });
                        ui.separator();
                    }
                });
            if ui.button("收起星盘 [F3]").clicked() {
                close = true;
            }
        });

    if let Some(id) = unlock_id {
        sandbox.0.unlock_hex_node(&id);
    }
    if close {
        sandbox.0.close_hex_tree();
    }
}

/// 局内构筑总览（Tab）：路线、法器、命格符箓、神敕与星盘进度
fn draw_build_overlay(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<DebugUiState>,
    sandbox: Res<SandboxRes>,
) {
    if !ui_state.build_open {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut close = false;
    let fit = fit_window(ctx, 400.0, 0.88);
    let (anchor, offset) = if fit.compact {
        (egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    } else {
        (egui::Align2::LEFT_TOP, egui::vec2(18.0, 96.0))
    };

    egui::Window::new("当前构筑 · 神敕总览 (Tab)")
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(anchor, offset)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.label(format!(
                "{} · {}（第 {}/{} 室）",
                sandbox.0.selected_route.display_name(),
                sandbox.0.director.biome.display_name(),
                sandbox.0.director.depth,
                sandbox.0.director.total_rooms
            ));
            ui.label(format!(
                "法器：{} | 减伤：{:.0}%",
                sandbox.0.weapon_aspect.display_name(),
                sandbox.0.effective_damage_reduction() * 100.0
            ));
            ui.label(format!(
                "天机卦象：星位点 {} | 已点亮 {}/{}",
                sandbox.0.hex_tree.star_points,
                sandbox.0.hex_tree.unlocked.len(),
                sandbox.0.hex_catalog.len()
            ));
            ui.separator();

            ui.strong(format!("已借神敕（{} 道）：", sandbox.0.boons.owned.len()));
            if sandbox.0.boons.owned.is_empty() {
                ui.small("尚未借入任何神敕，清房或按 F2 请神三选一。");
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("build_boons_scroll")
                    .max_height((fit.max_height - 190.0).clamp(80.0, 210.0))
                    .show(ui, |ui| {
                        for owned in &sandbox.0.boons.owned {
                            let def = sandbox.0.catalog.iter().find(|d| d.id == owned.id);
                            let name = def.map(|d| d.name.as_str()).unwrap_or(owned.id.as_str());
                            let summary = def.map(|d| d.summary.as_str()).unwrap_or("");
                            ui.label(format!(
                                "• [{}] {}（{:?} · {}）",
                                owned.rarity.label(),
                                name,
                                owned.slot,
                                owned.element
                            ));
                            if !summary.is_empty() {
                                ui.small(summary);
                            }
                        }
                    });
            }

            ui.separator();
            let equipped_arcana: Vec<String> = sandbox
                .0
                .arcana_catalog
                .iter()
                .filter(|c| sandbox.0.arcana_board.is_equipped(&c.id))
                .map(|c| c.name.clone())
                .collect();
            ui.label(format!(
                "命格符盘：{}",
                if equipped_arcana.is_empty() {
                    "未镶嵌".to_owned()
                } else {
                    equipped_arcana.join(" / ")
                }
            ));

            if ui.button("收起 [Tab]").clicked() {
                close = true;
            }
        });

    if close {
        ui_state.build_open = false;
    }
}

/// 优先级对话覆盖框（Overlay::Dialogue）
fn draw_dialogue_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    let Some((entry, idx)) = sandbox.0.active_dialogue.clone() else {
        return;
    };
    let Some((speaker, text)) = entry.lines.get(idx).cloned() else {
        sandbox.0.advance_dialogue();
        return;
    };

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut advance = false;
    let is_last = idx + 1 >= entry.lines.len();
    let fit = fit_window(ctx, 680.0, 0.52);
    let bottom_offset = if fit.compact { -12.0 } else { -36.0 };

    egui::Window::new(format!("{speaker}  ({}/{})", idx + 1, entry.lines.len()))
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, bottom_offset))
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("dialogue_scroll")
                .max_height((fit.max_height - 76.0).max(60.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(text).size(if fit.compact { 14.0 } else { 16.0 }),
                    );
                    ui.add_space(6.0);
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(if is_last { "结束对话 [Space]" } else { "继续 [Space]" })
                    .clicked()
                {
                    advance = true;
                }
            });
        });

    if advance {
        sandbox.0.advance_dialogue();
    }
}

fn draw_door_bar(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.doors_unlocked
        || matches!(sandbox.0.state_stack.flow, RunFlow::Hub | RunFlow::Settlement)
        || sandbox.0.state_stack.is_combat_paused()
    {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut chosen: Option<usize> = None;
    let mut do_reroll = false;
    let fit = fit_window(ctx, 620.0, 0.35);

    egui::Window::new("出口房门预告")
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(
            egui::Align2::CENTER_TOP,
            egui::vec2(0.0, if fit.compact { 8.0 } else { 14.0 }),
        )
        .max_width(fit.width)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for d in &sandbox.0.doors {
                    let text =
                        format!("[{}] {} ({})", d.index + 1, d.reward.label(), d.next_kind.label());
                    if ui.button(text).clicked() {
                        chosen = Some(d.index);
                    }
                }
                if sandbox.0.rerolls_left > 0
                    && sandbox.0.director.depth + 1 < sandbox.0.director.total_rooms
                    && ui
                        .button(format!("重随门 ({})", sandbox.0.rerolls_left))
                        .clicked()
                {
                    do_reroll = true;
                }
            });
        });

    if let Some(i) = chosen {
        let _ = sandbox.0.enter_door(i);
        sandbox.0.save_dirty_run = true;
    } else if do_reroll {
        sandbox.0.reroll_doors();
    }
}

fn draw_shop_or_npc_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if sandbox.0.state_stack.is_combat_paused() {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    match sandbox.0.state_stack.flow {
        RunFlow::RoomShop => {
            let mut buy_idx: Option<usize> = None;
            let fit = fit_window(ctx, 440.0, 0.88);
            egui::Window::new("鬼市货摊 · 香火交易")
                .collapsible(false)
                .resizable(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 12.0))
                .default_width(fit.width)
                .max_width(fit.width)
                .max_height(fit.max_height)
                .show(ctx, |ui| {
                    ui.label(format!("当前香火钱：{}", sandbox.0.coins));
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("shop_scroll")
                        .max_height((fit.max_height - 92.0).max(100.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (i, offer) in sandbox.0.shop_offers.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.strong(offer.name);
                                        ui.small(offer.desc);
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let enabled =
                                                !offer.sold && sandbox.0.coins >= offer.cost;
                                            let label = if offer.sold {
                                                "已售罄".into()
                                            } else {
                                                format!("购买 ({})", offer.cost)
                                            };
                                            if ui
                                                .add_enabled(enabled, egui::Button::new(label))
                                                .clicked()
                                            {
                                                buy_idx = Some(i);
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                            }
                        });
                    ui.small("提示：购买盲盒将嵌套弹出三选一，选完自动回到商店。");
                });
            if let Some(i) = buy_idx {
                sandbox.0.buy_shop_offer(i);
            }
        }
        RunFlow::RoomNpc if !sandbox.0.npc_resolved => {
            let mut choice: Option<bool> = None;
            let fit = fit_window(ctx, 420.0, 0.80);
            egui::Window::new("忘川茶棚 · 奇遇")
                .collapsible(false)
                .resizable(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 12.0))
                .default_width(fit.width)
                .max_width(fit.width)
                .max_height(fit.max_height)
                .show(ctx, |ui| {
                    ui.label("茶棚掌柜悄悄递来两样物件：");
                    ui.add_space(6.0);
                    if ui.button("领受香火符箓（免费请神三选一）").clicked() {
                        choice = Some(true);
                    }
                    if ui.button("饮还魂老茶（回满气血 +40 香火钱）").clicked() {
                        choice = Some(false);
                    }
                });
            if let Some(take_boon) = choice {
                sandbox.0.resolve_npc_choice(take_boon);
            }
        }
        _ => {}
    }
}

fn draw_boon_draft_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.draft_pending || sandbox.0.draft_options.is_empty() {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut picked: Option<usize> = None;
    let mut do_reroll = false;
    let mut do_skip = false;
    let fit = fit_window(ctx, 560.0, 0.92);

    egui::Window::new("香火符箓 · 诸神敕令 (Boon Draft)")
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.label("请神降灵——选择一道神敕借入本局判官笔：");
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("boon_draft_scroll")
                .max_height((fit.max_height - 104.0).max(110.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (idx, opt) in sandbox.0.draft_options.iter().enumerate() {
                        ui.group(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(format!("[{}] {}", opt.rarity.label(), opt.boon.name));
                                let god_label = match opt.boon.god.as_str() {
                                    "thunder" => "雷部天尊",
                                    "stove" => "司灶神君",
                                    "dragon" => "四海龙君",
                                    "wood" => "山鬼·句芒",
                                    "moon" => "太阴星君",
                                    "earth" => "后土娘娘",
                                    "duo" => "双重神敕 / 共鸣",
                                    _ => &opt.boon.god,
                                };
                                ui.label(format!("({god_label} · {:?})", opt.boon.slot));
                            });
                            ui.label(&opt.boon.summary);
                            if let Some(old) = &opt.replaces_existing {
                                ui.colored_label(
                                    egui::Color32::from_rgb(195, 65, 45),
                                    format!("替换槽位：{old}（自动升阶稀有度）"),
                                );
                            }
                            if ui.button("领受此敕").clicked() {
                                picked = Some(idx);
                            }
                        });
                        ui.add_space(4.0);
                    }
                });

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let rerolls = sandbox.0.rerolls_left;
                if ui
                    .add_enabled(rerolls > 0, egui::Button::new(format!("起卦重随 ({rerolls})")))
                    .clicked()
                {
                    do_reroll = true;
                }
                if ui.button("跳过").clicked() {
                    do_skip = true;
                }
            });
        });

    if let Some(idx) = picked {
        sandbox.0.pick_draft(idx);
    } else if do_reroll {
        sandbox.0.reroll_draft();
    } else if do_skip {
        sandbox.0.close_draft();
    }
}

fn draw_settlement_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if sandbox.0.state_stack.flow != RunFlow::Settlement {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut go_hub = false;
    let mut restart = false;
    let fit = fit_window(ctx, 460.0, 0.90);

    egui::Window::new(if sandbox.0.settlement_victory {
        "通关结算 · 鬼市已平"
    } else {
        "魂归汤池 · 本局结算"
    })
    .collapsible(false)
    .resizable(false)
    .constrain(true)
    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    .default_width(fit.width)
    .max_width(fit.width)
    .max_height(fit.max_height)
    .show(ctx, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("settlement_scroll")
            .max_height((fit.max_height - 40.0).max(120.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.label(&sandbox.0.settlement_reason);
                ui.separator();
                ui.label(format!(
                    "路线：{} · {}（第 {}/{} 室）",
                    sandbox.0.selected_route.display_name(),
                    sandbox.0.director.biome.display_name(),
                    sandbox.0.director.depth,
                    sandbox.0.director.total_rooms
                ));
                ui.label(format!(
                    "法器：{} | 星盘已点亮：{}/{}",
                    sandbox.0.weapon_aspect.display_name(),
                    sandbox.0.hex_tree.unlocked.len(),
                    sandbox.0.hex_catalog.len()
                ));
                ui.label(format!(
                    "斩杀数：{} | 神敕数：{} | 香火钱：{}",
                    sandbox.0.kills,
                    sandbox.0.boons.owned.len(),
                    sandbox.0.coins
                ));
                ui.label(format!(
                    "累计局数：{} | 死亡次数：{}",
                    sandbox.0.facts.get_counter("runs_count"),
                    sandbox.0.facts.get_counter("death_count")
                ));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("返回忘川茶肆（触发死后剧情）").clicked() {
                        go_hub = true;
                    }
                    if ui.button("直接再来一局").clicked() {
                        restart = true;
                    }
                });
            });
    });

    if go_hub {
        sandbox.0.return_to_hub();
    } else if restart {
        sandbox.0.start_new_run();
    }
}

fn draw_debug_panel(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<DebugUiState>,
    mut sandbox: ResMut<SandboxRes>,
    mut view: ResMut<ViewState>,
) {
    if !ui_state.open {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let fit = fit_window(ctx, 370.0, 0.90);
    egui::Window::new("幽冥调试台 (F1)")
        .constrain(true)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 12.0))
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.heading("快捷控制 & 跳房");
            ui.checkbox(&mut sandbox.0.god_mode, "不灭阴籍（锁血）");
            ui.checkbox(&mut sandbox.0.infinite_magick, "真炁不竭");
            ui.checkbox(&mut view.show_hitbox, "显示 Hitbox / 无敌帧 (H)");

            ui.horizontal_wrapped(|ui| {
                if ui.button("回茶肆 Hub").clicked() {
                    sandbox.0.return_to_hub();
                }
                if ui.button("满卦象").clicked() {
                    sandbox.0.player.hex_charge = sandbox.0.player.hex_max_charge;
                }
                if ui.button("+2 星位点").clicked() {
                    sandbox.0.hex_tree.star_points += 2;
                }
                if ui.button("清空敌人").clicked() {
                    sandbox.0.enemies.clear();
                }
                if ui.button("商店").clicked() {
                    let _ = sandbox.0.jump_to_room_kind(RoomKind::Shop);
                }
                if ui.button("奇遇").clicked() {
                    let _ = sandbox.0.jump_to_room_kind(RoomKind::Npc);
                }
                if ui.button("精英").clicked() {
                    let _ = sandbox.0.jump_to_room_kind(RoomKind::Elite);
                }
                if ui.button("黑白无常").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::GhostMarket, RoomKind::Boss);
                }
                if ui.button("奈何血河").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::BloodRiver, RoomKind::Combat);
                }
                if ui.button("河伯化身").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::BloodRiver, RoomKind::Boss);
                }
                if ui.button("钟馗试炼").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::WrongfulCity, RoomKind::Boss);
                }
                if ui.button("阎罗天子").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::SenluoPalace, RoomKind::Boss);
                }
                if ui.button("纸嫁衣").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::PaperVillage, RoomKind::Boss);
                }
                if ui.button("南天门").clicked() {
                    let _ = sandbox
                        .0
                        .jump_to_biome(game_core::room::layout::BiomeId::SouthGate, RoomKind::Boss);
                }
            });

            ui.separator();
            ui.heading("WorldFacts 对话调试器");
            ui.horizontal_wrapped(|ui| {
                if ui.button("+死亡死于无常").clicked() {
                    sandbox.0.facts.set_flag("killed_by_boss_wuchang");
                    sandbox.0.facts.inc_counter("death_count", 1);
                    sandbox.0.save_dirty_meta = true;
                }
                if ui.button("+5次死亡").clicked() {
                    sandbox.0.facts.inc_counter("death_count", 5);
                    sandbox.0.save_dirty_meta = true;
                }
                if ui.button("+达成雷火炼殿").clicked() {
                    sandbox.0.facts.set_flag("has_duo_thunder_fire");
                    sandbox.0.save_dirty_meta = true;
                }
                if ui.button("+通关鬼市").clicked() {
                    sandbox.0.facts.set_flag("cleared_biome_1");
                    sandbox.0.save_dirty_meta = true;
                }
            });

            ui.separator();
            ui.heading("一键降敕");
            let rarities = [
                (BoonRarity::Common, "凡品"),
                (BoonRarity::Rare, "良品"),
                (BoonRarity::Epic, "极品"),
                (BoonRarity::Heroic, "绝品"),
            ];
            ui.horizontal(|ui| {
                for (i, (_, label)) in rarities.iter().enumerate() {
                    ui.selectable_value(&mut ui_state.selected_rarity, i, *label);
                }
            });
            let chosen_rarity = rarities[ui_state.selected_rarity].0;

            let mut to_grant: Option<String> = None;
            egui::ScrollArea::vertical()
                .id_salt("boon_grant_scroll")
                .max_height(130.0)
                .show(ui, |ui| {
                    for b in &sandbox.0.catalog {
                        let owned = sandbox.0.boons.has_boon(&b.id);
                        let label = if owned {
                            format!("✓ {} [{:?}]", b.name, b.tier)
                        } else {
                            format!("{} [{:?}]", b.name, b.tier)
                        };
                        if ui.button(label).clicked() {
                            to_grant = Some(b.id.clone());
                        }
                    }
                });
            if let Some(id) = to_grant {
                sandbox.0.grant_boon_by_id(&id, chosen_rarity);
            }

            ui.separator();
            ui.heading("五阶段伤害溯源 Trace");
            egui::ScrollArea::vertical()
                .id_salt("trace_scroll")
                .max_height(130.0)
                .show(ui, |ui| {
                    for (i, entry) in sandbox.0.damage_logs.iter().rev().enumerate() {
                        let header = format!("{:?} -> {:.1}", entry.source, entry.total);
                        egui::CollapsingHeader::new(header)
                            .id_salt(("trace", i))
                            .default_open(i == 0)
                            .show(ui, |ui| {
                                for step in &entry.steps {
                                    ui.monospace(format!(
                                        "[{:?}] {}: {:.1} -> {:.1}",
                                        step.phase, step.label, step.before, step.after
                                    ));
                                }
                            });
                    }
                });
        });
}
