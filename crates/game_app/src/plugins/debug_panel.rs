use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin};
use game_core::boons::graph::BoonRarity;

use crate::plugins::combat_sandbox::{SandboxRes, ViewState};

#[derive(Resource, Default)]
pub struct DebugUiState {
    pub open: bool,
    pub selected_rarity: usize,
}

pub struct DebugPanelPlugin;

impl Plugin for DebugPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin)
            .init_resource::<DebugUiState>()
            .add_systems(Update, (toggle_debug_keys, draw_boon_draft_overlay, draw_debug_panel));
    }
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
            sandbox.0.draft_pending = false;
            sandbox.0.draft_options.clear();
        } else {
            sandbox.0.open_boon_draft();
        }
    }
}

fn draw_boon_draft_overlay(mut contexts: EguiContexts, mut sandbox: ResMut<SandboxRes>) {
    if !sandbox.0.draft_pending || sandbox.0.draft_options.is_empty() {
        return;
    }

    let ctx = contexts.ctx_mut();
    let mut picked: Option<usize> = None;
    let mut do_reroll = false;
    let mut do_skip = false;

    egui::Window::new("赐福三选一 (Boon Draft)")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(540.0)
        .show(ctx, |ui| {
            ui.label("选择一项水墨赐福强化本局构筑：");
            ui.add_space(8.0);

            for (idx, opt) in sandbox.0.draft_options.iter().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("[{}] {}", opt.rarity.label(), opt.boon.name));
                        ui.label(format!("({:?} / {:?})", opt.boon.slot, opt.boon.tier));
                    });
                    ui.label(&opt.boon.summary);
                    if let Some(old) = &opt.replaces_existing {
                        ui.colored_label(
                            egui::Color32::from_rgb(195, 65, 45),
                            format!("替换槽位：{old}（自动升阶稀有度）"),
                        );
                    }
                    if ui.button("选择此赐福").clicked() {
                        picked = Some(idx);
                    }
                });
                ui.add_space(4.0);
            }

            ui.separator();
            ui.horizontal(|ui| {
                let rerolls = sandbox.0.rerolls_left;
                if ui
                    .add_enabled(rerolls > 0, egui::Button::new(format!("重随 ({rerolls})")))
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
        sandbox.0.draft_pending = false;
        sandbox.0.draft_options.clear();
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

    let ctx = contexts.ctx_mut();
    egui::Window::new("开发者调试台 (F1)")
        .default_width(360.0)
        .default_pos(egui::pos2(890.0, 20.0))
        .show(ctx, |ui| {
            ui.heading("快捷控制");
            ui.checkbox(&mut sandbox.0.god_mode, "锁血 (God Mode)");
            ui.checkbox(&mut sandbox.0.infinite_magick, "无限法力");
            ui.checkbox(&mut view.show_hitbox, "显示 Hitbox / 无敌帧 (H)");

            ui.horizontal(|ui| {
                if ui.button("满 Hex 充能").clicked() {
                    sandbox.0.player.hex_charge = sandbox.0.player.hex_max_charge;
                }
                if ui.button("清空敌人").clicked() {
                    sandbox.0.enemies.clear();
                }
                if ui.button("呼出三选一").clicked() {
                    sandbox.0.open_boon_draft();
                }
            });

            ui.separator();
            ui.heading("一键发赐福");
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
                .max_height(150.0)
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

            ui.horizontal(|ui| {
                if ui.button("清空已获赐福").clicked() {
                    sandbox.0.boons.owned.clear();
                }
                ui.label(format!(
                    "已装: {} | 阵营: {}/{}",
                    sandbox.0.boons.owned.len(),
                    sandbox.0.boons.active_gods().len(),
                    sandbox.0.boons.max_gods
                ));
            });

            ui.separator();
            ui.heading("伤害溯源 Trace");
            egui::ScrollArea::vertical()
                .id_salt("trace_scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    for (i, entry) in sandbox.0.damage_logs.iter().rev().enumerate() {
                        let header = format!(
                            "{:?} -> {:.1}{}",
                            entry.source,
                            entry.total,
                            if entry.crit { " (暴击!)" } else { "" }
                        );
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
