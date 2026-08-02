//! 配置文件路径解析。
//!
//! 解析三个目标工具在各平台上的配置/认证文件位置。
//! 参考：
//! - research-opencode.md §1：opencode 用 XDG (`~/.config/opencode/opencode.json`)
//! - research-pi.md §1：pi 用 `~/.pi/agent/`
//! - research-oh-my-pi.md §1：oh-my-pi 用 `~/.omp/agent/`

use std::path::PathBuf;

/// opencode 的配置文件集合。
#[derive(Debug, Clone)]
pub struct OpencodePaths {
    /// `~/.config/opencode/opencode.json`（XDG config）
    pub config: PathBuf,
    /// `~/.local/share/opencode/auth.json`（XDG data）
    pub auth: PathBuf,
}

impl OpencodePaths {
    pub fn global() -> Self {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("opencode");
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("opencode");
        Self {
            config: config_dir.join("opencode.json"),
            auth: data_dir.join("auth.json"),
        }
    }
}

/// pi 的配置文件集合。
#[derive(Debug, Clone)]
pub struct PiPaths {
    /// `~/.pi/agent/models.json`
    pub models: PathBuf,
    /// `~/.pi/agent/auth.json`（0600）
    pub auth: PathBuf,
    /// `~/.pi/agent/settings.json`
    pub settings: PathBuf,
}

impl PiPaths {
    pub fn global() -> Self {
        let dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".pi")
            .join("agent");
        Self {
            models: dir.join("models.json"),
            auth: dir.join("auth.json"),
            settings: dir.join("settings.json"),
        }
    }
}

/// oh-my-pi 的配置文件集合。
#[derive(Debug, Clone)]
pub struct OhmyPiPaths {
    /// `~/.omp/agent/models.yml`
    pub models: PathBuf,
    /// `~/.omp/agent/config.yml`
    pub config: PathBuf,
}

impl OhmyPiPaths {
    pub fn global() -> Self {
        let dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".omp")
            .join("agent");
        Self {
            models: dir.join("models.yml"),
            config: dir.join("config.yml"),
        }
    }
}
