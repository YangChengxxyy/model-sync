//! Tauri 命令 —— 前端通过 `invoke` 调用的 Rust 函数。
//!
//! 当前实现配置状态检测（哪些工具已安装、配置文件是否存在）。
//! 后续在此添加读配置、转 IR、写配置的命令。

use crate::error::{Error, Result};
use crate::paths::{OhmyPiPaths, OpencodePaths, PiPaths};
use serde::Serialize;
use std::path::PathBuf;

/// 单个工具的配置状态。
#[derive(Debug, Serialize)]
pub struct ToolStatus {
    pub tool: &'static str,
    pub installed: bool,
    pub config_path: PathBuf,
    pub config_exists: bool,
    pub auth_path: Option<PathBuf>,
    pub auth_exists: bool,
}

/// 检测三个目标工具的配置安装状态。
#[tauri::command]
pub fn detect_tools() -> Vec<ToolStatus> {
    vec![
        detect_opencode(),
        detect_pi(),
        detect_ohmy_pi(),
    ]
}

fn detect_opencode() -> ToolStatus {
    let paths = OpencodePaths::global();
    ToolStatus {
        tool: "opencode",
        installed: paths.config.exists() || paths.auth.exists(),
        config_path: paths.config.clone(),
        config_exists: paths.config.exists(),
        auth_path: Some(paths.auth.clone()),
        auth_exists: paths.auth.exists(),
    }
}

fn detect_pi() -> ToolStatus {
    let paths = PiPaths::global();
    ToolStatus {
        tool: "pi",
        installed: paths.models.exists() || paths.settings.exists(),
        config_path: paths.models.clone(),
        config_exists: paths.models.exists(),
        auth_path: Some(paths.auth.clone()),
        auth_exists: paths.auth.exists(),
    }
}

fn detect_ohmy_pi() -> ToolStatus {
    let paths = OhmyPiPaths::global();
    ToolStatus {
        tool: "oh-my-pi",
        installed: paths.models.exists() || paths.config.exists(),
        config_path: paths.models.clone(),
        config_exists: paths.models.exists(),
        auth_path: None,
        auth_exists: false,
    }
}

/// 占位：读取某工具配置并转为 IR（待实现）。
#[tauri::command]
pub fn read_config(_tool: &str) -> Result<String> {
    Err(Error::Unsupported("read_config 尚未实现"))
}
