# pi 供应商模型配置调研报告

> 项目：[earendil-works/pi-coding-agent](https://github.com/earendil-works/pi-coding-agent)（本工具运行的 harness）
> 文档来源：本地安装包 docs/（providers.md、models.md、custom-provider.md、settings.md）

## 1. 配置文件位置

| 文件 | 路径 | 作用域 | 格式 |
| ------ | ------ | -------- | ------ |
| **models.json** | `~/.pi/agent/models.json` | 全局 | JSON（provider/model 定义） |
| **settings.json**（全局） | `~/.pi/agent/settings.json` | 全局 | JSON |
| **settings.json**（项目级） | `.pi/settings.json` | 项目级 | JSON |
| **auth.json** | `~/.pi/agent/auth.json` | 全局 | JSON，权限 `0600`（API key / OAuth 凭据） |
| **models-store.json** | `~/.pi/agent/models-store.json` | 全局（缓存） | JSON（内置 catalog + OAuth gateway 缓存） |

**关键点：**

- `models.json` 是 provider/model 配置的**唯一权威文件**，目前**只有全局**位置（无项目级 models.json）。
- `settings.json` 支持「项目级覆盖全局」的合并语义（嵌套对象 deep merge），但 `models.json` 不走这套。
- API key **不存**在 models.json 里（虽然允许），优先存 `auth.json`。

## 2. models.json 文件结构

```jsonc
{
  "providers": {
    "<provider-id>": {
      // Provider 字段（见第 3 节）
      "models": [ /* Model 字段（见第 4 节） */ ],
      "modelOverrides": { /* 对内置模型的覆盖 */ }
    }
  }
}
```

### 合并语义（重要）

- models.json 与内置 catalog **合并**，不是替换。
- 若 provider id 与内置相同（如 `anthropic`）：
  - 只给 `baseUrl`/`headers`：保留所有内置模型，只改端点。
  - 给 `models` 数组：自定义模型 upsert（按 `id`）。**`models` 会替换该 provider 所有现有模型**（custom-provider.md 说法），但 models.md 说「built-in 保留 + custom upsert」——实测以 models.md 的 upsert 语义为准（不重新声明全部内置模型）。
- 自定义 provider id（非内置）：需 `baseUrl` + `api`。

## 3. Provider 字段（ProviderConfig）

| 字段 | 类型 | 必填 | 说明 |
| ------ | ------ | ------ | ------ |
| `name` | string | 否 | `/login` 等界面的显示名 |
| `baseUrl` | string | 定义 models 时必填 | API 端点 URL |
| `apiKey` | string | 否 | API key / `$ENV` / `!cmd`（见第 5 节值解析）。通常留空，由 auth.json 提供 |
| `api` | Api 枚举 | provider 或 model 级必填 | 流式 API 类型 |
| `headers` | Record<string,string> | 否 | 自定义请求头，值同 apiKey 语法 |
| `authHeader` | boolean | 否 | `true` 自动加 `Authorization: Bearer <apiKey>` |
| `models` | ProviderModelConfig[] | 否 | 要注册的模型列表 |
| `modelOverrides` | Record<id, Partial<ProviderModelConfig>> | 否 | 对内置模型的部分覆盖 |
| `oauth` | object | 否 | OAuth provider（radius 等），见下 |
| `compat` | object | 否 | provider 级兼容性默认（见 models.md OpenAI/Anthropic 兼容表） |

### `api` 枚举值

| 值 | 用途 |
| ---- | ------ |
| `anthropic-messages` | Anthropic Messages API 及兼容 |
| `openai-completions` | OpenAI Chat Completions（最通用） |
| `openai-responses` | OpenAI Responses API |
| `azure-openai-responses` | Azure OpenAI Responses |
| `openai-codex-responses` | OpenAI Codex Responses |
| `mistral-conversations` | Mistral Conversations |
| `google-generative-ai` | Google Generative AI |
| `google-vertex` | Google Vertex AI |
| `bedrock-converse-stream` | Amazon Bedrock Converse |

## 4. Model 字段（ProviderModelConfig）

| 字段 | 类型 | 必填 | 默认 | 说明 |
| ------ | ------ | ------ | ------ | ------ |
| `id` | string | **是** | — | 模型标识（传给 API） |
| `name` | string | 否 | `id` | 显示名 / 模型匹配 |
| `api` | Api | 否 | provider 的 `api` | 单模型 API 覆盖 |
| `baseUrl` | string | 否 | provider 的 | 单模型端点覆盖 |
| `reasoning` | boolean | 否 | `false` | 是否支持 extended thinking |
| `thinkingLevelMap` | Partial<Record<Level, string\|null>> | 否 | omitted | pi 思考级别 → provider 值映射；`null` 表示该级别不支持 |
| `input` | ("text"\|"image")[] | 否 | `["text"]` | 输入类型 |
| `contextWindow` | number | 否 | `128000` | 上下文窗口 tokens |
| `maxTokens` | number | 否 | `16384` | 最大输出 tokens |
| `cost` | Cost | 否 | 全零 | 每百万 token 价格（见下） |
| `headers` | Record<string,string> | 否 | — | 单模型自定义头 |
| `compat` | object | 否 | provider 的 | 兼容性覆盖，与 provider 级 deep merge |

### `cost` 结构

```jsonc
{
  "input": 5,        // $/百万 input tokens
  "output": 30,
  "cacheRead": 0.5,
  "cacheWrite": 6.25,
  "tiers": [         // 可选：按 input 用量分档
    { "inputTokensAbove": 272000, "input": 10, "output": 45, "cacheRead": 1, "cacheWrite": 12.5 }
  ]
}
```

### `thinkingLevelMap` 的级别键

`off`、`minimal`、`low`、`medium`、`high`、`xhigh`、`max`

- 三态：`omitted`（标准映射，xhigh/max 不支持）、`string`（支持，发送该值）、`null`（明确不支持，隐藏）

## 5. 认证 / API Key 机制

### 解析优先级（高 → 低）

1. CLI `--api-key`
2. `auth.json` 条目（API key 或 OAuth token）
3. 环境变量
4. `models.json` 的 provider `apiKey`

### 值解析语法（`apiKey`、`headers`、auth.json 的 `key` 通用）

| 语法 | 含义 |
| ------ | ------ |
| `sk-...`（普通字面量） | 直接用 |
| `$ENV_VAR` / `${ENV_VAR}` | 环境变量插值（可嵌入更大字符串） |
| `!command`（开头） | 执行命令，用 stdout（models.json 里请求时解析） |
| `$$` | 字面 `$` |
| `$!` | 字面 `!` |

### auth.json 结构

```json
{
  "<provider-id>": { "type": "api_key", "key": "sk-..." },
  "cloudflare-ai-gateway": {
    "type": "api_key",
    "key": "$CLOUDFLARE_API_KEY",
    "env": { "CLOUDFLARE_ACCOUNT_ID": "...", "CLOUDFLARE_GATEWAY_ID": "..." }
  }
}
```

- OAuth 凭据：`{ "type": "oauth", "refresh": "...", "access": "...", "expires": 1234567890 }`
- 文件权限 `0600`。

### 内置 provider 的环境变量 / auth.json key 映射（部分）

| Provider | 环境变量 | auth.json key |
| ---------- | ---------- | --------------- |
| Anthropic | `ANTHROPIC_API_KEY` | `anthropic` |
| OpenAI | `OPENAI_API_KEY` | `openai` |
| DeepSeek | `DEEPSEEK_API_KEY` | `deepseek` |
| Google Gemini | `GEMINI_API_KEY` | `google` |
| xAI | `XAI_API_KEY` | `xai` |
| OpenRouter | `OPENROUTER_API_KEY` | `openrouter` |
| ZAI | `ZAI_API_KEY` | `zai` / `zai-coding-cn` |
| Kimi | `KIMI_API_KEY` | `kimi-coding` |
| MiniMax | `MINIMAX_API_KEY` | `minimax` / `minimax-cn` |
| Qwen | `QWEN_TOKEN_PLAN_API_KEY` | `qwen-token-plan` |
| 等等（完整列表见 providers.md） | | |

## 6. 真实配置示例（用户实际 ~/.pi/agent/models.json）

```json
{
  "providers": {
    "llm": {
      "baseUrl": "https://llm.cccloud.xin/anthropic",
      "api": "anthropic-messages",
      "apiKey": "ah-fd1963...",
      "models": [
        {
          "id": "kimi-k3",
          "name": "Kimi K3",
          "reasoning": true,
          "input": ["text", "image"],
          "contextWindow": 1050000,
          "maxTokens": 262140,
          "cost": { "input": 3, "output": 15, "cacheRead": 0.3, "cacheWrite": 0 }
        },
        {
          "id": "deepseek-v4-pro",
          "name": "DeepSeek V4 Pro",
          "reasoning": true,
          "input": ["text"],
          "contextWindow": 1000000,
          "maxTokens": 384000,
          "thinkingLevelMap": { "minimal": null, "low": null, "medium": null, "high": "high", "xhigh": null, "max": "max" },
          "cost": { "input": 1.74, "output": 3.48, "cacheRead": 0.145, "cacheWrite": 0 }
        },
        {
          "id": "MiniMax-M3",
          "name": "MiniMax M3",
          "reasoning": true,
          "input": ["text", "image"],
          "contextWindow": 1000000,
          "maxTokens": 512000,
          "cost": {
            "input": 0.3, "output": 1.2, "cacheRead": 0.06, "cacheWrite": 0,
            "tiers": [{ "inputTokensAbove": 200000, "input": 0.6, "output": 2.4, "cacheRead": 0.12, "cacheWrite": 0 }]
          }
        }
      ]
    }
  }
}
```

settings.json 里配套：`defaultProvider`、`defaultModel`、`defaultThinkingLevel`。

## 7. 源码定位（pi-mono monorepo）

文档中引用的源码（仓库 `earendil-works/pi-mono`，路径 `packages/ai/src/`）：

- ProviderConfig / ProviderModelConfig 类型：`custom-provider.md` 的 Config Reference（TypeScript interface）
- 环境变量/env-api-keys 映射：`packages/ai/src/env-api-keys.ts` 的 `const envMap`
- 各 provider 流式实现：`packages/ai/src/providers/<name>.ts`

> 注：pi-coding-agent 是发布包，pi-mono 是源码 monorepo。配置 schema 的权威定义在 custom-provider.md 的 TypeScript interface 中。

## 8. 给 model-sync 转换的要点

1. **目标文件**：`~/.pi/agent/models.json`（providers/models）+ `~/.pi/agent/auth.json`（API key，可选）。
2. **不要全文件覆盖**：models.json 与内置 catalog 合并，写自定义 provider 用新 id 即可，无需重写内置。
3. **API key 处理**：
   - 若源是 `auth.json`/环境变量，pi 侧可省略 `apiKey` 字段，让 pi 用内置解析。
   - 若想把 key 也同步过来，写 `auth.json`（权限 0600），key 写 `models.json` 的 `apiKey` 也行但不够安全。
4. **字段映射（pi 作为中间表示很合适，因为它字段最全）**：
   - pi 的 `cost.{input,output,cacheRead,cacheWrite}`（$/百万）是通用格式。
   - pi 的 `reasoning` + `thinkingLevelMap` 表达思考能力。
   - pi 的 `input: ["text","image"]` 表达多模态。
5. **deep merge**：写 `models.json` 时对已有 provider 要 upsert，不要整体替换。
