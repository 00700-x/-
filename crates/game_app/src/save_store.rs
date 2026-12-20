use anyhow::Result;
use bevy::prelude::*;
use directories::ProjectDirs;
use game_core::save::{load_meta, load_run, save_ron_atomic, RunSave};
use game_core::state::RunFlow;
use std::path::PathBuf;

use crate::plugins::combat_sandbox::SandboxRes;

#[derive(Resource)]
pub struct SavePaths {
    pub meta_path: PathBuf,
    pub run_path: PathBuf,
    pub pending_run_save: Option<RunSave>,
}

impl Default for SavePaths {
    fn default() -> Self {
        let dir = ProjectDirs::from("com", "youming", "ink_roguelite")
            .map(|p| p.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let meta_path = dir.join("save_meta.ron");
        let run_path = dir.join("save_run.ron");
        let pending_run_save = if run_path.exists() {
            load_run(&run_path).ok()
        } else {
            None
        };
        Self {
            meta_path,
            run_path,
            pending_run_save,
        }
    }
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SavePaths>()
            .add_systems(Startup, load_meta_on_startup)
            .add_systems(PostUpdate, flush_dirty_saves);
    }
}

fn load_meta_on_startup(paths: Res<SavePaths>, mut sandbox: ResMut<SandboxRes>) {
    if paths.meta_path.exists() {
        match load_meta(&paths.meta_path) {
            Ok(meta) => {
                sandbox.0.apply_meta_save(meta);
                info!(path = ?paths.meta_path, "已加载局外存档 save_meta.ron");
            }
            Err(err) => {
                warn!(error = %err, "读取 save_meta.ron 失败，使用默认局外进度");
            }
        }
    }
}

fn flush_dirty_saves(mut paths: ResMut<SavePaths>, mut sandbox: ResMut<SandboxRes>) {
    if sandbox.0.save_dirty_meta {
        sandbox.0.save_dirty_meta = false;
        let meta = sandbox.0.to_meta_save();
        let res: Result<()> = save_ron_atomic(&paths.meta_path, &meta).map_err(Into::into);
        if let Err(err) = res {
            warn!(error = %err, "写入 save_meta.ron 失败");
        }
    }
    if sandbox.0.save_dirty_run {
        sandbox.0.save_dirty_run = false;
        if sandbox.0.state_stack.flow == RunFlow::Settlement {
            let _ = std::fs::remove_file(&paths.run_path);
            paths.pending_run_save = None;
        } else if !matches!(sandbox.0.state_stack.flow, RunFlow::Hub | RunFlow::MainMenu) {
            let run = sandbox.0.to_run_save();
            let res: Result<()> = save_ron_atomic(&paths.run_path, &run).map_err(Into::into);
            if let Err(err) = res {
                warn!(error = %err, "写入 save_run.ron 失败");
            } else {
                paths.pending_run_save = Some(run);
            }
        }
    }
}
