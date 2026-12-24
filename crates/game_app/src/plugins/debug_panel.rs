use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin};
use game_core::boons::graph::BoonRarity;
use game_core::combat::weapon::WeaponAspectId;
use game_core::dialogue::HUB_NPCS;
use game_core::room::layout::RoomKind;
use game_core::state::RunFlow;

use crate::plugins::combat_sandbox::{SandboxRes, UiPointerState, ViewState};
use crate::plugins::ui_theme::{
    capacity_gauge, deity_display, door_accent_color, metric_cell, palette, paper_card,
    primary_cta_button, rarity_color, seal_badge, secondary_button, section_heading,
    EMBEDDED_CJK_FONT,
};
use crate::save_store::SavePaths;

#[derive(Resource, Default)]
pub struct DebugUiState {
    pub open: bool,
    pub build_open: bool,
    pub shop_panel_open: bool,
    pub selected_rarity: usize,
    pub fonts_loaded: bool,
}

pub struct DebugPanelPlugin;

impl DebugPanelPlugin {
    pub(crate) fn add_ui_systems(app: &mut App) {
        app.init_resource::<DebugUiState>().add_systems(
            Update,
            (
                ensure_cjk_font,
                sync_egui_responsive_style,
                sync_ui_pointer_state,
                toggle_debug_keys,
                draw_hub_quick_bar,
                draw_hub_overlay,
                draw_weapon_rack_overlay,
                draw_arcana_overlay,
                draw_hex_tree_overlay,
                draw_build_overlay,
                draw_dialogue_overlay,
                draw_door_bar,
                draw_shop_or_npc_overlay,
                draw_boon_draft_overlay,
                draw_hammer_draft_overlay,
                draw_pom_upgrade_overlay,
                draw_settlement_overlay,
                draw_debug_panel,
            ),
        );
    }
}

impl Plugin for DebugPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin);
        Self::add_ui_systems(app);
    }
}

fn sync_ui_pointer_state(mut contexts: EguiContexts, mut ui_ptr: ResMut<UiPointerState>) {
    ui_ptr.pointer_over_ui = contexts
        .try_ctx_mut()
        .is_some_and(|ctx| ctx.is_pointer_over_area() || ctx.wants_pointer_input());
}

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

/// 水墨国风 egui 主题：宣纸底、浓墨字、朱砂印、泥金描边（UI/UX Pro Max Design Tokens）
fn apply_ink_wash_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();

    visuals.window_fill = palette::PAPER_BASE;
    visuals.panel_fill = palette::PAPER_SUNKEN;
    visuals.extreme_bg_color = palette::PAPER_SUNKEN;
    visuals.faint_bg_color = egui::Color32::from_rgba_unmultiplied(48, 44, 40, 12);
    visuals.override_text_color = Some(palette::INK_PRIMARY);
    visuals.window_rounding = egui::Rounding::same(6.0);
    visuals.menu_rounding = egui::Rounding::same(4.0);
    visuals.window_stroke = egui::Stroke::new(1.5_f32, palette::INK_BORDER);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 18.0,
        spread: 0.0,
        color: egui::Color32::from_rgba_unmultiplied(24, 20, 18, 52),
    };

    visuals.selection.bg_fill = palette::VERMILION;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, palette::PAPER_TEXT_LIGHT);

    visuals.widgets.noninteractive.bg_fill = palette::PAPER_SUNKEN;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, palette::INK_HAIRLINE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, palette::INK_PRIMARY);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(4.0);

    visuals.widgets.inactive.bg_fill = palette::PAPER_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = palette::PAPER_ELEVATED;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, palette::INK_HAIRLINE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, palette::INK_PRIMARY);
    visuals.widgets.inactive.rounding = egui::Rounding::same(4.0);

    visuals.widgets.hovered.bg_fill = palette::PAPER_HOVER;
    visuals.widgets.hovered.weak_bg_fill = palette::PAPER_HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.4_f32, palette::GOLD_GILDED);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.1_f32, palette::VERMILION);
    visuals.widgets.hovered.rounding = egui::Rounding::same(4.0);

    visuals.widgets.active.bg_fill = palette::VERMILION;
    visuals.widgets.active.weak_bg_fill = palette::VERMILION;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.4_f32, palette::INK_PRIMARY);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.1_f32, palette::PAPER_TEXT_LIGHT);
    visuals.widgets.active.rounding = egui::Rounding::same(4.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(14.0);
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
    let compact = rect.height() < 540.0 || rect.width() < 900.0;
    let margin_x = if compact { 24.0 } else { 40.0 };
    let margin_y = if compact { 18.0 } else { 44.0 };
    let width = (rect.width() - margin_x).clamp(260.0, ideal_width);
    let max_height = ((rect.height() - margin_y) * max_height_ratio).max(170.0);
    ScreenFit {
        width,
        max_height,
        compact,
    }
}

/// 动态适配移动端 / 紧凑屏幕的 egui 间距与字号（严格 4px/8px 节奏，保持触控热区高度）
fn sync_egui_responsive_style(mut contexts: EguiContexts, mut last_compact: Local<Option<bool>>) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let rect = ctx.screen_rect();
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let compact = rect.height() < 540.0 || rect.width() < 900.0;
    if *last_compact == Some(compact) {
        return;
    }
    *last_compact = Some(compact);

    let mut style = (*ctx.style()).clone();
    style.wrap_mode = Some(egui::TextWrapMode::Wrap);
    if compact {
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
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
            egui::FontId::new(11.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(15.5, egui::FontFamily::Proportional),
        );
    } else {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(14.0);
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
        } else if !matches!(
            sandbox.0.state_stack.flow,
            RunFlow::Hub | RunFlow::Settlement
        ) {
            sandbox.0.open_hex_tree();
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        ui.build_open = !ui.build_open;
    }
    if keys.just_pressed(KeyCode::KeyM) && sandbox.0.state_stack.flow == RunFlow::Hub {
        sandbox.0.toggle_hub_overview();
    }
    if keys.just_pressed(KeyCode::Escape) {
        if sandbox.0.weapon_rack_open {
            sandbox.0.close_weapon_rack();
        } else if sandbox.0.arcana_open {
            sandbox.0.close_arcana_board();
        } else if sandbox.0.hub_overview_open {
            sandbox.0.toggle_hub_overview();
        } else if sandbox.0.hex_tree_open {
            sandbox.0.close_hex_tree();
        } else if ui.build_open {
            ui.build_open = false;
        } else if ui.shop_panel_open {
            ui.shop_panel_open = false;
        }
    }
    if sandbox.0.active_dialogue.is_some()
        && (keys.just_pressed(KeyCode::Space)
            || keys.just_pressed(KeyCode::Enter)
            || keys.just_pressed(KeyCode::KeyE))
    {
        sandbox.0.advance_dialogue();
    }
}

/// 可走动忘川茶肆庭院右上角极简快捷条（不遮挡演武坪与设施，保留一键总览面板入口）
fn draw_hub_quick_bar(
    mut contexts: EguiContexts,
    mut sandbox: ResMut<SandboxRes>,
    touch: Option<Res<crate::plugins::touch_controls::TouchControlsState>>,
) {
    if sandbox.0.state_stack.flow != RunFlow::Hub || sandbox.0.state_stack.is_combat_paused() {
        return;
    }
    if touch.as_ref().is_some_and(|t| t.enabled) {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut open_overview = false;
    let mut quick_start = false;
    egui::Window::new("hub_quick_bar")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-18.0, 12.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("庭院自由试招 · 靠近设施按 [E]")
                        .color(palette::INK_SECONDARY)
                        .size(12.0),
                );
                if secondary_button(ui, "茶肆总览 [M]", true, egui::vec2(0.0, 28.0)).clicked() {
                    open_overview = true;
                }
                if primary_cta_button(ui, "立即出巡", palette::VERMILION, egui::vec2(0.0, 28.0))
                    .clicked()
                {
                    quick_start = true;
                }
            });
        });

    if open_overview {
        sandbox.0.toggle_hub_overview();
    } else if quick_start {
        sandbox.0.start_new_run();
    }
}

/// 忘川茶肆 · 往生渡总览弹窗（按 M 或点右上角「茶肆总览」弹出，默认让玩家在庭院自由移动与演武）
fn draw_hub_overlay(
    mut contexts: EguiContexts,
    mut sandbox: ResMut<SandboxRes>,
    mut save_paths: ResMut<SavePaths>,
) {
    if sandbox.0.state_stack.flow != RunFlow::Hub
        || !sandbox.0.hub_overview_open
        || sandbox.0.active_dialogue.is_some()
        || sandbox.0.arcana_open
        || sandbox.0.weapon_rack_open
        || sandbox.0.hex_tree_open
    {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut talk_npc: Option<&'static str> = None;
    let mut start_route: Option<game_core::room::layout::RouteId> = None;
    let mut continue_run = false;
    let mut open_arcana = false;
    let mut expand_arcana = false;
    let mut toggle_incense: Option<bool> = None;
    let mut toggle_oath: Option<bool> = None;
    let mut chosen_weapon: Option<WeaponAspectId> = None;
    let mut close_overview = false;

    let resume_summary = save_paths
        .pending_run_save
        .as_ref()
        .map(|s| format!("{} · 第 {} 室", s.biome.display_name(), s.depth));
    let fit = fit_window(ctx, 820.0, 0.94);
    let two_col = fit.width >= 640.0;

    egui::Window::new("忘川茶肆 · 往生渡")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("hub_scroll")
                .max_height((fit.max_height - 16.0).max(150.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // ── 顶部卷首题签与返回庭院按钮 ──────────────────────────
                    ui.horizontal_wrapped(|ui| {
                        seal_badge(ui, "往生渡", palette::VERMILION, palette::PAPER_TEXT_LIGHT);
                        ui.label(
                            egui::RichText::new("忘川茶肆 · 总览面板")
                                .color(palette::INK_PRIMARY)
                                .strong()
                                .size(if fit.compact { 18.0 } else { 21.0 }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_button(ui, "返回庭院试招", true, egui::vec2(110.0, 30.0))
                                .clicked()
                            {
                                close_overview = true;
                            }
                        });
                    });

                    ui.add_space(6.0);
                    let runs = sandbox.0.facts.get_counter("runs_count");
                    let deaths = sandbox.0.facts.get_counter("death_count");
                    let merit = sandbox.0.meta_settings.merit;
                    let dr = sandbox.0.meta_settings.damage_reduction() * 100.0;
                    ui.columns(4, |cols| {
                        metric_cell(&mut cols[0], "累计出巡", &format!("{runs} 次"), palette::INK_PRIMARY);
                        metric_cell(&mut cols[1], "魂归汤池", &format!("{deaths} 次"), palette::INDIGO_NIGHT);
                        metric_cell(&mut cols[2], "功德香火", &format!("{merit}"), palette::GOLD_GILDED);
                        metric_cell(&mut cols[3], "香火减伤", &format!("{dr:.0}%"), palette::VERMILION);
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let draw_prep_column = |ui: &mut egui::Ui,
                                            chosen_weapon: &mut Option<WeaponAspectId>,
                                            open_arcana: &mut bool,
                                            expand_arcana: &mut bool,
                                            toggle_incense: &mut Option<bool>,
                                            toggle_oath: &mut Option<bool>| {
                        section_heading(ui, "欧冶子炉台 · 切换法器");
                        egui::Grid::new("hub_weapon_grid")
                            .num_columns(2)
                            .spacing([6.0, 6.0])
                            .show(ui, |ui| {
                                let col_w = ((ui.available_width() - 6.0) * 0.5).max(110.0);
                                for (idx, &w) in WeaponAspectId::ALL.iter().enumerate() {
                                    let selected = sandbox.0.weapon_aspect == w;
                                    let bg = if selected {
                                        palette::VERMILION_SOFT
                                    } else {
                                        palette::PAPER_ELEVATED
                                    };
                                    let border = if selected {
                                        palette::VERMILION
                                    } else {
                                        palette::INK_HAIRLINE
                                    };
                                    let btn = egui::Button::new(
                                        egui::RichText::new(w.display_name())
                                            .color(if selected {
                                                palette::VERMILION
                                            } else {
                                                palette::INK_PRIMARY
                                            })
                                            .strong(),
                                    )
                                    .fill(bg)
                                    .stroke(egui::Stroke::new(
                                        if selected { 1.5_f32 } else { 1.0_f32 },
                                        border,
                                    ))
                                    .rounding(egui::Rounding::same(4.0))
                                    .min_size(egui::vec2(col_w, 34.0));
                                    if ui.add(btn).on_hover_text(w.summary()).clicked() {
                                        *chosen_weapon = Some(w);
                                    }
                                    if idx % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                        ui.add_space(3.0);
                        paper_card(
                            palette::PAPER_SUNKEN,
                            palette::INK_HAIRLINE,
                            egui::Margin::symmetric(8.0, 5.0),
                        )
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(sandbox.0.weapon_aspect.summary())
                                    .color(palette::INK_SECONDARY)
                                    .size(12.0),
                            );
                        });

                        ui.add_space(10.0);
                        section_heading(ui, "命格符盘与契约");

                        let used = sandbox.0.arcana_board.used_capacity(&sandbox.0.arcana_catalog);
                        let cap = sandbox.0.arcana_board.capacity;
                        let can_expand = cap < game_core::meta::MetaSettings::ARCANA_MAX_CAPACITY
                            && merit >= game_core::meta::MetaSettings::ARCANA_EXPAND_COST;

                        paper_card(
                            palette::PAPER_ELEVATED,
                            palette::INK_HAIRLINE,
                            egui::Margin::symmetric(10.0, 8.0),
                        )
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("神识容量 {used} / {cap}"))
                                        .strong()
                                        .color(palette::INK_PRIMARY),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    seal_badge(
                                        ui,
                                        "局内星盘 F3",
                                        palette::GOLD_SOFT,
                                        palette::GOLD_GILDED,
                                    );
                                });
                            });
                            ui.add_space(4.0);
                            capacity_gauge(ui, used as usize, cap as usize, palette::GOLD_GILDED, 7.0);
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if secondary_button(ui, "配置命格符盘", true, egui::vec2(0.0, 32.0))
                                    .clicked()
                                {
                                    *open_arcana = true;
                                }
                                let expand_label =
                                    if cap >= game_core::meta::MetaSettings::ARCANA_MAX_CAPACITY {
                                        "神识已满级".to_owned()
                                    } else {
                                        format!(
                                            "扩充 +1（{} 功德）",
                                            game_core::meta::MetaSettings::ARCANA_EXPAND_COST
                                        )
                                    };
                                if secondary_button(
                                    ui,
                                    &expand_label,
                                    can_expand,
                                    egui::vec2(0.0, 32.0),
                                )
                                .clicked()
                                {
                                    *expand_arcana = true;
                                }
                            });
                        });

                        ui.add_space(6.0);
                        let mut incense = sandbox.0.meta_settings.incense_mode_enabled;
                        if ui
                            .checkbox(
                                &mut incense,
                                "人间香火（每次战死 +2% 永久减伤，上限 80%）",
                            )
                            .changed()
                        {
                            *toggle_incense = Some(incense);
                        }
                        let mut oath = sandbox.0.meta_settings.oath_hard_armor;
                        if ui
                            .checkbox(
                                &mut oath,
                                "天劫契 · 重甲（敌气血护甲 +30%，功德 +50%）",
                            )
                            .changed()
                        {
                            *toggle_oath = Some(oath);
                        }
                    };

                    let draw_departure_column =
                        |ui: &mut egui::Ui,
                         talk_npc: &mut Option<&'static str>,
                         start_route: &mut Option<game_core::room::layout::RouteId>,
                         continue_run: &mut bool| {
                            section_heading(ui, "茶肆故人 · 剧情对话");
                            ui.horizontal_wrapped(|ui| {
                                for (id, name) in HUB_NPCS {
                                    let unread = sandbox.0.npc_has_unread_dialogue(id);
                                    let lbl = if unread {
                                        format!("与「{name}」交谈 [!]")
                                    } else {
                                        format!("与「{name}」交谈")
                                    };
                                    if secondary_button(ui, &lbl, true, egui::vec2(0.0, 32.0))
                                        .clicked()
                                    {
                                        *talk_npc = Some(*id);
                                    }
                                }
                            });

                            ui.add_space(10.0);
                            section_heading(ui, "择路出巡");

                            if let Some(ref summary) = resume_summary {
                                paper_card(
                                    palette::GOLD_SOFT,
                                    palette::GOLD_GILDED,
                                    egui::Margin::symmetric(10.0, 8.0),
                                )
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new("发现未竟出巡存档")
                                                    .strong()
                                                    .color(palette::GOLD_GILDED),
                                            );
                                            ui.label(
                                                egui::RichText::new(summary)
                                                    .color(palette::INK_SECONDARY)
                                                    .size(12.0),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if primary_cta_button(
                                                    ui,
                                                    "断点续玩",
                                                    palette::GOLD_GILDED,
                                                    egui::vec2(92.0, 34.0),
                                                )
                                                .clicked()
                                                {
                                                    *continue_run = true;
                                                }
                                            },
                                        );
                                    });
                                });
                                ui.add_space(6.0);
                            }

                            paper_card(
                                palette::INDIGO_SOFT,
                                palette::INDIGO_NIGHT,
                                egui::Margin::symmetric(10.0, 8.0),
                            )
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    seal_badge(
                                        ui,
                                        "下行路线",
                                        palette::INDIGO_NIGHT,
                                        palette::PAPER_TEXT_LIGHT,
                                    );
                                    ui.label(
                                        egui::RichText::new("闯九幽 · 鬼市灯街")
                                            .strong()
                                            .color(palette::INK_PRIMARY),
                                    );
                                });
                                ui.label(
                                    egui::RichText::new(
                                        "鬼市灯街 → 奈何血河 → 枉死城 → 森罗殿（阎罗天子）",
                                    )
                                    .color(palette::INK_SECONDARY)
                                    .size(11.5),
                                );
                                ui.add_space(4.0);
                                let full_w = ui.available_width();
                                if primary_cta_button(
                                    ui,
                                    "启程 · 下行闯九幽",
                                    palette::INDIGO_NIGHT,
                                    egui::vec2(full_w, 36.0),
                                )
                                .clicked()
                                {
                                    *start_route =
                                        Some(game_core::room::layout::RouteId::Underworld);
                                }
                            });

                            ui.add_space(6.0);

                            paper_card(
                                palette::VERMILION_SOFT,
                                palette::VERMILION,
                                egui::Margin::symmetric(10.0, 8.0),
                            )
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    seal_badge(
                                        ui,
                                        "上行路线",
                                        palette::VERMILION,
                                        palette::PAPER_TEXT_LIGHT,
                                    );
                                    ui.label(
                                        egui::RichText::new("登天门 · 纸扎荒村")
                                            .strong()
                                            .color(palette::INK_PRIMARY),
                                    );
                                });
                                ui.label(
                                    egui::RichText::new(
                                        "纸扎荒村 → 蜀道雾栈 → 崩坏瑶池 → 南天门（天兵都统）",
                                    )
                                    .color(palette::INK_SECONDARY)
                                    .size(11.5),
                                );
                                ui.add_space(4.0);
                                let full_w = ui.available_width();
                                if primary_cta_button(
                                    ui,
                                    "启程 · 上行登天门",
                                    palette::VERMILION,
                                    egui::vec2(full_w, 36.0),
                                )
                                .clicked()
                                {
                                    *start_route =
                                        Some(game_core::room::layout::RouteId::HeavenGate);
                                }
                            });
                        };

                    if two_col {
                        ui.columns(2, |cols| {
                            draw_prep_column(
                                &mut cols[0],
                                &mut chosen_weapon,
                                &mut open_arcana,
                                &mut expand_arcana,
                                &mut toggle_incense,
                                &mut toggle_oath,
                            );
                            draw_departure_column(
                                &mut cols[1],
                                &mut talk_npc,
                                &mut start_route,
                                &mut continue_run,
                            );
                        });
                    } else {
                        draw_departure_column(
                            ui,
                            &mut talk_npc,
                            &mut start_route,
                            &mut continue_run,
                        );
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        draw_prep_column(
                            ui,
                            &mut chosen_weapon,
                            &mut open_arcana,
                            &mut expand_arcana,
                            &mut toggle_incense,
                            &mut toggle_oath,
                        );
                    }
                });
        });

    if let Some(w) = chosen_weapon {
        sandbox.0.set_weapon_aspect(w);
    }
    if let Some(npc) = talk_npc {
        sandbox.0.toggle_hub_overview();
        sandbox.0.open_npc_dialogue(npc);
    }
    if open_arcana {
        sandbox.0.toggle_hub_overview();
        sandbox.0.open_arcana_board();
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
    if close_overview {
        sandbox.0.toggle_hub_overview();
    } else if let Some(route) = start_route {
        sandbox.0.start_run_on_route(route);
    } else if continue_run {
        if let Some(run) = save_paths.pending_run_save.take() {
            sandbox.0.apply_run_save(run);
        }
    }
}

/// 欧冶子兵器架（在茶肆庭院靠近兵器架按 [E] 打开，即选即回演武坪对着木桩试招）
fn draw_weapon_rack_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.weapon_rack_open {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut picked: Option<WeaponAspectId> = None;
    let mut close = false;
    let fit = fit_window(ctx, 640.0, 0.88);
    let num_cols = if fit.width >= 520.0 { 2 } else { 1 };

    egui::Window::new("weapon_rack_modal")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                seal_badge(ui, "兵器架", palette::VERMILION, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("欧冶子炉台 · 选择本局法器")
                        .strong()
                        .size(17.0)
                        .color(palette::INK_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "返回庭院", true, egui::vec2(84.0, 28.0)).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("选定法器后可立即前往右侧演武坪，对着练功木桩测试普攻、冲刺斩与绕后背刺。")
                    .color(palette::INK_SECONDARY)
                    .size(12.0),
            );
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .id_salt("weapon_rack_scroll")
                .max_height((fit.max_height - 96.0).max(110.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let card_w = if num_cols == 2 {
                        ((ui.available_width() - 8.0) * 0.5).max(180.0)
                    } else {
                        ui.available_width()
                    };
                    egui::Grid::new("weapon_rack_grid")
                        .num_columns(num_cols)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
                            for (idx, &w) in WeaponAspectId::ALL.iter().enumerate() {
                                let selected = sandbox.0.weapon_aspect == w;
                                ui.allocate_ui_with_layout(
                                    egui::vec2(card_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        paper_card(
                                            if selected {
                                                palette::VERMILION_SOFT
                                            } else {
                                                palette::PAPER_ELEVATED
                                            },
                                            if selected {
                                                palette::VERMILION
                                            } else {
                                                palette::INK_HAIRLINE
                                            },
                                            egui::Margin::symmetric(10.0, 8.0),
                                        )
                                        .show(ui, |ui| {
                                            ui.set_min_width(card_w - 22.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(w.display_name())
                                                        .strong()
                                                        .size(15.0)
                                                        .color(palette::INK_PRIMARY),
                                                );
                                                if selected {
                                                    seal_badge(
                                                        ui,
                                                        "已装备",
                                                        palette::VERMILION,
                                                        palette::PAPER_TEXT_LIGHT,
                                                    );
                                                }
                                            });
                                            ui.add_space(4.0);
                                            ui.label(
                                                egui::RichText::new(w.summary())
                                                    .color(palette::INK_SECONDARY)
                                                    .size(12.0),
                                            );
                                            ui.add_space(8.0);
                                            let full_w = ui.available_width();
                                            let label = if selected { "继续使用" } else { "装备此法器" };
                                            if primary_cta_button(
                                                ui,
                                                label,
                                                if selected {
                                                    palette::INDIGO_NIGHT
                                                } else {
                                                    palette::VERMILION
                                                },
                                                egui::vec2(full_w, 32.0),
                                            )
                                            .clicked()
                                            {
                                                picked = Some(w);
                                            }
                                        });
                                    },
                                );
                                if num_cols == 1 || idx % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                });
        });

    if let Some(w) = picked {
        sandbox.0.set_weapon_aspect(w);
        sandbox.0.close_weapon_rack();
    } else if close {
        sandbox.0.close_weapon_rack();
    }
}

/// 命格符盘与天劫契（庭院命格坛 [E] 或总览打开：整合神识扩充、香火模式、天劫契与逆天改命说明）
fn draw_arcana_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.arcana_open {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut toggle_id: Option<String> = None;
    let mut expand_arcana = false;
    let mut toggle_incense: Option<bool> = None;
    let mut toggle_oath: Option<bool> = None;
    let mut close = false;
    let used = sandbox.0.arcana_board.used_capacity(&sandbox.0.arcana_catalog);
    let cap = sandbox.0.arcana_board.capacity;
    let merit = sandbox.0.meta_settings.merit;
    let can_expand = cap < game_core::meta::MetaSettings::ARCANA_MAX_CAPACITY
        && merit >= game_core::meta::MetaSettings::ARCANA_EXPAND_COST;

    let fit = fit_window(ctx, 660.0, 0.92);
    let num_cols = if fit.width >= 540.0 { 2 } else { 1 };

    egui::Window::new("命格符盘")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                seal_badge(ui, "命格坛", palette::GOLD_GILDED, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("命格符盘 · 逆天改命与契约")
                        .strong()
                        .size(17.0)
                        .color(palette::INK_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("神识 {used}/{cap} · 功德 {merit}"))
                            .strong()
                            .color(palette::GOLD_GILDED),
                    );
                });
            });
            ui.add_space(4.0);
            capacity_gauge(ui, used as usize, cap as usize, palette::GOLD_GILDED, 8.0);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let expand_label = if cap >= game_core::meta::MetaSettings::ARCANA_MAX_CAPACITY {
                    "神识已满级".to_owned()
                } else {
                    format!(
                        "功德扩充 +1（耗 {} 功德）",
                        game_core::meta::MetaSettings::ARCANA_EXPAND_COST
                    )
                };
                if secondary_button(ui, &expand_label, can_expand, egui::vec2(0.0, 28.0)).clicked()
                {
                    expand_arcana = true;
                }
                let mut incense = sandbox.0.meta_settings.incense_mode_enabled;
                if ui.checkbox(&mut incense, "人间香火（死后永久+2%减伤）").changed() {
                    toggle_incense = Some(incense);
                }
                let mut oath = sandbox.0.meta_settings.oath_hard_armor;
                if ui.checkbox(&mut oath, "天劫契（敌+30% 功德+50%）").changed() {
                    toggle_oath = Some(oath);
                }
            });
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("arcana_scroll")
                .max_height((fit.max_height - 154.0).max(100.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let card_w = if num_cols == 2 {
                        ((ui.available_width() - 8.0) * 0.5).max(180.0)
                    } else {
                        ui.available_width()
                    };
                    egui::Grid::new("arcana_grid")
                        .num_columns(num_cols)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
                            for (idx, card) in sandbox.0.arcana_catalog.iter().enumerate() {
                                let eq = sandbox.0.arcana_board.is_equipped(&card.id);
                                let can_equip = eq || used + card.cost <= cap;
                                let extra_note = if card.id == "arcana_vitality" {
                                    "（附赠 +1 次「逆天改命」死里逃生）"
                                } else {
                                    ""
                                };
                                ui.allocate_ui_with_layout(
                                    egui::vec2(card_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        paper_card(
                                            if eq {
                                                palette::GOLD_SOFT
                                            } else {
                                                palette::PAPER_ELEVATED
                                            },
                                            if eq {
                                                palette::GOLD_GILDED
                                            } else {
                                                palette::INK_HAIRLINE
                                            },
                                            egui::Margin::symmetric(10.0, 8.0),
                                        )
                                        .show(ui, |ui| {
                                            ui.set_min_width(card_w - 22.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&card.name)
                                                        .strong()
                                                        .color(palette::INK_PRIMARY),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        seal_badge(
                                                            ui,
                                                            &format!("神识 {}", card.cost),
                                                            if eq {
                                                                palette::GOLD_GILDED
                                                            } else {
                                                                palette::PAPER_SUNKEN
                                                            },
                                                            if eq {
                                                                palette::PAPER_TEXT_LIGHT
                                                            } else {
                                                                palette::INK_SECONDARY
                                                            },
                                                        );
                                                    },
                                                );
                                            });
                                            ui.add_space(3.0);
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{}{}",
                                                    card.desc, extra_note
                                                ))
                                                .color(palette::INK_SECONDARY)
                                                .size(12.0),
                                            );
                                            ui.add_space(6.0);
                                            let full_w = ui.available_width();
                                            let clicked = if eq {
                                                secondary_button(
                                                    ui,
                                                    "卸下符箓",
                                                    true,
                                                    egui::vec2(full_w, 30.0),
                                                )
                                                .clicked()
                                            } else {
                                                ui.add_enabled_ui(can_equip, |ui| {
                                                    primary_cta_button(
                                                        ui,
                                                        "镶嵌此符",
                                                        palette::VERMILION,
                                                        egui::vec2(full_w, 30.0),
                                                    )
                                                })
                                                .inner
                                                .clicked()
                                            };
                                            if clicked {
                                                toggle_id = Some(card.id.clone());
                                            }
                                        });
                                    },
                                );
                                if num_cols == 1 || idx % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                });

            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_cta_button(
                    ui,
                    "完成并返回庭院",
                    palette::INDIGO_NIGHT,
                    egui::vec2(140.0, 34.0),
                )
                .clicked()
                {
                    close = true;
                }
            });
        });

    if let Some(id) = toggle_id {
        sandbox.0.toggle_arcana_card(&id);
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
    if close {
        sandbox.0.close_arcana_board();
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
    let unlocked_cnt = sandbox.0.hex_tree.unlocked.len();
    let total_cnt = sandbox.0.hex_catalog.len();
    let fit = fit_window(ctx, 620.0, 0.92);

    egui::Window::new("观星台 · 天机卦象")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                seal_badge(ui, "观星台", palette::INDIGO_NIGHT, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("天机卦象 · 镇山大印")
                        .strong()
                        .size(17.0)
                        .color(palette::INK_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    seal_badge(
                        ui,
                        &format!("星位点 {pts}"),
                        palette::GOLD_SOFT,
                        palette::GOLD_GILDED,
                    );
                });
            });
            ui.add_space(4.0);
            capacity_gauge(ui, unlocked_cnt, total_cnt, palette::INDIGO_NIGHT, 7.0);
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("斩灭精英或首领可获星位点，用来点亮镇山大印星盘分支。")
                    .color(palette::INK_SECONDARY)
                    .size(12.0),
            );
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .id_salt("hex_tree_scroll")
                .max_height((fit.max_height - 134.0).max(100.0))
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
                            format!("前置：{}", names.join(" / "))
                        };
                        paper_card(
                            if unlocked {
                                palette::GOLD_SOFT
                            } else {
                                palette::PAPER_ELEVATED
                            },
                            if unlocked {
                                palette::GOLD_GILDED
                            } else {
                                palette::INK_HAIRLINE
                            },
                            egui::Margin::symmetric(10.0, 8.0),
                        )
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        let mark = if unlocked { "★" } else { "☆" };
                                        ui.label(
                                            egui::RichText::new(format!("{mark} {}", node.name))
                                                .strong()
                                                .color(palette::INK_PRIMARY),
                                        );
                                        seal_badge(
                                            ui,
                                            &format!("{} 星位", node.cost),
                                            palette::PAPER_SUNKEN,
                                            palette::INK_SECONDARY,
                                        );
                                    });
                                    ui.label(
                                        egui::RichText::new(&node.desc)
                                            .color(palette::INK_SECONDARY)
                                            .size(12.0),
                                    );
                                    ui.label(
                                        egui::RichText::new(req_text)
                                            .color(palette::INK_MUTED)
                                            .size(11.0),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if unlocked {
                                            seal_badge(
                                                ui,
                                                "已点亮",
                                                palette::GOLD_GILDED,
                                                palette::PAPER_TEXT_LIGHT,
                                            );
                                        } else {
                                            let resp = ui
                                                .add_enabled_ui(can_unlock, |ui| {
                                                    primary_cta_button(
                                                        ui,
                                                        "点亮星位",
                                                        palette::VERMILION,
                                                        egui::vec2(84.0, 32.0),
                                                    )
                                                })
                                                .inner;
                                            if resp.clicked() {
                                                unlock_id = Some(node.id.clone());
                                            }
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(6.0);
                    }
                });

            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "收起星盘 [F3]", true, egui::vec2(120.0, 32.0)).clicked() {
                    close = true;
                }
            });
        });

    if let Some(id) = unlock_id {
        sandbox.0.unlock_hex_node(&id);
    }
    if close {
        sandbox.0.close_hex_tree();
    }
}

/// 局内构筑总览（Tab / 移动端「构筑」按钮）：路线、法器、欧冶神锤、命格符箓、神敕等级与星盘进度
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
    let fit = fit_window(ctx, 450.0, 0.88);
    let (anchor, offset) = if fit.compact {
        (egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    } else {
        (egui::Align2::LEFT_TOP, egui::vec2(18.0, 104.0))
    };

    egui::Window::new("当前构筑 · 神敕总览")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(anchor, offset)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                seal_badge(ui, "构筑", palette::VERMILION, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("神敕与神锤总览")
                        .strong()
                        .size(16.0)
                        .color(palette::INK_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "收起", true, egui::vec2(56.0, 26.0)).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);

            paper_card(
                palette::PAPER_ELEVATED,
                palette::INK_HAIRLINE,
                egui::Margin::symmetric(10.0, 7.0),
            )
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {}（第 {}/{} 室）",
                        sandbox.0.selected_route.display_name(),
                        sandbox.0.director.biome.display_name(),
                        sandbox.0.director.depth,
                        sandbox.0.director.total_rooms
                    ))
                    .strong(),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "法器：{} | 逆天改命：{}/{} | 减伤：{:.0}% | 星盘：{}/{}",
                        sandbox.0.weapon_aspect.display_name(),
                        sandbox.0.player.death_defiances,
                        sandbox.0.player.max_death_defiances,
                        sandbox.0.effective_damage_reduction() * 100.0,
                        sandbox.0.hex_tree.unlocked.len(),
                        sandbox.0.hex_catalog.len(),
                    ))
                    .color(palette::INK_SECONDARY)
                    .size(12.0),
                );
            });

            if !sandbox.0.hammers.is_empty() {
                ui.add_space(6.0);
                section_heading(ui, &format!("已锻欧冶神锤（{}）", sandbox.0.hammers.len()));
                for h in &sandbox.0.hammers {
                    paper_card(
                        palette::GOLD_SOFT,
                        palette::GOLD_GILDED,
                        egui::Margin::symmetric(8.0, 5.0),
                    )
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            seal_badge(ui, h.tag(), palette::GOLD_GILDED, palette::PAPER_TEXT_LIGHT);
                            ui.label(egui::RichText::new(h.display_name()).strong());
                        });
                        ui.label(
                            egui::RichText::new(h.summary())
                                .color(palette::INK_SECONDARY)
                                .size(11.5),
                        );
                    });
                    ui.add_space(3.0);
                }
            }

            ui.add_space(6.0);
            section_heading(ui, &format!("已借神敕（{} 道）", sandbox.0.boons.owned.len()));
            if sandbox.0.boons.owned.is_empty() {
                ui.label(
                    egui::RichText::new("尚未借入神敕，清房拾取奖励后可请神三选一。")
                        .color(palette::INK_MUTED)
                        .size(12.0),
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("build_boons_scroll")
                    .max_height((fit.max_height - 230.0).clamp(80.0, 210.0))
                    .show(ui, |ui| {
                        for owned in &sandbox.0.boons.owned {
                            let def = sandbox.0.catalog.iter().find(|d| d.id == owned.id);
                            let name = def.map(|d| d.name.as_str()).unwrap_or(owned.id.as_str());
                            let summary = def.map(|d| d.summary.as_str()).unwrap_or("");
                            let rc = rarity_color(owned.rarity);
                            paper_card(
                                palette::PAPER_ELEVATED,
                                palette::INK_HAIRLINE,
                                egui::Margin::symmetric(8.0, 6.0),
                            )
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    seal_badge(ui, owned.rarity.label(), rc, palette::PAPER_TEXT_LIGHT);
                                    seal_badge(
                                        ui,
                                        &format!("Lv.{}", owned.level),
                                        palette::PAPER_SUNKEN,
                                        palette::INK_PRIMARY,
                                    );
                                    ui.label(
                                        egui::RichText::new(name)
                                            .strong()
                                            .color(palette::INK_PRIMARY),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{:?} · {}", owned.slot, owned.element))
                                            .color(palette::INK_MUTED)
                                            .size(11.0),
                                    );
                                });
                                if !summary.is_empty() {
                                    ui.label(
                                        egui::RichText::new(summary)
                                            .color(palette::INK_SECONDARY)
                                            .size(11.5),
                                    );
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });
            }

            ui.add_space(4.0);
            let equipped_arcana: Vec<String> = sandbox
                .0
                .arcana_catalog
                .iter()
                .filter(|c| sandbox.0.arcana_board.is_equipped(&c.id))
                .map(|c| c.name.clone())
                .collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("命格符盘：")
                        .color(palette::INK_MUTED)
                        .size(12.0),
                );
                if equipped_arcana.is_empty() {
                    ui.label(
                        egui::RichText::new("未镶嵌")
                            .color(palette::INK_SECONDARY)
                            .size(12.0),
                    );
                } else {
                    for name in equipped_arcana {
                        seal_badge(ui, &name, palette::GOLD_SOFT, palette::GOLD_GILDED);
                    }
                }
            });
        });

    if close {
        ui_state.build_open = false;
    }
}

/// 优先级对话覆盖框（Overlay::Dialogue — 卷轴底板 + 朱砂名印）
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
    let fit = fit_window(ctx, 720.0, 0.50);
    let bottom_offset = if fit.compact { -10.0 } else { -30.0 };

    egui::Window::new("dialogue_plate")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, bottom_offset))
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                seal_badge(ui, &speaker, palette::VERMILION, palette::PAPER_TEXT_LIGHT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("第 {} / {} 句", idx + 1, entry.lines.len()))
                            .color(palette::INK_MUTED)
                            .size(11.5),
                    );
                });
            });
            ui.add_space(4.0);
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("dialogue_scroll")
                .max_height((fit.max_height - 84.0).max(56.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(text)
                            .color(palette::INK_PRIMARY)
                            .size(if fit.compact { 14.5 } else { 16.5 }),
                    );
                    ui.add_space(8.0);
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cta_text = if is_last { "结束对话" } else { "继续对话" };
                if primary_cta_button(ui, cta_text, palette::VERMILION, egui::vec2(104.0, 34.0))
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

/// 出口房门快捷浮签（清房拾取奖励并开门后可见：既可走近北墙按 [E] 进门，也可直接点击/按 1-3 与重随门）
fn draw_door_bar(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.doors_unlocked
        || sandbox.0.pending_pickup.is_some()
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
    let fit = fit_window(ctx, 640.0, 0.30);

    egui::Window::new("door_wayfinder")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(
            egui::Align2::CENTER_TOP,
            egui::vec2(0.0, if fit.compact { 8.0 } else { 12.0 }),
        )
        .max_width(fit.width)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                seal_badge(ui, "北门已开", palette::INK_PRIMARY, palette::PAPER_TEXT_LIGHT);
                for d in &sandbox.0.doors {
                    let accent = door_accent_color(d.reward);
                    let text = format!(
                        "[{}] {} · {}",
                        d.index + 1,
                        d.reward.label(),
                        d.next_kind.label()
                    );
                    let btn = egui::Button::new(
                        egui::RichText::new(text).color(accent).strong(),
                    )
                    .fill(palette::PAPER_ELEVATED)
                    .stroke(egui::Stroke::new(1.4_f32, accent))
                    .rounding(egui::Rounding::same(4.0))
                    .min_size(egui::vec2(0.0, 30.0));
                    if ui.add(btn).clicked() {
                        chosen = Some(d.index);
                    }
                }
                if sandbox.0.rerolls_left > 0
                    && sandbox.0.director.depth + 1 < sandbox.0.director.total_rooms
                    && secondary_button(
                        ui,
                        &format!("重随门 ({})", sandbox.0.rerolls_left),
                        true,
                        egui::vec2(0.0, 30.0),
                    )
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

/// 鬼市货摊（实体货台走近按 [E] 购买 + 可展开清单）与忘川茶棚（奇遇二选一）
fn draw_shop_or_npc_overlay(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<DebugUiState>,
    mut sandbox: ResMut<SandboxRes>,
) {
    if sandbox.0.state_stack.is_combat_paused() {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    match sandbox.0.state_stack.flow {
        RunFlow::RoomShop => {
            // 默认允许玩家在实体商店场地内自由走动到 4 座货台前按 [E] 购买，右下角提供一键展开清单
            if !ui_state.shop_panel_open {
                let mut open_ledger = false;
                egui::Window::new("shop_quick_pill")
                    .collapsible(false)
                    .resizable(false)
                    .title_bar(false)
                    .constrain(true)
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -52.0))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("靠近货台按 [E] 购买")
                                    .color(palette::INK_SECONDARY)
                                    .size(12.0),
                            );
                            if primary_cta_button(
                                ui,
                                "展开货摊清单",
                                palette::INDIGO_NIGHT,
                                egui::vec2(0.0, 30.0),
                            )
                            .clicked()
                            {
                                open_ledger = true;
                            }
                        });
                    });
                if open_ledger {
                    ui_state.shop_panel_open = true;
                }
                return;
            }

            let mut buy_idx: Option<usize> = None;
            let mut close_ledger = false;
            let fit = fit_window(ctx, 490.0, 0.84);
            egui::Window::new("shop_ledger")
                .collapsible(false)
                .resizable(false)
                .title_bar(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 14.0))
                .default_width(fit.width)
                .max_width(fit.width)
                .max_height(fit.max_height)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        seal_badge(ui, "鬼市货摊", palette::INDIGO_NIGHT, palette::PAPER_TEXT_LIGHT);
                        ui.label(
                            egui::RichText::new("香火交易清单")
                                .strong()
                                .size(16.5)
                                .color(palette::INK_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_button(ui, "收起", true, egui::vec2(56.0, 26.0)).clicked() {
                                close_ledger = true;
                            }
                            seal_badge(
                                ui,
                                &format!("香火钱 {}", sandbox.0.coins),
                                palette::GOLD_SOFT,
                                palette::GOLD_GILDED,
                            );
                        });
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("shop_scroll")
                        .max_height((fit.max_height - 86.0).max(100.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (i, offer) in sandbox.0.shop_offers.iter().enumerate() {
                                let enabled = !offer.sold && sandbox.0.coins >= offer.cost;
                                paper_card(
                                    if offer.sold {
                                        palette::PAPER_SUNKEN
                                    } else {
                                        palette::PAPER_ELEVATED
                                    },
                                    palette::INK_HAIRLINE,
                                    egui::Margin::symmetric(10.0, 8.0),
                                )
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(offer.name)
                                                    .strong()
                                                    .color(if offer.sold {
                                                        palette::INK_MUTED
                                                    } else {
                                                        palette::INK_PRIMARY
                                                    }),
                                            );
                                            ui.label(
                                                egui::RichText::new(offer.desc)
                                                    .color(palette::INK_SECONDARY)
                                                    .size(12.0),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let label = if offer.sold {
                                                    "已售罄".to_owned()
                                                } else {
                                                    format!("{} 香火", offer.cost)
                                                };
                                                let resp = ui
                                                    .add_enabled_ui(enabled, |ui| {
                                                        primary_cta_button(
                                                            ui,
                                                            &label,
                                                            palette::VERMILION,
                                                            egui::vec2(86.0, 32.0),
                                                        )
                                                    })
                                                    .inner;
                                                if resp.clicked() {
                                                    buy_idx = Some(i);
                                                }
                                            },
                                        );
                                    });
                                });
                                ui.add_space(6.0);
                            }
                        });
                    ui.label(
                        egui::RichText::new("也可收起清单，在场地内走近货台直接按 [E] 购买。")
                            .color(palette::INK_MUTED)
                            .size(11.5),
                    );
                });
            if let Some(i) = buy_idx {
                sandbox.0.buy_shop_offer(i);
            }
            if close_ledger {
                ui_state.shop_panel_open = false;
            }
        }
        RunFlow::RoomNpc if !sandbox.0.npc_resolved => {
            let mut choice: Option<bool> = None;
            let fit = fit_window(ctx, 540.0, 0.80);
            let two_col = fit.width >= 440.0;
            egui::Window::new("npc_encounter")
                .collapsible(false)
                .resizable(false)
                .title_bar(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 14.0))
                .default_width(fit.width)
                .max_width(fit.width)
                .max_height(fit.max_height)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        seal_badge(ui, "奇遇", palette::RARITY_EPIC, palette::PAPER_TEXT_LIGHT);
                        ui.label(
                            egui::RichText::new("忘川茶棚")
                                .strong()
                                .size(17.0)
                                .color(palette::INK_PRIMARY),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("茶棚掌柜悄悄递来两样物件，请择其一：")
                            .color(palette::INK_SECONDARY),
                    );
                    ui.add_space(8.0);

                    let draw_boon_card = |ui: &mut egui::Ui, choice: &mut Option<bool>| {
                        paper_card(
                            palette::VERMILION_SOFT,
                            palette::VERMILION,
                            egui::Margin::symmetric(10.0, 10.0),
                        )
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("香火符箓")
                                    .strong()
                                    .size(15.0)
                                    .color(palette::VERMILION),
                            );
                            ui.label(
                                egui::RichText::new("免费请神降灵三选一，立刻补强本局构筑。")
                                    .color(palette::INK_SECONDARY)
                                    .size(12.0),
                            );
                            ui.add_space(8.0);
                            let w = ui.available_width();
                            if primary_cta_button(ui, "领受符箓", palette::VERMILION, egui::vec2(w, 34.0))
                                .clicked()
                            {
                                *choice = Some(true);
                            }
                        });
                    };

                    let draw_tea_card = |ui: &mut egui::Ui, choice: &mut Option<bool>| {
                        paper_card(
                            palette::JADE_SOFT,
                            palette::JADE_TEAL,
                            egui::Margin::symmetric(10.0, 10.0),
                        )
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("还魂老茶")
                                    .strong()
                                    .size(15.0)
                                    .color(palette::JADE_TEAL),
                            );
                            ui.label(
                                egui::RichText::new("即刻回满气血，并额外获赠 40 香火钱。")
                                    .color(palette::INK_SECONDARY)
                                    .size(12.0),
                            );
                            ui.add_space(8.0);
                            let w = ui.available_width();
                            if primary_cta_button(ui, "饮茶续命", palette::JADE_TEAL, egui::vec2(w, 34.0))
                                .clicked()
                            {
                                *choice = Some(false);
                            }
                        });
                    };

                    if two_col {
                        ui.columns(2, |cols| {
                            draw_boon_card(&mut cols[0], &mut choice);
                            draw_tea_card(&mut cols[1], &mut choice);
                        });
                    } else {
                        draw_boon_card(ui, &mut choice);
                        ui.add_space(6.0);
                        draw_tea_card(ui, &mut choice);
                    }
                });
            if let Some(take_boon) = choice {
                sandbox.0.resolve_npc_choice(take_boon);
            }
        }
        _ => {}
    }
}

/// 请神三选一（Hallmark 横向三联屏画轴卡片，窄屏自动竖排滚动）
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
    let fit = fit_window(ctx, 840.0, 0.92);
    let triptych = fit.width >= 660.0 && sandbox.0.draft_options.len() <= 3;

    egui::Window::new("boon_draft_triptych")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                seal_badge(ui, "诸神敕令", palette::VERMILION, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("香火符箓 · 请神降灵")
                        .strong()
                        .size(if fit.compact { 16.5 } else { 19.0 })
                        .color(palette::INK_PRIMARY),
                );
                ui.label(
                    egui::RichText::new("择一道神敕借入判官笔")
                        .color(palette::INK_SECONDARY)
                        .size(12.5),
                );
            });
            ui.add_space(6.0);

            let render_boon_card = |ui: &mut egui::Ui,
                                    idx: usize,
                                    opt: &game_core::boons::draft::DraftOption,
                                    picked: &mut Option<usize>| {
                let r_color = rarity_color(opt.rarity);
                let (god_label, god_color) = deity_display(&opt.boon.god);
                paper_card(
                    palette::PAPER_ELEVATED,
                    r_color,
                    egui::Margin::symmetric(12.0, 10.0),
                )
                .show(ui, |ui| {
                    // 顶部稀有度色带
                    let (bar_rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width().max(80.0), 3.0),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(bar_rect, egui::Rounding::same(1.5), r_color);
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        seal_badge(ui, opt.rarity.label(), r_color, palette::PAPER_TEXT_LIGHT);
                        seal_badge(ui, god_label, palette::PAPER_SUNKEN, god_color);
                    });
                    ui.add_space(6.0);

                    ui.label(
                        egui::RichText::new(&opt.boon.name)
                            .strong()
                            .size(16.0)
                            .color(palette::INK_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new(format!("槽位：{:?}", opt.boon.slot))
                            .color(palette::INK_MUTED)
                            .size(11.5),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(&opt.boon.summary)
                            .color(palette::INK_SECONDARY)
                            .size(13.0),
                    );

                    if let Some(old) = &opt.replaces_existing {
                        ui.add_space(6.0);
                        paper_card(
                            palette::VERMILION_SOFT,
                            palette::VERMILION,
                            egui::Margin::symmetric(8.0, 4.0),
                        )
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("替换「{old}」（自动升阶稀有度）"))
                                    .color(palette::VERMILION)
                                    .size(11.5),
                            );
                        });
                    }

                    ui.add_space(10.0);
                    let w = ui.available_width();
                    if primary_cta_button(ui, "领受此敕", r_color, egui::vec2(w, 36.0)).clicked() {
                        *picked = Some(idx);
                    }
                });
            };

            egui::ScrollArea::vertical()
                .id_salt("boon_draft_scroll")
                .max_height((fit.max_height - 96.0).max(110.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if triptych {
                        let count = sandbox.0.draft_options.len();
                        ui.columns(count, |cols| {
                            for (idx, opt) in sandbox.0.draft_options.iter().enumerate() {
                                render_boon_card(&mut cols[idx], idx, opt, &mut picked);
                            }
                        });
                    } else {
                        for (idx, opt) in sandbox.0.draft_options.iter().enumerate() {
                            render_boon_card(ui, idx, opt, &mut picked);
                            ui.add_space(6.0);
                        }
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let rerolls = sandbox.0.rerolls_left;
                if secondary_button(
                    ui,
                    &format!("起卦重随 ({rerolls})"),
                    rerolls > 0,
                    egui::vec2(124.0, 34.0),
                )
                .clicked()
                {
                    do_reroll = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "暂不领受", true, egui::vec2(92.0, 34.0)).clicked() {
                        do_skip = true;
                    }
                });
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

/// 欧冶神锤 · 兵器改造三选一（对标哈迪斯 Daedalus Hammer）
fn draw_hammer_draft_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.hammer_pending || sandbox.0.hammer_options.is_empty() {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut picked: Option<usize> = None;
    let mut do_skip = false;
    let fit = fit_window(ctx, 840.0, 0.90);
    let triptych = fit.width >= 640.0 && sandbox.0.hammer_options.len() <= 3;

    egui::Window::new("hammer_draft_triptych")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                seal_badge(ui, "欧冶神锤", palette::GOLD_GILDED, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("法器淬炼 · 招式质变")
                        .strong()
                        .size(if fit.compact { 16.5 } else { 19.0 })
                        .color(palette::INK_PRIMARY),
                );
                ui.label(
                    egui::RichText::new("为当前法器锻入一道核心改造")
                        .color(palette::INK_SECONDARY)
                        .size(12.5),
                );
            });
            ui.add_space(6.0);

            let render_hammer_card =
                |ui: &mut egui::Ui,
                 idx: usize,
                 hammer: game_core::combat::weapon::WeaponHammerId,
                 picked: &mut Option<usize>| {
                    paper_card(
                        palette::GOLD_SOFT,
                        palette::GOLD_GILDED,
                        egui::Margin::symmetric(12.0, 10.0),
                    )
                    .show(ui, |ui| {
                        let (bar_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width().max(80.0), 3.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            bar_rect,
                            egui::Rounding::same(1.5),
                            palette::GOLD_GILDED,
                        );
                        ui.add_space(6.0);

                        seal_badge(ui, hammer.tag(), palette::GOLD_GILDED, palette::PAPER_TEXT_LIGHT);
                        ui.add_space(6.0);

                        ui.label(
                            egui::RichText::new(hammer.display_name())
                                .strong()
                                .size(16.0)
                                .color(palette::INK_PRIMARY),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(hammer.summary())
                                .color(palette::INK_SECONDARY)
                                .size(13.0),
                        );
                        ui.add_space(12.0);
                        let w = ui.available_width();
                        if primary_cta_button(ui, "锻入法器", palette::GOLD_GILDED, egui::vec2(w, 36.0))
                            .clicked()
                        {
                            *picked = Some(idx);
                        }
                    });
                };

            egui::ScrollArea::vertical()
                .id_salt("hammer_draft_scroll")
                .max_height((fit.max_height - 96.0).max(110.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if triptych {
                        let count = sandbox.0.hammer_options.len();
                        ui.columns(count, |cols| {
                            for (idx, &h) in sandbox.0.hammer_options.iter().enumerate() {
                                render_hammer_card(&mut cols[idx], idx, h, &mut picked);
                            }
                        });
                    } else {
                        for (idx, &h) in sandbox.0.hammer_options.iter().enumerate() {
                            render_hammer_card(ui, idx, h, &mut picked);
                            ui.add_space(6.0);
                        }
                    }
                });

            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "暂不锻造", true, egui::vec2(92.0, 32.0)).clicked() {
                    do_skip = true;
                }
            });
        });

    if let Some(idx) = picked {
        sandbox.0.pick_hammer(idx);
    } else if do_skip {
        sandbox.0.close_hammer_draft();
    }
}

/// 灵石淬炼 · 已有神敕升阶三选一（对标哈迪斯 Pom of Power）
fn draw_pom_upgrade_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.pom_pending || sandbox.0.pom_options.is_empty() {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut picked: Option<usize> = None;
    let mut do_skip = false;
    let fit = fit_window(ctx, 820.0, 0.90);
    let triptych = fit.width >= 620.0 && sandbox.0.pom_options.len() <= 3;

    egui::Window::new("pom_upgrade_triptych")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                seal_badge(ui, "灵石淬炼", palette::RARITY_EPIC, palette::PAPER_TEXT_LIGHT);
                ui.label(
                    egui::RichText::new("神敕升阶 · 威力增幅")
                        .strong()
                        .size(if fit.compact { 16.5 } else { 19.0 })
                        .color(palette::INK_PRIMARY),
                );
                ui.label(
                    egui::RichText::new("择一道已借神敕提升 1 级（每级 +25% 效力）")
                        .color(palette::INK_SECONDARY)
                        .size(12.5),
                );
            });
            ui.add_space(6.0);

            let render_pom_card =
                |ui: &mut egui::Ui, idx: usize, boon_id: &str, picked: &mut Option<usize>| {
                    let cur_lv = sandbox.0.boons.level_of(boon_id).max(1);
                    let next_lv = cur_lv.saturating_add(1);
                    let def = sandbox.0.catalog.iter().find(|d| d.id == boon_id);
                    let name = def.map(|d| d.name.as_str()).unwrap_or(boon_id);
                    let summary = def.map(|d| d.summary.as_str()).unwrap_or("");
                    let (god_label, god_color) =
                        deity_display(def.map(|d| d.god.as_str()).unwrap_or(""));

                    paper_card(
                        palette::PAPER_ELEVATED,
                        palette::RARITY_EPIC,
                        egui::Margin::symmetric(12.0, 10.0),
                    )
                    .show(ui, |ui| {
                        let (bar_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width().max(80.0), 3.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            bar_rect,
                            egui::Rounding::same(1.5),
                            palette::RARITY_EPIC,
                        );
                        ui.add_space(6.0);

                        ui.horizontal_wrapped(|ui| {
                            seal_badge(
                                ui,
                                &format!("Lv.{cur_lv} → Lv.{next_lv}"),
                                palette::RARITY_EPIC,
                                palette::PAPER_TEXT_LIGHT,
                            );
                            seal_badge(ui, god_label, palette::PAPER_SUNKEN, god_color);
                        });
                        ui.add_space(6.0);

                        ui.label(
                            egui::RichText::new(name)
                                .strong()
                                .size(16.0)
                                .color(palette::INK_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(summary)
                                .color(palette::INK_SECONDARY)
                                .size(12.5),
                        );
                        ui.add_space(10.0);
                        let w = ui.available_width();
                        if primary_cta_button(
                            ui,
                            &format!("淬炼至 Lv.{next_lv}"),
                            palette::RARITY_EPIC,
                            egui::vec2(w, 36.0),
                        )
                        .clicked()
                        {
                            *picked = Some(idx);
                        }
                    });
                };

            egui::ScrollArea::vertical()
                .id_salt("pom_upgrade_scroll")
                .max_height((fit.max_height - 96.0).max(110.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if triptych {
                        let count = sandbox.0.pom_options.len();
                        ui.columns(count, |cols| {
                            for (idx, bid) in sandbox.0.pom_options.iter().enumerate() {
                                render_pom_card(&mut cols[idx], idx, bid, &mut picked);
                            }
                        });
                    } else {
                        for (idx, bid) in sandbox.0.pom_options.iter().enumerate() {
                            render_pom_card(ui, idx, bid, &mut picked);
                            ui.add_space(6.0);
                        }
                    }
                });

            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "暂不淬炼", true, egui::vec2(92.0, 32.0)).clicked() {
                    do_skip = true;
                }
            });
        });

    if let Some(idx) = picked {
        sandbox.0.pick_pom_upgrade(idx);
    } else if do_skip {
        sandbox.0.close_pom_upgrade();
    }
}

/// 通关 / 战死结算（仪式感卷首印 + 2x2 战报账册）
fn draw_settlement_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if sandbox.0.state_stack.flow != RunFlow::Settlement {
        return;
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let mut go_hub = false;
    let mut restart = false;
    let fit = fit_window(ctx, 520.0, 0.90);
    let victory = sandbox.0.settlement_victory;

    egui::Window::new("settlement_ledger")
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(fit.width)
        .max_width(fit.width)
        .max_height(fit.max_height)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("settlement_scroll")
                .max_height((fit.max_height - 16.0).max(130.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        seal_badge(
                            ui,
                            if victory { "凯旋" } else { "魂归" },
                            if victory {
                                palette::GOLD_GILDED
                            } else {
                                palette::VERMILION
                            },
                            palette::PAPER_TEXT_LIGHT,
                        );
                        ui.label(
                            egui::RichText::new(if victory {
                                "通关结算 · 此路已平"
                            } else {
                                "魂归汤池 · 本局结算"
                            })
                            .strong()
                            .size(19.0)
                            .color(palette::INK_PRIMARY),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(&sandbox.0.settlement_reason)
                            .color(palette::INK_SECONDARY),
                    );
                    ui.add_space(8.0);

                    ui.columns(2, |cols| {
                        metric_cell(
                            &mut cols[0],
                            "路线与进度",
                            &format!(
                                "{} · 第 {}/{} 室",
                                sandbox.0.director.biome.display_name(),
                                sandbox.0.director.depth,
                                sandbox.0.director.total_rooms
                            ),
                            palette::INK_PRIMARY,
                        );
                        metric_cell(
                            &mut cols[1],
                            "法器与星盘",
                            &format!(
                                "{} · {}/{}",
                                sandbox.0.weapon_aspect.display_name(),
                                sandbox.0.hex_tree.unlocked.len(),
                                sandbox.0.hex_catalog.len()
                            ),
                            palette::INDIGO_NIGHT,
                        );
                    });
                    ui.add_space(6.0);
                    ui.columns(2, |cols| {
                        metric_cell(
                            &mut cols[0],
                            "本局战绩",
                            &format!(
                                "斩 {} · 敕 {} · 锤 {}",
                                sandbox.0.kills,
                                sandbox.0.boons.owned.len(),
                                sandbox.0.hammers.len()
                            ),
                            palette::VERMILION,
                        );
                        metric_cell(
                            &mut cols[1],
                            "功德与历次",
                            &format!(
                                "功德 {} · 局 {}",
                                sandbox.0.meta_settings.merit,
                                sandbox.0.facts.get_counter("runs_count")
                            ),
                            palette::GOLD_GILDED,
                        );
                    });

                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        if primary_cta_button(
                            ui,
                            "返回忘川茶肆",
                            palette::VERMILION,
                            egui::vec2(148.0, 36.0),
                        )
                        .clicked()
                        {
                            go_hub = true;
                        }
                        if secondary_button(ui, "直接再来一局", true, egui::vec2(132.0, 36.0))
                            .clicked()
                        {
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
            egui::ScrollArea::vertical()
                .id_salt("debug_panel_outer_scroll")
                .max_height((fit.max_height - 38.0).max(140.0))
                .show(ui, |ui| {
                    section_heading(ui, "快捷控制 & 哈迪斯测试");
                    ui.checkbox(&mut sandbox.0.god_mode, "不灭阴籍（锁血）");
                    ui.checkbox(&mut sandbox.0.infinite_magick, "真炁不竭");
                    ui.checkbox(&mut view.show_hitbox, "显示 Hitbox / 无敌帧 (H)");

                    ui.horizontal_wrapped(|ui| {
                        if ui.button("回茶肆庭院").clicked() {
                            sandbox.0.return_to_hub();
                        }
                        if ui.button("欧冶神锤").clicked() {
                            sandbox.0.open_hammer_draft();
                        }
                        if ui.button("灵石淬炼").clicked() {
                            sandbox.0.open_pom_upgrade();
                        }
                        if ui.button("+1 逆天改命").clicked() {
                            sandbox.0.player.max_death_defiances =
                                sandbox.0.player.max_death_defiances.max(1);
                            sandbox.0.player.death_defiances =
                                (sandbox.0.player.death_defiances + 1).min(3);
                        }
                        if ui.button("+25 血上限").clicked() {
                            sandbox.0.player.max_hp += 25.0;
                            sandbox.0.player.hp += 25.0;
                        }
                        if ui.button("满卦象").clicked() {
                            sandbox.0.player.hex_charge = sandbox.0.player.hex_max_charge;
                        }
                        if ui.button("+2 星位点").clicked() {
                            sandbox.0.hex_tree.star_points += 2;
                        }
                        if ui.button("清空全波敌人").clicked() {
                            sandbox.0.enemies.clear();
                            sandbox.0.pending_waves.clear();
                            sandbox.0.pending_spawns.clear();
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
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::GhostMarket,
                                RoomKind::Boss,
                            );
                        }
                        if ui.button("奈何血河").clicked() {
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::BloodRiver,
                                RoomKind::Combat,
                            );
                        }
                        if ui.button("河伯化身").clicked() {
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::BloodRiver,
                                RoomKind::Boss,
                            );
                        }
                        if ui.button("钟馗试炼").clicked() {
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::WrongfulCity,
                                RoomKind::Boss,
                            );
                        }
                        if ui.button("阎罗天子").clicked() {
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::SenluoPalace,
                                RoomKind::Boss,
                            );
                        }
                        if ui.button("纸嫁衣").clicked() {
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::PaperVillage,
                                RoomKind::Boss,
                            );
                        }
                        if ui.button("南天门").clicked() {
                            let _ = sandbox.0.jump_to_biome(
                                game_core::room::layout::BiomeId::SouthGate,
                                RoomKind::Boss,
                            );
                        }
                    });

                    ui.separator();
                    section_heading(ui, "WorldFacts 对话调试器");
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
                    section_heading(ui, "一键降敕");
                    let rarities = [
                        (BoonRarity::Common, "凡品"),
                        (BoonRarity::Rare, "良品"),
                        (BoonRarity::Epic, "极品"),
                        (BoonRarity::Heroic, "绝品"),
                    ];
                    ui.horizontal(|ui| {
                        for (idx, (_, label)) in rarities.iter().enumerate() {
                            ui.selectable_value(&mut ui_state.selected_rarity, idx, *label);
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
                    section_heading(ui, "五阶段伤害溯源 Trace");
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
        });
}
