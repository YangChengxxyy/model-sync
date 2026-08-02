//! 统一错误类型。

use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("读取文件失败 {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("写入文件失败 {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("解析 {format} 配置失败 ({path}): {message}")]
    Parse {
        format: &'static str,
        path: PathBuf,
        message: String,
    },

    #[error("序列化 {format} 配置失败: {message}")]
    Serialize {
        format: &'static str,
        message: String,
    },

    #[error("配置文件未找到: {path}（工具可能尚未安装或初始化）")]
    NotFound { path: PathBuf },

    #[error("不支持的转换: {0}")]
    Unsupported(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

/// 序列化为前端可用的字符串消息（Tauri 命令返回 Err 时用）。
impl serde::Serialize for Error {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
