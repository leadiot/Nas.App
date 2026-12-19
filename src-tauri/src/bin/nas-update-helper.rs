//! portable 免安装版自更新的替换器（独立 exe）。
//!
//! 由主程序在下载并解压新版本后以独立进程拉起。职责单一：
//! 等待主程序释放对 exe 的占用 → 备份旧 exe → 覆盖为新 exe → 重启应用 → 自删除。
//!
//! Windows 上正在运行的 exe 无法被写打开/覆盖，因此用「目标 exe 可写」作为
//! 主程序已退出的信号（纯 std，无需额外系统 API）；Unix 上运行的 exe 可被
//! 原子替换（inode 语义），该检测会立即通过，符合预期。
//!
//! 用法：nas-update-helper <source_new_exe> <target_exe> <work_dir>
//!   source_new_exe 解压出来的新版主程序
//!   target_exe     当前正在运行（即将被替换）的主程序
//!   work_dir       重启新程序时使用的工作目录（portable 的 data/ 相对它）

// 不弹控制台窗口（Windows 发布版），避免更新时闪出黑框。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

/// 等待主程序退出的最长时间，超过则放弃并保留旧版本。
const WAIT_TIMEOUT: Duration = Duration::from_secs(60);

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: nas-update-helper <source_new_exe> <target_exe> <work_dir>");
        std::process::exit(1);
    }
    let source = PathBuf::from(&args[0]);
    let target = PathBuf::from(&args[1]);
    let workdir = PathBuf::from(&args[2]);

    if !source.is_file() {
        eprintln!("新版本主程序不存在: {}", source.display());
        std::process::exit(1);
    }

    // 等待目标 exe 不再被占用（Windows 上主程序退出后才会释放写句柄）。
    let deadline = Instant::now() + WAIT_TIMEOUT;
    loop {
        if OpenOptions::new().write(true).open(&target).is_ok() {
            break;
        }
        if Instant::now() >= deadline {
            eprintln!("等待主程序退出超时，已保留原版本");
            std::process::exit(1);
        }
        thread::sleep(Duration::from_millis(200));
    }

    // 备份旧 exe，覆盖失败时回滚。
    let backup = target.with_extension("exe.bak");
    let _ = std::fs::remove_file(&backup);
    if std::fs::rename(&target, &backup).is_err() {
        eprintln!("备份旧主程序失败");
        std::process::exit(1);
    }

    if let Err(error) = std::fs::copy(&source, &target) {
        // 复制失败可能留下不完整的 target，先清掉再回滚备份。
        let _ = std::fs::remove_file(&target);
        let _ = std::fs::rename(&backup, &target);
        eprintln!("覆盖主程序失败: {error}");
        std::process::exit(1);
    }
    let _ = std::fs::remove_file(&backup);

    // 重启新版本。工作目录与主程序原工作目录一致，保证 data/ 位置不变。
    let mut command = Command::new(&target);
    command.current_dir(&workdir);
    if command.spawn().is_err() {
        eprintln!("启动新版本失败");
        std::process::exit(1);
    }

    // 自删除：Windows 上 exe 运行中不能删自身，用独立 cmd 延迟删除；Unix 直接删。
    #[cfg(windows)]
    {
        if let Ok(self_path) = env::current_exe() {
            let quoted = self_path.to_string_lossy().replace('"', "");
            let script = format!(
                "cmd /V:ON /C \"ping 127.0.0.1 -n 2 >nul & del /q \"{quoted}\" >nul 2>&1\""
            );
            let _ = Command::new("cmd").args(["/C", &script]).spawn();
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(self_path) = env::current_exe() {
            let _ = std::fs::remove_file(self_path);
        }
    }
}
