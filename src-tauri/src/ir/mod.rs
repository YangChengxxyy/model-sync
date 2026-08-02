//! 中间表示（IR）—— 三套配置格式的通用数据模型。
//!
//! IR 是"单一事实源"，取 opencode / pi / oh-my-pi 三者能力的并集。
//! 每套格式实现 `From<IR>`（导出）和 `TryInto<IR>`（导入），转换时做字段映射。
//!
//! 设计原则：
//! - 共同字段（id/name/baseUrl/api/apiKey 等）无损保留。
//! - 差异字段（思考级别映射、compat 标志）保留在 IR 上，导出时降级为目标格式支持的范围。
//! - 价格统一用 $/百万 token。
//! - API key 不进 IR 的持久化层（安全），由 auth 层单独处理；IR 只保留"引用方式"（环境变量名 / 命令）。

use serde::{Deserialize, Serialize};

/// 顶层配置：一组 provider 及其关联 model。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    /// provider 列表，key 在源格式里是 provider_id。
    pub providers: Vec<Provider>,
}

/// 供应商。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Provider {
    /// provider 标识（如 "anthropic"、"llm"、"ollama"）。
    pub id: String,
    /// 显示名（opencode 的 name、pi 的 name）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// API 端点 URL。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// 流式 API 类型（跨格式归一化，见 [`Api`]）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api: Option<Api>,
    /// API key 引用（不存明文，只存"如何取"）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<ApiKeyRef>,
    /// 自定义请求头。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<(String, String)>,
    /// 是否自动加 `Authorization: Bearer <apiKey>`（pi/oh-my-pi 的 authHeader）。
    #[serde(default, skip_serializing_if = "is_false")]
    pub auth_header: bool,
    /// 该 provider 下的模型。
    #[serde(default)]
    pub models: Vec<Model>,
}

/// 归一化后的流式 API 类型。
///
/// 三套格式都有类似枚举，这里取并集。转换时若目标格式不支持某类型，
/// 转换器返回错误或回退到最接近的类型（如 `OpenaiResponses` → opencode 透传 options）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[derive(Default)]
pub enum Api {
    /// Anthropic Messages API
    AnthropicMessages,
    /// OpenAI Chat Completions（最通用）
    #[default]
    OpenaiCompletions,
    /// OpenAI Responses API
    OpenaiResponses,
    /// Azure OpenAI Responses
    AzureOpenaiResponses,
    /// OpenAI Codex Responses
    OpenaiCodexResponses,
    /// Mistral Conversations
    MistralConversations,
    /// Google Generative AI
    GoogleGenerativeAi,
    /// Google Vertex AI
    GoogleVertex,
    /// Amazon Bedrock Converse
    BedrockConverseStream,
}


/// API key 的引用方式（不存明文）。
///
/// 对应三套格式的值解析语法：
/// - opencode: `provider.env[]`（候选环境变量名列表）
/// - pi: `apiKey: "$VAR"` / `"!cmd"` / 字面量
/// - oh-my-pi: `apiKey` 先查环境变量再当字面量
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApiKeyRef {
    /// 从环境变量读取（可多个候选，取第一个非空）。
    Env { vars: Vec<String> },
    /// 执行 shell 命令，用 stdout。
    Command { cmd: String },
    /// 字面量占位（如 "ollama"）。仅在本地无鉴权服务时用，不放真实 key。
    Literal { value: String },
    /// 由目标工具的 auth 文件提供（不在配置里写 key）。
    AuthFile,
}

/// 模型。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Model {
    /// 模型标识（传给 API）。
    pub id: String,
    /// 显示名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 是否支持 extended thinking。
    #[serde(default, skip_serializing_if = "is_false")]
    pub reasoning: bool,
    /// 思考级别映射（pi 的 thinkingLevelMap / oh-my-pi 的 thinking.effortMap）。
    /// opencode 无此概念，导出时降级为 `reasoning` 布尔。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingMap>,
    /// 输入类型（多模态）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input: Vec<InputModality>,
    /// 上下文窗口（tokens）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    /// 最大输出 tokens。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    /// 每百万 token 价格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
}

/// 思考级别映射。
///
/// key 是本工具的归一化思考级别，value 三态：
/// - `Some(value)`：支持，发送该值给 provider
/// - `None`：明确不支持（隐藏）
/// - 键不存在：用 provider 默认
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ThinkingMap {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimal: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medium: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xhigh: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<Option<String>>,
}

/// 输入模态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InputModality {
    Text,
    Image,
    Audio,
}

/// 每百万 token 价格（$）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cost {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<f64>,
}

#[inline]
fn is_false(b: &bool) -> bool {
    !b
}
