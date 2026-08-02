# opencode 供应商 / 模型 配置规则调研报告

> 调研对象：`sst/opencode`（GitHub 实际重定向到 `anomalyco/opencode`，分支 `dev`）
> 调研目的：为 model-sync 工具提供精确到字段名和类型的转换依据
> 调研方法：GitHub 源码（`packages/core` + `packages/opencode`）+ 官方文档 <https://opencode.ai/docs/>

---

## 0. 核心结论（先读这段）

opencode 的配置体系有**两套类型定义**，model-sync 工具只需要关心第一套（配置文件 schema）：

| 层级 | 文件位置 | 作用 | model-sync 是否需要 |
|------|----------|------|---------------------|
| **① 配置文件 schema（权威）** | `packages/core/src/v1/config/provider.ts`、`config.ts` | 用户写在 `opencode.json` 里的字段定义 | ✅ **这是你要读写的对象** |
| ② 运行时解析 schema | `packages/opencode/src/provider/provider.ts` | opencode 启动后把配置 + 内置 catalog + models.dev + 环境变量合并后的"完整运行时对象" | ❌ 不需要直接生成（但可用于理解字段语义） |

**关键事实**：配置文件里 `provider` 和 `model` 的**所有字段都是 optional**（`Schema.optional(...)`）。model 通过"嵌套在 provider 的 `models` 字段里"来关联 provider，**没有独立的顶层 model 配置**。provider 的 key（在 `provider` map 里的字符串键）就是 `provider_id`，model 的 key（在 `models` map 里的字符串键）就是 `model_id`，全局唯一引用格式是 `provider_id/model_id`。

---

## 1. 配置文件位置与格式

### 1.1 文件格式

- 支持 **JSON** 和 **JSONC**（JSON with Comments）两种格式。
- 推荐始终在文件顶部带 `"$schema": "https://opencode.ai/config.json"` 以获得编辑器自动补全。
- 文件名：`opencode.json` 或 `opencode.jsonc`（两者等价，`.jsonc` 允许注释）。
- 解析逻辑源码：`packages/opencode/src/config/parse.ts`（用 `jsonc-parser` 解析，所以 JSONC 注释是支持的）。

### 1.2 配置文件搜索路径（按优先级，后者覆盖前者）

源码：`packages/opencode/src/config/paths.ts` + 官方文档 <https://opencode.ai/docs/config/>

| 优先级 | 来源 | 路径 | 说明 |
| -------- | ------ | ------ | ------ |
| 1（最低） | **Remote config** | `.well-known/opencode`（组织通过 provider 认证下发） | 组织默认值 |
| 2 | **全局配置** | `~/.config/opencode/opencode.json` | 用户级（XDG config） |
| 3 | **自定义配置** | `$OPENCODE_CONFIG` 环境变量指向的文件 | 自定义覆盖 |
| 4 | **项目配置** | 项目根目录（及向上遍历到 git 根）的 `opencode.json` / `opencode.jsonc` | 项目级，可提交 git |
| 5 | `.opencode` 目录 | `.opencode/` 目录（向上遍历） | agents/commands/plugins 等 |
| 6 | **Inline 配置** | `$OPENCODE_CONFIG_CONTENT` 环境变量（JSON 字符串） | 运行时覆盖 |
| 7 | **Managed 配置文件** | macOS: `/Library/Application Support/opencode/`；Linux: `/etc/opencode/`；Windows: `%ProgramData%\opencode` | 管理员强制（需 root） |
| 8（最高） | **macOS MDM** | `ai.opencode.managed` 偏好域（`.mobileconfig`） | 最高优先级，不可被用户覆盖 |

**合并语义**：所有层级的配置**深度合并（deep merge）**，不是替换。冲突 key 后者覆盖前者，非冲突 key 全部保留。

### 1.3 路径解析（XDG）

源码：`packages/core/src/global.ts`

```ts
import { xdgData, xdgCache, xdgConfig, xdgState } from "xdg-basedir"
const app = "opencode"
const config = path.join(xdgConfig!, app)   // → ~/.config/opencode
const data   = path.join(xdgData!,    app)   // → ~/.local/share/opencode
```

- **全局配置目录**：`$XDG_CONFIG_HOME/opencode/`，默认 `~/.config/opencode/`
  - 配置文件：`~/.config/opencode/opencode.json`
  - TUI 配置：`~/.config/opencode/tui.json`
- **全局数据目录**：`$XDG_DATA_HOME/opencode/`，默认 `~/.local/share/opencode/`
  - **认证文件**：`~/.local/share/opencode/auth.json` ← API key 存这里
- `OPENCODE_CONFIG_DIR` 环境变量可覆盖配置目录。
- 项目配置：opencode 从当前目录向上查找 `opencode.json` / `opencode.jsonc`，直到 git 根（`paths.ts` 里 `afs.up({ targets: ["opencode.jsonc", "opencode.json"], start, stop })`）。

### 1.4 对 model-sync 的含义

- **读**：从 `~/.config/opencode/opencode.json`（全局）+ 项目 `opencode.json`（项目级）读取 `provider` 字段。
- **写**：model-sync 应写到 `~/.config/opencode/opencode.json` 的 `provider` 字段（全局），或项目级 `opencode.json`。
- **注意**：opencode 配置是**合并**的，所以 model-sync 写入时要做 deep merge，不能整文件覆盖。

---

## 2. 顶层 Config 结构

源码：`packages/core/src/v1/config/config.ts`（`export const Info = Schema.Struct({...})`，标注 `identifier: "Config"`）

只列出与 provider/model 相关的字段（完整结构有几十个字段，其余是 agent/mcp/lsp/permission 等，与 model-sync 无关）：

```ts
export const Info = Schema.Struct({
  $schema: Schema.optional(Schema.String),       // "https://opencode.ai/config.json"
  // ... 其他无关字段 ...

  model: Schema.optional(Schema.String),          // 默认模型，格式 "provider_id/model_id"，如 "anthropic/claude-sonnet-4-5"
  small_model: Schema.optional(Schema.String),    // 小模型（用于标题生成等），格式同上

  provider: Schema.optional(                      // ⭐ 供应商配置 map
    Schema.Record(Schema.String, ConfigProviderV1.Info)
  ),

  disabled_providers: Schema.optional(Schema.Array(Schema.String)),  // 禁用自动加载的 provider
  enabled_providers: Schema.optional(Schema.Array(Schema.String)),   // 白名单：只启用这些 provider

  // agent 配置里也可引用 model（agent.model 覆盖全局 model）
  agent: Schema.optional(Schema.StructWithRest(...)),
  mode: Schema.optional(...),   // @deprecated，用 agent 代替
})
```

**字段说明**：

| 字段 | 类型 | 说明 |
| ------ | ------ | ------ |
| `model` | `string?` | 默认主模型。格式 `provider_id/model_id`。CLI `--model` / `-m` 优先级更高 |
| `small_model` | `string?` | 默认小模型（标题/摘要等），格式同 `model` |
| `provider` | `Record<string, ProviderConfig>?` | **供应商配置**，key 是 `provider_id`（任意字符串，自定义或内置名如 `anthropic`） |
| `disabled_providers` | `string[]?` | 禁用某些自动加载的 provider |
| `enabled_providers` | `string[]?` | 白名单模式：只启用列出的 provider，其余全部忽略 |

**模型加载优先级**（运行时，文档 <https://opencode.ai/docs/models/）：>

1. CLI `--model` / `-m`
2. 配置文件 `model` 字段
3. 上次使用的模型
4. 内部优先级排序的第一个可用模型

---

## 3. Provider 配置结构（配置文件 schema，权威）

源码：`packages/core/src/v1/config/provider.ts`，`export const Info = Schema.Struct({...})`，标注 `identifier: "ProviderConfig"`

这是用户在 `opencode.json` 里 `provider.xxx` 下写的对象。**所有字段都是 optional**。

```ts
export const Info = Schema.Struct({
  api:        Schema.optional(Schema.String),                  // API 端点 URL（旧字段，推荐用 options.baseURL）
  name:       Schema.optional(Schema.String),                  // UI 显示名
  env:        Schema.optional(Schema.Array(Schema.String)),    // 环境变量名数组（按顺序查找第一个非空作为 apiKey）
  id:         Schema.optional(Schema.String),                  // provider id（通常等于 map key，一般不用显式写）
  npm:        Schema.optional(Schema.String),                  // AI SDK npm 包名，如 "@ai-sdk/anthropic"
  whitelist:  Schema.optional(Schema.Array(Schema.String)),    // 模型白名单：只保留这些 model_id
  blacklist:  Schema.optional(Schema.Array(Schema.String)),    // 模型黑名单：从 picker 移除这些 model_id
  options:    Schema.optional(<见下>),                          // provider 级选项（baseURL/apiKey/timeout 等）+ 任意扩展
  models:     Schema.optional(Schema.Record(Schema.String, Model)),  // ⭐ 模型配置 map，key 是 model_id
})
```

### 3.1 Provider 字段清单

| 字段 | 类型 | 必填 | 说明 |
| ------ | ------ | ------ | ------ |
| `npm` | `string?` | 自定义 provider 时**必填** | AI SDK 包名。OpenAI 兼容用 `@ai-sdk/openai-compatible`；`/v1/responses` 用 `@ai-sdk/openai`；Anthropic 用 `@ai-sdk/anthropic` 等 |
| `name` | `string?` | 否 | UI 显示名（如 "Ollama (local)"） |
| `api` | `string?` | 否 | API URL（旧式，推荐用 `options.baseURL`） |
| `id` | `string?` | 否 | provider id，一般等于 map 的 key，很少显式写 |
| `env` | `string[]?` | 否 | **环境变量名数组**。opencode 会按顺序查找这些环境变量，第一个非空的值作为 API key（见第 5 节） |
| `whitelist` | `string[]?` | 否 | 只保留这些 model_id，隐藏其余 |
| `blacklist` | `string[]?` | 否 | 从模型选择器移除这些 model_id。可与 whitelist 组合（先 whitelist 收窄，再 blacklist 移除） |
| `options` | `object?` | 否 | provider 级选项，见 3.2 |
| `models` | `Record<string, Model>?` | 否 | **模型配置 map**，key = model_id，value = Model 配置对象 |

### 3.2 Provider `options` 字段（`Schema.StructWithRest`）

源码：`packages/core/src/v1/config/provider.ts`

`options` 是一个**固定字段 + 允许任意扩展字段**的结构（`Schema.StructWithRest`）：

```ts
options: Schema.optional(
  Schema.StructWithRest(
    Schema.Struct({
      apiKey:        Schema.optional(Schema.String),   // 直接内联 API key（不推荐，建议用 /connect 或 env）
      baseURL:       Schema.optional(Schema.String),   // API 端点 URL（推荐用这个，而非顶层 api）
      enterpriseUrl: Schema.optional(Schema.String),   // GitHub Enterprise URL（copilot 认证用）
      setCacheKey:   Schema.optional(Schema.Boolean),  // 启用 promptCacheKey（默认 false）
      timeout:       Schema.optional(Schema.Union([PositiveInt, Schema.Literal(false)])),  // 整请求超时(ms)，false=禁用
      headerTimeout: Schema.optional(Schema.Union([PositiveInt, Schema.Literal(false)])),  // 等响应头超时(ms)
      chunkTimeout:  Schema.optional(PositiveInt),     // SSE 流式 chunk 间隔超时(ms)
    }),
    [Schema.Record(Schema.String, Schema.Any)],        // ← 允许任意额外字段透传给 AI SDK
  ),
)
```

| options 子字段 | 类型 | 说明 |
| ---------------- | ------ | ------ |
| `baseURL` | `string?` | **最常用**。API 端点，如 `https://api.anthropic.com/v1` 或本地 `http://127.0.0.1:11434/v1` |
| `apiKey` | `string?` | 直接写 API key（一般不用，推荐走 auth.json 或 env） |
| `headers` | （通过 rest 透传）`Record<string,string>` | 自定义 HTTP 头，如 Helicone 的 `Helicone-Cache-Enabled` 等 |
| `timeout` / `headerTimeout` / `chunkTimeout` | `number \| false?` | 各级超时控制 |
| 其他任意字段 | `any` | 会原样透传给底层 AI SDK provider（如 `region`/`profile` 给 Bedrock，`instanceUrl` 给 GitLab） |

### 3.3 自定义 provider 的两种方式

**方式 A：内置 provider（不写 `npm`）**
直接用 map key 作为 provider_id，例如 `"anthropic"`、`"openai"`、`"openrouter"`。opencode 会从内置 catalog（`packages/opencode/src/provider/provider.ts` 里的 `PROVIDERS`）+ models.dev 加载该 provider 的模型列表、npm 包、env 变量名等。你只需要覆盖部分字段（如 `options.baseURL`）或添加自定义 model。

**方式 B：完全自定义 provider（写 `npm`）**
适用于任何 OpenAI 兼容服务（Ollama / LM Studio / llama.cpp / 自建网关）。必须指定 `npm`（通常是 `@ai-sdk/openai-compatible`）和 `options.baseURL`，并手动列举 `models`。

`npm` 字段支持的内置包（源码 `provider.ts` 里的 `BUNDLED_PROVIDERS`）：

```
@ai-sdk/amazon-bedrock, @ai-sdk/amazon-bedrock/mantle, @ai-sdk/anthropic,
@ai-sdk/azure, @ai-sdk/google, @ai-sdk/google-vertex, @ai-sdk/google-vertex/anthropic,
@ai-sdk/openai, @ai-sdk/openai-compatible, @openrouter/ai-sdk-provider,
@ai-sdk/xai, @ai-sdk/mistral, ...
```

也可以是本地模块路径或任意 npm 包名（通过动态 import 加载）。

---

## 4. Model 配置结构（配置文件 schema，权威）

源码：`packages/core/src/v1/config/provider.ts`，`export const Model = Schema.Struct({...})`

**模型不单独配置，必须嵌套在某个 provider 的 `models` 字段里**。map 的 key 就是 `model_id`。

```ts
const InterleavedField = Schema.Union([
  Schema.Literals(["reasoning", "reasoning_content", "reasoning_text"]),
  Schema.String,
])

export const ModelStatus = Schema.Literals(["alpha", "beta", "deprecated", "active"])

export const Model = Schema.Struct({
  id:            Schema.optional(Schema.String),    // 真实模型 ID（可与 map key 不同，用于重定向/别名）
  name:          Schema.optional(Schema.String),    // UI 显示名
  family:        Schema.optional(Schema.String),    // 模型家族（如 "claude"）
  release_date:  Schema.optional(Schema.String),    // 发布日期
  attachment:    Schema.optional(Schema.Boolean),    // 是否支持附件（图片等）
  reasoning:     Schema.optional(Schema.Boolean),    // 是否支持推理/thinking
  temperature:   Schema.optional(Schema.Boolean),    // 是否支持 temperature 参数
  tool_call:     Schema.optional(Schema.Boolean),    // 是否支持 tool calling
  interleaved:   Schema.optional(Schema.Union([      // 推理与文本交错输出
    Schema.Boolean,
    InterleavedField,
    Schema.Struct({ field: InterleavedField }),
  ])),
  cost:          Schema.optional(Schema.Struct({
    input:  Schema.Finite,                            // 输入价格（每 token，美元）
    output: Schema.Finite,                            // 输出价格
    cache_read:  Schema.optional(Schema.Finite),      // 缓存读取价格
    cache_write: Schema.optional(Schema.Finite),      // 缓存写入价格
    context_over_200k: Schema.optional(Schema.Struct({  // 200k 以上 context 的特殊定价
      input: Schema.Finite, output: Schema.Finite,
      cache_read: Schema.optional(Schema.Finite),
      cache_write: Schema.optional(Schema.Finite),
    })),
  })),
  limit:         Schema.optional(Schema.Struct({
    context: Schema.Finite,                           // 最大上下文 token 数
    input:   Schema.optional(Schema.Finite),          // 单次输入上限
    output:  Schema.Finite,                           // 最大输出 token 数
  })),
  modalities:    Schema.optional(Schema.Struct({
    input:  Schema.optional(Schema.Array(Schema.Literals(["text", "audio", "image", "video", "pdf"]))),
    output: Schema.optional(Schema.Array(Schema.Literals(["text", "audio", "image", "video", "pdf"]))),
  })),
  experimental:  Schema.optional(Schema.Boolean),     // 是否为实验性模型
  status:        Schema.optional(ModelStatus),        // "alpha"|"beta"|"deprecated"|"active"
  provider:      Schema.optional(Schema.Struct({       // 模型级 provider 覆盖（少见）
    npm: Schema.optional(Schema.String),
    api: Schema.optional(Schema.String),
  })),
  options:       Schema.optional(Schema.Record(Schema.String, Schema.Any)),  // 模型级调用选项（透传给 AI SDK）
  headers:       Schema.optional(Schema.Record(Schema.String, Schema.String)), // 模型级 HTTP 头
  variants:      Schema.optional(Schema.Record(       // 模型变体（同一模型不同参数预设）
    Schema.String,
    Schema.StructWithRest(
      Schema.Struct({ disabled: Schema.optional(Schema.Boolean) }),
      [Schema.Record(Schema.String, Schema.Any)],
    ),
  )),
})
```

### 4.1 Model 字段清单（精确）

| 字段 | 类型 | 说明 |
| ------ | ------ | ------ |
| `id` | `string?` | 真实模型 ID。若省略则用 map key。常用于把内置 model 重定向到自定义端点（如 Bedrock inference profile ARN） |
| `name` | `string?` | UI 显示名 |
| `family` | `string?` | 模型家族（用于分组/路由） |
| `release_date` | `string?` | 发布日期 |
| `attachment` | `boolean?` | 支持附件输入 |
| `reasoning` | `boolean?` | 支持推理/思考链 |
| `temperature` | `boolean?` | 支持 temperature 参数 |
| `tool_call` | `boolean?` | 支持 function/tool calling |
| `interleaved` | `boolean \| string \| {field: string}?` | 推理与文本交错输出的字段名 |
| `cost.input` | `number` | 输入单价（USD/token） |
| `cost.output` | `number` | 输出单价 |
| `cost.cache_read` | `number?` | 缓存读单价 |
| `cost.cache_write` | `number?` | 缓存写单价 |
| `cost.context_over_200k` | `object?` | 超 200k context 的阶梯定价 |
| `limit.context` | `number` | 最大上下文窗口 |
| `limit.input` | `number?` | 单次输入上限 |
| `limit.output` | `number` | 最大输出 token |
| `modalities.input` | `string[]?` | 支持的输入模态：`text/audio/image/video/pdf` |
| `modalities.output` | `string[]?` | 支持的输出模态 |
| `experimental` | `boolean?` | 实验性标记 |
| `status` | `"alpha" \| "beta" \| "deprecated" \| "active"?` | 模型状态 |
| `provider.npm` | `string?` | 模型级覆盖 provider 的 npm 包 |
| `provider.api` | `string?` | 模型级覆盖 provider 的 API URL |
| `options` | `Record<string, any>?` | 模型级调用选项，透传给 AI SDK（如 `reasoningEffort`、`thinking.budgetTokens`、`textVerbosity`） |
| `headers` | `Record<string, string>?` | 模型级自定义 HTTP 头 |
| `variants` | `Record<string, {disabled?: boolean, ...任意选项}>?` | 模型变体（如 high/low reasoning），可在 TUI 用 `variant_cycle` 切换 |

### 4.2 模型如何关联 provider

**通过嵌套结构隐式关联**——没有 `provider` 外键。一个 model 永远属于它所在的那个 `provider.models` map 的 owner provider。

- 全局引用格式：`provider_id/model_id`（例如 `anthropic/claude-sonnet-4-5`、`ollama/llama2`）。
- `provider_id` = `provider` map 的 key。
- `model_id` = 该 provider 下 `models` map 的 key（除非 model 显式写了 `id` 字段覆盖）。

### 4.3 为已存在的 provider 添加自定义模型

不用重写整个 provider，只需在 `provider.<provider_id>.models.<model_id>` 下加条目即可（deep merge）：

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "provider": {
    "openrouter": {
      "models": {
        "moonshotai/kimi-k2": {          // ← model_id
          "name": "Kimi K2",             // ← 可选，只覆盖显示名
          "options": {                   // ← 可选，透传给 AI SDK
            "provider": { "order": ["baseten"], "allow_fallbacks": false }
          }
        }
      }
    }
  }
}
```

---

## 5. 认证 / API Key 机制

opencode 的 API key 解析有**多条路径，按优先级合并**（源码 `packages/opencode/src/provider/provider.ts` 的 `loadProvider` 流程）。

### 5.1 认证存储：`auth.json`

源码：`packages/opencode/src/auth/index.ts`

```ts
const file = path.join(Global.Path.data, "auth.json")   // → ~/.local/share/opencode/auth.json
```

- **路径**：`~/.local/share/opencode/auth.json`（即 `$XDG_DATA_HOME/opencode/auth.json`）
- **格式**：`Record<provider_id, AuthInfo>`，JSON，文件权限 `0600`
- 也可用环境变量 `OPENCODE_AUTH_CONTENT`（JSON 字符串）整体覆盖（用于 CI/无头环境）
- 写入方式：通过 TUI 的 `/connect` 命令，或 `opencode auth <provider>` CLI

`AuthInfo` 是三种类型的 discriminated union（discriminator = `type`）：

```ts
// ① API key（最常见）
{ "type": "api", "key": "sk-ant-...", "metadata"?: Record<string,string> }

// ② OAuth（如 GitHub Copilot / ChatGPT Plus / xAI SuperGrok）
{ "type": "oauth", "refresh": "...", "access": "...", "expires": <number>,
  "accountId"?: string, "enterpriseUrl"?: string }

// ③ Well-known（预置 token）
{ "type": "wellknown", "key": "...", "token": "..." }
```

`auth.json` 示例：

```json
{
  "anthropic": { "type": "api", "key": "sk-ant-api03-xxxxx" },
  "github-copilot": { "type": "oauth", "refresh": "...", "access": "...", "expires": 1735689600 }
}
```

### 5.2 API key 解析优先级（运行时）

源码 `provider.ts` 中加载流程，按 `source` 标记来源，后者覆盖前者：

1. **内置 catalog + models.dev**：provider 定义里带的 `env` 数组 → 从环境变量读取

   ```ts
   // load env
   const envs = yield* env.all()
   for (const [id, provider] of Object.entries(database)) {
     const apiKey = provider.env.map((item) => envs[item]).find(Boolean)  // ⭐ 按 env 数组顺序找第一个非空
     if (!apiKey) continue
     mergeProvider(providerID, { source: "env", key: provider.env.length === 1 ? apiKey : undefined })
   }
   ```

   即：**provider 的 `env: ["ANTHROPIC_API_KEY", ...]` 数组，opencode 会依次检查这些环境变量，第一个有值的就作为 key**。

2. **配置文件 `options.apiKey`**：`provider.xxx.options.apiKey`（源码 `source: "config"`）

3. **auth.json**（`/connect` 存的）：`source` 取决于类型，api → 用 `.key`

4. **Provider 插件 auth loader**（plugin 提供的动态 key，如 claude-auth 复用 Claude Code 凭证）

最终构造 SDK 时：

```ts
const options = { baseURL, apiKey: token }   // token 来自上述解析
if (baseURL !== undefined) options["baseURL"] = baseURL
if (options["apiKey"] === undefined && provider.key) options["apiKey"] = provider.key
```

### 5.3 传 key 给底层 SDK 的方式

- 统一放进 `options.apiKey`，然后连同其他 options 一起传给 AI SDK 的 `createXxx({ name, ...options })`。
- 部分特殊 provider（Bedrock / Cloudflare / Vertex）会额外读专属环境变量（如 `AWS_BEARER_TOKEN_BEDROCK`、`CLOUDFLARE_API_TOKEN`、`GOOGLE_APPLICATION_CREDENTIALS`）。

### 5.4 对 model-sync 的含义

- **API key 不在 `opencode.json` 里**（除非用户主动写 `options.apiKey`，不推荐）。
- API key 实际存放在 `~/.local/share/opencode/auth.json`，key 是 provider_id。
- model-sync 若要同步密钥，应读写 `auth.json`（注意 `0600` 权限和 provider_id 规范化：`auth.set` 会把末尾 `/` 去掉）。
- 若只同步 provider/model 配置（不含密钥），则只操作 `opencode.json` 的 `provider` 字段即可，同时建议把 `env` 数组（环境变量名）一起同步过去，让用户自己 `export ANTHROPIC_API_KEY=xxx`。

---

## 6. 完整配置示例

### 6.1 综合示例（自定义 provider + 内置 provider 覆盖 + 模型变体）

```jsonc
{
  "$schema": "https://opencode.ai/config.json",

  "model": "anthropic/claude-sonnet-4-5",
  "small_model": "lmstudio/google/gemma-3n-e4b",

  "provider": {
    // ① 内置 provider：只覆盖 baseURL 和添加模型
    "anthropic": {
      "options": {
        "baseURL": "https://api.anthropic.com/v1"
      },
      "blacklist": ["claude-opus-4-20250514"]
    },

    // ② 内置 provider：给已有模型加全局调用选项 + 变体
    "openai": {
      "models": {
        "gpt-5": {
          "options": {
            "reasoningEffort": "high",
            "textVerbosity": "low",
            "reasoningSummary": "auto"
          },
          "variants": {
            "thinking": { "reasoningEffort": "high", "textVerbosity": "low" },
            "fast":     { "disabled": true }
          }
        }
      }
    },

    // ③ 完全自定义 provider（OpenAI 兼容的本地模型）
    "lmstudio": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "LM Studio (local)",
      "options": {
        "baseURL": "http://127.0.0.1:1234/v1"
      },
      "models": {
        "google/gemma-3n-e4b": {
          "name": "Gemma 3n-e4b (local)",
          "limit": { "context": 128000, "output": 65536 },
          "attachment": false,
          "tool_call": true
        }
      }
    },

    // ④ 自定义网关 provider（带 headers）
    "helicone": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Helicone",
      "options": {
        "baseURL": "https://ai-gateway.helicone.ai",
        "headers": {
          "Helicone-Cache-Enabled": "true",
          "Helicone-User-Id": "opencode"
        }
      },
      "models": {
        "gpt-4o": { "name": "GPT-4o" },
        "claude-sonnet-4-20250514": { "name": "Claude Sonnet 4" }
      }
    }
  }
}
```

### 6.2 对应的 auth.json（`~/.local/share/opencode/auth.json`）

```json
{
  "anthropic": { "type": "api", "key": "sk-ant-api03-xxxxx" },
  "openai":    { "type": "api", "key": "sk-proj-xxxxx" },
  "helicone":  { "type": "api", "key": "sk-helicone-xxxxx" }
}
```

### 6.3 最小自定义 provider 示例

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "provider": {
    "myprovider": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "My AI Provider",
      "options": { "baseURL": "https://api.myprovider.com/v1" },
      "models": {
        "my-model-name": { "name": "My Model Display Name" }
      }
    }
  },
  "model": "myprovider/my-model-name"
}
```

---

## 7. 配置 schema 源码位置（精确到文件 + 行号）

> 分支 `dev`，仓库 `anomalyco/opencode`

### 7.1 配置文件 schema（model-sync 应以此为准）

| 内容 | 文件路径 | 关键导出 |
| ------ | ---------- | ---------- |
| **顶层 Config** | `packages/core/src/v1/config/config.ts` | `export const Info = Schema.Struct({...})`（标注 `identifier: "Config"`） |
| **Provider 配置** | `packages/core/src/v1/config/provider.ts` | `export const Info = Schema.Struct({...})`（标注 `identifier: "ProviderConfig"`） |
| **Model 配置** | `packages/core/src/v1/config/provider.ts` | `export const Model = Schema.Struct({...})`（同文件，Provider 之前） |
| **ModelStatus 枚举** | `packages/core/src/v1/config/provider.ts` | `export const ModelStatus = Schema.Literals(["alpha","beta","deprecated","active"])` |
| Provider options 细节 | `packages/core/src/v1/config/provider-options.ts` | `Lowerer` 接口（provider options 的"降级"逻辑） |

### 7.2 运行时 schema（解析后的完整对象，仅供参考）

| 内容 | 文件路径 | 关键导出 |
| ------ | ---------- | ---------- |
| **运行时 Provider.Info** | `packages/opencode/src/provider/provider.ts` | `export const Info = Schema.Struct({ id, name, source, env, key, options, models })`（标注 `identifier: "Provider"`） |
| **运行时 Model** | `packages/opencode/src/provider/provider.ts` | `export const Model = Schema.Struct({ id, providerID, api, name, family, capabilities, cost, limit, status, options, headers, release_date, variants })`（标注 `identifier: "Model"`） |
| 运行时 ProviderApiInfo | 同上 | `const ProviderApiInfo = Schema.Struct({ id, url, npm })` |
| 运行时 ProviderCost | 同上 | `const ProviderCost = Schema.Struct({ input, output, cache, tiers?, experimentalOver200K? })` |
| 运行时 ProviderLimit | 同上 | `const ProviderLimit = Schema.Struct({ context, input?, output })` |
| 运行时 ProviderCapabilities | 同上 | `const ProviderCapabilities = Schema.Struct({ temperature, reasoning, attachment, toolcall, input, output, interleaved })` |
| 内置 provider catalog | 同上 | `const BUNDLED_PROVIDERS: Record<string, ...>`（anthropic/openai/google/...） |
| 模型来源(models.dev) | `packages/core/src/models-dev.ts` | `ModelsDev` 类型（从 <https://models.dev> 拉取的模型元数据） |

### 7.3 配置加载与路径

| 内容 | 文件路径 |
| ------ | ---------- |
| **配置文件路径解析** | `packages/opencode/src/config/paths.ts`（`files` / `directories` / `fileInDirectory`） |
| **JSONC 解析** | `packages/opencode/src/config/parse.ts`（`jsonc` 函数，用 `jsonc-parser`） |
| **配置加载/合并主逻辑** | `packages/opencode/src/config/config.ts`（`mergeConfig` deep merge + 旧 `config` TOML 迁移） |
| **XDG 路径定义** | `packages/core/src/global.ts`（`Global.Path.config` / `data` / `state`） |

### 7.4 认证

| 内容 | 文件路径 |
| ------ | ---------- |
| **auth.json 存取** | `packages/opencode/src/auth/index.ts`（`file = path.join(Global.Path.data, "auth.json")`，`Auth.Info = Union(Oauth, Api, WellKnown)`） |
| **provider auth 流程** | `packages/opencode/src/provider/auth.ts`（`/connect` 的 OAuth / API key 交互） |
| **环境变量→key 解析** | `packages/opencode/src/provider/provider.ts`（`provider.env.map(item => envs[item]).find(Boolean)`） |

---

## 8. 给 model-sync 的转换要点速查

### 8.1 opencode → 中间格式 映射建议

| opencode 配置位置 | 中间格式字段 |
| ------------------- | ------------- |
| `provider` map 的 key | `provider_id` |
| `provider.<id>.name` | `provider.display_name` |
| `provider.<id>.npm` | `provider.sdk_package` |
| `provider.<id>.options.baseURL`（或顶层 `api`） | `provider.base_url` |
| `provider.<id>.env[]` | `provider.api_key_env_names`（注意是数组，按优先级） |
| `provider.<id>.options.apiKey` | `provider.api_key_inline`（一般不填） |
| `provider.<id>.options.headers` | `provider.headers` |
| `provider.<id>.models` map 的 key | `model_id` |
| `provider.<id>.models.<mid>.name` | `model.display_name` |
| `provider.<id>.models.<mid>.id` | `model.real_id`（别名/重定向） |
| `provider.<id>.models.<mid>.limit.context/output` | `model.context_window` / `model.max_output` |
| `provider.<id>.models.<mid>.cost.input/output` | `model.cost_input_per_token` / `cost_output_per_token` |
| `provider.<id>.models.<mid>.reasoning/tool_call/attachment` | `model.capabilities.*` |
| `model` / `small_model`（顶层） | `default_model` / `default_small_model`（格式 `provider/model`） |

### 8.2 中间格式 → opencode 映射建议

- 生成 `opencode.json` 时，**只写 `provider` 字段**（+ 可选 `model`/`small_model`）。
- provider 和 model 的**所有字段都 optional**，未知的字段直接省略，不要写 `null`。
- `model_id` 用真实 ID（如 `claude-sonnet-4-5-20250929`），不要用显示名。
- 自定义 provider 必须带 `npm`（一般 `@ai-sdk/openai-compatible`）和 `options.baseURL`。
- **不要把 API key 写进 `opencode.json`**。如果中间格式里有 key，单独写到 `~/.local/share/opencode/auth.json` 的 `provider_id` 键下：`{"type":"api","key":"..."}`，权限 `0600`。
- 写文件前先读取现有内容做 **deep merge**（opencode 配置是合并语义），保留用户的其他字段（agent/mcp/lsp 等）。
- `$schema` 固定为 `"https://opencode.ai/config.json"`。

### 8.3 注意事项 / 陷阱

1. **两层 provider id**：内置 provider（`anthropic`/`openai`/...）的模型列表来自 models.dev，配置里只写增量；自定义 provider 必须完整声明 `npm` + `models`。model-sync 同步时要区分这两种情况。

2. **`env` 是数组不是字符串**：opencode 支持一个 provider 有多个候选环境变量名（按顺序找第一个非空）。转换时若目标格式只支持单个 env 名，取数组第一个。

3. **model 引用格式**：始终是 `provider_id/model_id`，斜杠分隔，**不是**冒号或点。

4. **`options` 的 rest 字段**：provider/model 的 `options` 允许任意透传字段给 AI SDK。model-sync 若遇到不认识的 options 字段，应原样保留，不要丢弃。

5. **JSONC 注释**：`opencode.jsonc` 支持注释。如果 model-sync 要原地修改用户文件，必须用 JSONC 解析器（如 `jsonc-parser`）读写以保留注释；写新文件用纯 JSON 即可。

6. **旧式 `config` TOML**：极老版本用 `~/.config/opencode/config`（TOML，含 `provider` + `model` 两个字段），opencode 启动时会自动迁移成 `config.json`（合并成 `model = "provider/model"`）。model-sync 一般不会遇到，但读取时若发现 `.json` 不存在可回退查 `config`。

7. **`enabled_providers` / `disabled_providers`**：是 provider id 字符串数组，不是 provider 对象。同步时注意不要和 `provider` map 混淆。

8. **运行时 Model schema 字段名差异**：配置文件用 `tool_call`（下划线），运行时 capabilities 用 `toolcall`（无下划线）；配置文件 `cost.cache_read`，运行时 `cost.cache.read`。model-sync 操作配置文件，所以用配置文件版本（下划线 + `cache_read/cache_write`）。

---

## 附：官方文档参考

- 配置总览：<https://opencode.ai/docs/config/>
- Providers（含 75+ 内置 provider 目录 + 自定义 provider）：<https://opencode.ai/docs/providers/>
- Models（模型选择/默认值/变体/加载优先级）：<https://opencode.ai/docs/models/>
- JSON Schema（编辑器自动补全用）：<https://opencode.ai/config.json>
- TUI 配置 schema：<https://opencode.ai/tui.json>
