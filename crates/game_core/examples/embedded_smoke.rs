//! 路径无关性冒烟测试。
//!
//! 从任意工作目录运行都应成功加载数据（编译期嵌入，无运行时文件依赖）。
//! 这正是 Android 的运行场景：cwd 不是项目根，APK 内 assets 也不是普通文件路径。
//!
//! ```bash
//! cargo build -p game_core --example embedded_smoke
//! cd /tmp && /path/to/target/debug/examples/embedded_smoke
//! ```

use game_core::data_loader::GameData;

fn main() {
    let d = GameData::load_default().expect("嵌入数据加载失败");
    println!(
        "OK: cwd-independent load — boons={} rooms={} dialogues={} arcana={} hex={}",
        d.boons.len(),
        d.rooms.len(),
        d.dialogues.len(),
        d.arcana.len(),
        d.hex_tree.len()
    );
    assert!(!d.boons.is_empty() && !d.rooms.is_empty());
}
