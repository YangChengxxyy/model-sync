# oh-my-pi (omp) — Provider & Model 配置调研报告

> 仓库：[can1357/oh-my-pi](https://github.com/can1357/oh-my-pi)（fork 自 [badlogic/pi-mono](https://github.com/badlogic/pi-mono)，即 Mario Zechner 的 Pi）
> 官网：<https://omp.sh>　npm 包：`@oh-my-pi/pi-coding-agent`
> 调研方式：克隆 `main` 分支（commit 截至 2026-08-02）逐文件阅读源码，**以下所有行号、字段、类型均以源码为准**。

---

## 0. TL;DR（给写转换代码的人）

| 维度 | oh-my-pi (omp) |
| --- | --- |
| 配置目录（全局） | `~/.omp/agent/` |
| 配置目录（项目级） | `<cwd>/.omp/` |
| 主配置（settings） | `~/.omp/agent/config.yml`（YAML；fallback `config.yaml`） |
| 供应商/模型配置 | `~/.omp/agent/models.yml`（YAML；fallback `.yaml`；旧 `.json` 自动迁移） |
| **格式** | **YAML**（`.yml`/`.yaml`），**不再是 JSON**（与上游 pi 的 `.json` 不同）。`ConfigFile` 也接受 `.json`/`.jsonc` |
| 供应商/模型在哪个文件 | **同一个文件 `models.yml`**：顶层 `providers.<id>:{ ... models:[...] }` |
| API Key 机制 | 三选一：① `providers.<id>.apiKey`（值**先当环境变量名查，查不到当字面量**；或 `!cmd` 执行命令取 stdout）② 存储式凭证（SQLite `auth.db`，OAuth 或 `/login` 存入的 key）③ 环境变量（每个内置 provider 有 `envVars` 列表，如 `ANTHROPIC_API_KEY`） |
| 内置 provider 预设 | **有**，`packages/catalog/src/provider-models/descriptors.ts`（~60 个）+ `packages/ai/src/registry/*.ts`（auth 半边） |
| 选模型 | `config.yml` 的 `modelRoles`（record）+ `enabledModels`/`disabledProviders` |
| CLI 二进制名 | `omp`（不是 `pi`） |

**关键差异（vs 上游 pi）**：目录 `.pi`→`.omp`；文件 `models.json`/`settings.json`→`models.yml`/`config.yml`（JSON→YAML）；不再读 `.pi` 配置目录；npm scope `@mariozechner/*`/`@earendil-works/*` → `@oh-my-pi/*`；schema 从 Zod-like 迁移到 **ArkType**；新增大量 provider、模型 thinking 字段、compat flags、fallback chains、path-scoped 模型开关、advisor 角色等。

---

## 1. 配置文件位置与格式

### 1.1 路径常量（源码：`packages/utils/src/dirs.ts`）

```ts
// packages/utils/src/dirs.ts
export const APP_NAME: string = "omp";                    // L20
export const CONFIG_DIR_NAME: string = ".omp";            // L23
export const MAIN_CONFIG_FILENAMES = ["config.yml", "config.yaml"] as const; // L26

export function getConfigDirName(): string {              // L206
    return process.env.PI_CONFIG_DIR || CONFIG_DIR_NAME;  // L207  ← 可被 PI_CONFIG_DIR 覆盖
}
export function getAgentDir(): string { ... }             // L493  → ~/.omp/agent
export function getProjectAgentDir(cwd): string {         // L498
    return path.join(cwd, CONFIG_DIR_NAME);               // L499  → <cwd>/.omp
}
```

### 1.2 完整路径表

| 文件 | 全局路径 | 项目级路径 | 说明 |
| --- | --- | --- | --- |
| **主配置 (settings)** | `~/.omp/agent/config.yml`（fallback `config.yaml`） | `<cwd>/.omp/config.yml` | UI/行为设置；`modelRoles`、`enabledModels` 等放这里 |
| **供应商+模型** | `~/.omp/agent/models.yml`（fallback `.yaml`） | （无独立项目级 models.yml；项目级靠 `config.yml` 的 `enabledModels` 等） | 自定义 provider/model、override、discovery |
| 凭证存储 | `~/.omp/agent/auth.db`（SQLite） | — | OAuth token / `/login` 存入的 API key |
| 模型缓存 | SQLite，schema v6 | — | 动态发现的模型列表 + `static_fingerprint` |

**Profile（命名配置隔离）**：`omp --profile <name>` 或 `OMP_PROFILE`/`PI_PROFILE` 会把 `~/.omp/agent/*` 重定位到 `~/.omp/profiles/<name>/agent/*`（`dirs.ts` L210-213, `getProfileConfigRoot`）。

**环境变量覆盖**：

- `PI_CONFIG_DIR`：改配置根目录名（默认 `.omp`；设为 `.pi` 即可读旧的 `.pi` 目录——这是**唯一**能读旧 pi 配置的途径）
- `PI_CODING_AGENT_DIR`：直接覆盖 agent 目录绝对路径
- `OMP_PROFILE` / `PI_PROFILE`：命名 profile

> ⚠️ **重要**：omp 的配置发现顺序是 `.omp` → `.claude` → `.codex` → `.gemini`，**刻意不包含 `.pi`**（`docs/config-usage.md` 明确写道："The generic helpers do **not** include `.pi` in source discovery order."）。所以 omp 默认**不**读上游 pi 的 `.pi` 配置。

### 1.3 格式说明（源码：`packages/coding-agent/src/config/config-file.ts`）

`ConfigFile<T>` 是统一的 schema 校验加载器：

- **接受的扩展名**：`.yml` / `.yaml` / `.json` / `.jsonc`
- **解析器**：`YAML.parse`（YAML 文件）/ `JSONC.parse`（JSON/JSONC，支持注释）
- **JSON→YAML 自动迁移**：若目标路径是 `.yml`/`.yaml`，但只存在同名 `.json`，会**一次性**把 `.json` 内容写出成 `.yml`（`migrateJsonToYml`，幂等）。
- **schema 引擎**：**ArkType**（`scope({}, { jitless: true })`），不是 Zod。校验失败抛 `ConfigError`，含 `instancePath` + `message` 列表。
- **缓存**：`tryLoad()` 结果缓存到 `invalidate()` 调用为止。

构造方式（`packages/coding-agent/src/config/models-config.ts` 末尾）：

```ts
export const ModelsConfigFile = new ConfigFile<ModelsConfig>("models", {
    kind: "deferred", resolve: getModelsConfigSchema,
}).withValidation("models", config => { /* 额外的跨字段校验 */ });
```

→ 默认路径 = `path.join(getAgentDir(), "models.yml")` = `~/.omp/agent/models.yml`。

---

## 2. models.yml —— Provider & Model 配置结构（用户配置 schema）

> 源码：`packages/coding-agent/src/config/models-config-schema-bundle.ts`（ArkType schema，**权威**）
> 对应 TS 类型见 §3、§4。

### 2.1 顶层结构

```yaml
# ~/.omp/agent/models.yml
providers:              # ModelsConfigSchema（L300）→ { "[string]": ProviderConfigSchema }
  <provider-id>:        # provider id（字符串键，如 "spark"、"ollama"）
    # ... ProviderConfigSchema 字段（见 §2.2）
equivalence:            # 可选，规范模型分组（docs/models.md）
  overrides:
    <provider>/<modelId>: <canonical-id>
  exclude:
    - <provider>/<modelId>
```

> 注：`equivalence` 在 schema bundle 里**未导出为独立 schema**（bundle 只导出 `OpenAICompatSchema/ModelOverrideSchema/ProviderDiscoverySchema/ProviderAuthSchema/ModelsConfigSchema`），但 `docs/models.md` 文档化了它；`ModelsConfigSchema` 实际只校验 `providers`。`equivalence` 由 model-registry 单独解析。

### 2.2 Provider 字段清单（`ProviderConfigSchema`，bundle L269-299）

```ts
const ProviderConfigSchema = type({
    "baseUrl?": "string",
    "apiKey?": "string",
    "api?": ApiSchema,
    "headers?": { "[string]": "string" },
    "compat?": ApiCompatSchema,          // = OpenAICompatSchema ∪ BedrockCompatSchema
    "remoteCompaction?": RemoteCompactionSchema,
    "authHeader?": "boolean",
    "auth?": ProviderAuthSchema,         // '"apiKey" | "none" | "oauth"'
    "discovery?": ProviderDiscoverySchema,
    "models?": ModelDefinitionSchema.array(),
    "modelOverrides?": { "[string]": ModelOverrideSchema },
    "disableStrictTools?": "boolean",
    "transport?": '"pi-native"',
});
```

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `baseUrl` | `string` | 自定义模型时必填 | API 基址（如 `https://api.example.com/v1`） |
| `apiKey` | `string` | 自定义模型时必填（除非 `auth:"none"`） | **先当环境变量名查 `process.env[值]`，查不到当字面 token**；以 `!` 开头则执行命令取 stdout（见 §5） |
| `api` | enum | 模型级无 api 时必填 | 见 §2.4 |
| `headers` | `Record<string,string>` | 否 | 注入请求头；值同样支持 env 名/`!cmd` |
| `compat` | object | 否 | API 兼容性覆盖（见 §6.1） |
| `remoteCompaction` | object | 否 | provider 原生压缩端点（见 §6.2） |
| `authHeader` | `boolean` | 否 | `true` 时为该 provider 的模型注入 `Authorization: Bearer <apiKey>` |
| `auth` | `"apiKey"`\|`"none"`\|`"oauth"` | 否（默认 `apiKey`） | `none`=免鉴权（如本地 ollama）；`oauth` 在 models.yml 里 schema 接受但**不免除 apiKey 要求** |
| `discovery` | `{type: ...}` | 否 | 运行时动态发现模型（见 §2.5） |
| `models` | `ModelDefinition[]` | 否 | 该 provider 下的模型定义（见 §2.3） |
| `modelOverrides` | `Record<modelId, ModelOverride>` | 否 | 对内置模型做元数据覆盖 |
| `disableStrictTools` | `boolean` | 否 | 对 anthropic-messages 兼容端点关掉 `strict` 字段 |
| `transport` | `"pi-native"` | 否 | 走 omp auth-gateway 的 `POST /v1/pi/stream` |

**校验规则**（`validateProviderConfiguration`，`models-config.ts`）：

- 若 `models` 非空：`baseUrl` 必填；`apiKey` 必填（除非 `auth:"none"`）；每个 model 必须有 `id`，且 provider 级或 model 级要有 `api`。
- 若 `models` 为空（override-only）：至少要有 `baseUrl`/`apiKey`/`auth:"none"`/`headers`/`compat`/`disableStrictTools`/`modelOverrides`/`discovery` 之一。
- 若 `discovery` 启用且 `type !== "proxy"`：provider 级 `api` 必填。

### 2.3 Model 字段清单（`ModelDefinitionSchema`，bundle L169-261）

```ts
const ModelDefinitionSchema = type({
    id: "string",                      // 必填，非空
    "name?": "string",
    "api?": ApiSchema,
    "baseUrl?": "string",
    "reasoning?": "boolean",
    "thinking?": ModelThinkingSchema,
    "input?": '("text" | "image")[]',
    "supportsTools?": "boolean",
    "cost?": { input:"number", output:"number", cacheRead:"number", cacheWrite:"number" },
    "premiumMultiplier?": "number",
    "contextWindow?": "number",        // > 0
    "maxTokens?": "number",            // > 0
    "omitMaxOutputTokens?": "boolean",
    "headers?": { "[string]": "string" },
    "compat?": ApiCompatSchema,
    "contextPromotionTarget?": "string",
    "compactionModel?": "string",
    "remoteCompaction?": RemoteCompactionSchema,
});
```

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | `string`（必填） | 模型 id（选择器用 `provider/id`） |
| `name` | `string` | 显示名 |
| `api` | enum | 覆盖 provider 级 api |
| `baseUrl` | `string` | 覆盖 provider 级 baseUrl |
| `reasoning` | `boolean` | 是否推理模型 |
| `thinking` | object | thinking 控制配置（见 §6.3） |
| `input` | `("text"\|"image")[]` | 输入模态 |
| `supportsTools` | `boolean` | 原生工具调用 |
| `cost` | `{input,output,cacheRead,cacheWrite:number}` | $/百万 token |
| `premiumMultiplier` | `number` | Copilot premium 请求倍数（默认 1） |
| `contextWindow` | `number` | 上下文窗口 |
| `maxTokens` | `number` | 最大输出 token |
| `omitMaxOutputTokens` | `boolean` | 不在请求里发 max_tokens 字段 |
| `headers` | `Record<string,string>` | 覆盖 provider 级 headers |
| `compat` | object | API 兼容性覆盖 |
| `contextPromotionTarget` | `string` | 上下文溢出时切到的目标模型 |
| `compactionModel` | `string` | 仅用于压缩的模型 |
| `remoteCompaction` | object | provider 原生压缩端点 |

**ModelOverride**（对内置模型覆盖，`bundle` L228-262）：字段几乎同上，但 `id` 不要、`cost` 各项可选、无 `api`/`baseUrl`。

### 2.4 允许的 `api` 值（`ApiSchema`，bundle L89-92）

models.yml schema 里允许的**配置 api**（注意：运行时 `KnownApi` 更全，见 §3）：

```text
openai-completions | openai-responses | openai-codex-responses |
azure-openai-responses | anthropic-messages | bedrock-converse-stream |
google-generative-ai | google-gemini-cli | google-vertex
```

### 2.5 `discovery.type` 允许值（`ProviderDiscoverySchema`，bundle L263）

```text
ollama | llama.cpp | lm-studio | openai-models-list | proxy | litellm
```

- 隐式发现：未显式配置时，omp 会自动添加 `ollama`/`llama.cpp`/`lm-studio` 三个本地 provider（`docs/models.md`）。
- `proxy` 类型特殊：provider 级 `api` 可省略，按每个模型的 `supported_endpoint_types` 自动判定 anthropic/openai。

---

## 3. 运行时 Model 类型定义（catalog，权威 TS 类型）

> 源码：`packages/catalog/src/types.ts`（`Model`/`ModelSpec`/`Api`/`Provider`/各 compat 接口）

### 3.1 `Api` / `Provider`（types.ts L8-90）

```ts
export type KnownApi =               // L8
  | "openai-completions" | "openai-responses" | "openrouter"
  | "openai-codex-reponses" | "azure-openai-responses" | "anthropic-messages"
  | "bedrock-converse-stream" | "google-generative-ai" | "google-gemini-cli"
  | "google-vertex" | "ollama-chat" | "cursor-agent"
  | "gitlab-duo-agent" | "devin-agent";
export type Api = KnownApi | (string & {});   // L23  ← 运行时允许任意字符串
export type Provider = string;                 // L90  ← provider id 就是字符串
```

> 注意：**运行时 `Api` 比 models.yml 的 `ApiSchema` 多了** `openrouter`/`ollama-chat`/`cursor-agent`/`gitlab-duo-agent`/`devin-agent`（这些是内置专用 API，用户在 models.yml 里配不了，但 catalog 内部用）。

### 3.2 `Model<TApi>` 接口（types.ts **L810-933**）

```ts
export interface Model<TApi extends Api = Api> {   // L810
    id: string;
    requestModelId?: string;        // 线上实际发送的 model id（与本地 id 不同时）
    reasoningMode?: "pro";          // OpenAI Responses pro 推理路径
    name: string;
    api: TApi;
    provider: Provider;             // ← 模型通过此字段关联 provider
    baseUrl: string;
    reasoning: boolean;
    input: ("text" | "image")[];
    imageInputDecoder?: "stb";
    supportsTools?: boolean;
    supportsComputerUse?: boolean;
    supportsComputerUseConfig?: boolean;
    gitlabDuoWorkflowRootNamespaceId?: string;
    cursorMaxMode?: boolean;
    cost: { input:number; output:number; cacheRead:number; cacheWrite:number }; // $/百万 token
    premiumMultiplier?: number;
    contextWindow: number | null;
    maxTokens: number | null;
    omitMaxOutputTokens?: boolean;
    headers?: Record<string, string>;
    transport?: "pi-native";
    preferWebsockets?: boolean;
    useResponsesLite?: boolean;
    contextPromotionTarget?: string;
    compactionModel?: string;
    remoteCompaction?: RemoteCompactionConfig<TApi>;
    priority?: number;              // provider 分配优先级（越小越高）
    thinking?: ThinkingConfig;      // 推理能力元数据
    compat: CompatOf<TApi>;         // 完全解析后的兼容性记录（必填，buildModel 产出）
    compatConfig?: CompatConfigOf<TApi>;  // 原始稀疏 compat（仅自省）
    applyPatchToolType?: "freeform" | "function";
    isOAuth?: boolean;
}
```

### 3.3 `ModelSpec<TApi>`（types.ts **L935**）—— 用户配置/catalog/发现的输入形态

```ts
export interface ModelSpec<TApi extends Api = Api>
    extends Omit<Model<TApi>, "compat" | "compatConfig" | "supportsComputerUseConfig"> {
    compat?: CompatConfigOf<TApi>;   // 稀疏 compat 覆盖；buildModel 会解析成 Model.compat
}
```

> 即：`ModelSpec`（输入）的 `compat` 是**可选的稀疏覆盖**；`buildModel()` 把它解析成 `Model`（运行时）的**完整必填** `compat`。你做转换时，用户配置侧对应 `ModelSpec`，运行时侧对应 `Model`。

### 3.4 `ThinkingConfig`（types.ts L70-89）

```ts
export interface ThinkingConfig {
    mode: ThinkingControlMode;                      // "effort"|"budget"|"google-level"|"anthropic-adaptive"|"anthropic-budget-effort"
    efforts: readonly Effort[];                     // "minimal"|"low"|"medium"|"high"|"xhigh"|"max"，有序
    defaultLevel?: Effort;
    effortMap?: Partial<Record<Effort, string>>;    // effort→provider 线值
    supportsDisplay?: boolean;
    effortRouting?: Readonly<Partial<Record<Effort|"off", string>>>;
    effortBudgets?: Readonly<Partial<Record<Effort, number>>>;
    suppressWhenOff?: boolean;
    requiresEffort?: boolean;
}
```

### 3.5 模型如何关联 provider

- 每个 `Model` 有 `provider: string` 字段（即 provider id）。
- 注册表以 `Map<providerId, Map<modelId, Model>>` 组织（`packages/catalog/src/models.ts`）。
- 选择器格式：`<provider>/<modelId>`（如 `anthropic/claude-opus-4-8`），或规范 id（如 `claude-opus-4-6`，经 canonical coalescing 展开到多个具体 variant）。

---

## 4. 内置 Provider 预设 / Registry 机制

omp 有**双层 provider 描述**（`docs/adding-a-provider.md`）：

### 4.1 Catalog 半边（`packages/catalog/src/provider-models/descriptors.ts`）

`ProviderCatalogEntry`（`descriptor-types.ts`）：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | `string`（必填） | `KnownProvider` 联合类型成员 |
| `defaultModel` | `string`（必填） | 无显式选择时的默认模型 |
| `envVars` | `readonly string[]` | **运行时 API key 环境变量回退**（按序查），如 `["ANTHROPIC_API_KEY"]` |
| `createModelManagerOptions` | factory | 运行时模型发现工厂；存在（且非 `specialModelManager`）⇒ 进 `PROVIDER_DESCRIPTORS` |
| `allowUnauthenticated` | `boolean` | 无 key 也创建 manager（如 ollama） |
| `dynamicModelsAuthoritative` | `boolean` | 发现成功则替换内置模型 |
| `catalogDiscovery` | `{label, envVars?, oauthProvider?, allowUnauthenticated?}` | 离线 catalog 生成（`generate-models.ts`） |
| `specialModelManager` | `boolean` | 专用工厂（`google-antigravity`/`google-gemini-cli`/`openai-codex`） |

示例（`descriptors.ts` L113-）：

```ts
{ id: "anthropic", defaultModel: "claude-opus-4-8", envVars: ["ANTHROPIC_API_KEY"],
  createModelManagerOptions: (c) => anthropicModelManagerOptions(c),
  catalogDiscovery: { label: "Anthropic" } },
{ id: "ollama", defaultModel: "...", allowUnauthenticated: true, ... },  // L321
{ id: "openai", defaultModel: "gpt-5.5", envVars: ["OPENAI_API_KEY"], ... }, // L335
```

内置 provider 约 **60 个**（README 称 "40+ providers"），含 anthropic、openai、google、xai、mistral、groq、cerebras、fireworks、together、openrouter、deepseek、cursor、github-copilot、gitlab-duo、kimi/moonshot、alibaba、qwen、minimax、z.ai/zhipu、xiaomi、ollama、llama.cpp、lm-studio、vllm、litellm 等。内置模型库在 `packages/catalog/src/models.json`（2.1MB，生成产物）。

### 4.2 Auth 半边（`packages/ai/src/registry/*.ts`）

`ProviderDefinition`（`packages/ai/src/registry/types.ts` L36-57）：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | `string`（必填） | provider id |
| `name` | `string`（必填） | `/login` 列表显示名 |
| `available` | `boolean` | 是否在 login 列表可用 |
| `showInLoginList` | `boolean` | 是否显示 |
| `envKeys` | `string \| (() => string\|undefined)` | **计算式** env 回退（覆盖 catalog 的 `envVars`）；普通 provider 用 catalog 的 `envVars` 即可 |
| `login` | `(cb) => Promise<OAuthCredentials \| string>` | 交互式登录；存在 ⇒ 进 `OAuthProvider` 联合、`/login` 列表 |
| `refreshToken` | `(cred) => Promise<OAuthCredentials>` | OAuth 刷新 |
| `getApiKey` | `(cred) => string` | 从 OAuth 凭证提取 apiKey |
| `storeCredentialsAs` | `string` | 用别的 provider id 存凭证（如 `openai-codex-device`⇒`openai-codex`） |
| `callbackPort` | `number` | auth-broker 回调端口 |
| `pasteCodeFlow` | `boolean` | OAuth 粘贴码流程 |

所有定义在 `packages/ai/src/registry/registry.ts` 的 `ALL` 数组里登记（顺序 = `/login` 列表顺序）。`OAuthProvider` 联合、env-key map、回调端口 map 都**从 registry 派生**。

---

## 5. 认证 / API Key 机制

### 5.1 解析优先级（`docs/models.md`，源码 `packages/coding-agent/src/config/model-registry.ts`）

请求某 provider 的 key 时，**有效顺序**：

1. **运行时覆盖**（CLI `--api-key`）
2. **配置覆盖**（`models.yml` 的 `providers.<name>.apiKey`）
3. **存储的 OAuth 凭证**（带 refresh）
4. **`/login` 存入的 API key**
5. **环境变量映射**（`OPENAI_API_KEY`、`ANTHROPIC_API_KEY` 等，由 catalog `envVars` / registry `envKeys` 定义）
6. 其他存储的 API key（如 broker 迁移副本）
7. ModelRegistry fallback resolver（自定义 provider 的 env-名/字面量语义）

### 5.2 `apiKey` 值的语义（`model-registry.ts` L320-330，`resolveConfigValue`）

```ts
function resolveConfigValue(valueConfig: string): string | undefined {
    if (valueConfig.startsWith("!")) return resolveCommandConfig(valueConfig.slice(1).trim());
    const envValue = Bun.env[valueConfig];
    if (envValue) return envValue;       // 先当环境变量名
    return valueConfig;                   // 查不到 → 当字面 token
}
```

即 `apiKey` 值有三种形式：

- **`!cmd`**：执行 shell 命令，取 stdout（trim，10s 超时，失败/空则省略）。例：`apiKey: "!op read op://dev/openai/api-key"`。成功输出进程内缓存。
- **环境变量名**：如 `apiKey: ANTHROPIC_API_KEY` → 查 `process.env["ANTHROPIC_API_KEY"]`，有则用。
- **字面量**：env 查不到时，把字符串本身当 token。例：`apiKey: sk-xxxx`。

`headers` 的值同样支持这三种语义。`authHeader: true` 时自动注入 `Authorization: Bearer <resolved-key>`。

### 5.3 凭证存储

- 本地 SQLite（`auth.db`，表 `auth_credentials`），凭证类型 `api_key` 或 OAuth（含 `refreshToken`）。
- **Broker 模式**：设 `OMP_AUTH_BROKER_URL`（或 `auth.broker.url`）时，本地存储被 `RemoteAuthCredentialStore` 替代，OAuth refresh 走 broker 的 `POST /v1/credential/:id/refresh`（见 `docs/auth-broker-gateway.md`）。
- 凭证支持**轮询（round-robin）**：同一 provider 可堆叠多个 key，运行时按 session 亲和性 + 每 key 退避轮换。

### 5.4 免鉴权 provider

`auth: "none"` 的 provider（如本地 ollama/llama.cpp/lm-studio）被视为无需凭证即可用；`getApiKey*` 返回 `kNoAuth`。

---

## 6. 关键子结构详解

### 6.1 `compat`（OpenAICompat / AnthropicCompat / BedrockCompat）

> 源码：`packages/catalog/src/types.ts`，`OpenAICompat` L169、`AnthropicCompat` L403、`BedrockCompat` 在 L~780。

`compat` 是**按 `api` 类型分派**的稀疏覆盖。models.yml 里 `api` 决定用哪个 compat 接口（`CompatConfigOf<TApi>`，types.ts 末尾）：

- `openai-completions` / `openrouter` / `openai-responses` / `azure-openai-responses` / `openai-codex-responses` → **`OpenAICompat`**（L169，字段极多）
- `anthropic-messages` → **`AnthropicCompat`**（L403）
- `bedrock-converse-stream` → **`BedrockCompat`**

**OpenAICompat 常用字段**（完整见源码，这里列转换常用的）：

| 字段 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `supportsStore` | boolean | URL 自检 | 是否支持 `store` |
| `supportsDeveloperRole` | boolean | URL 自检 | 支持 `developer` role |
| `supportsMultipleSystemMessages` | boolean | URL 自检 | 多条 system 消息 |
| `supportsReasoningEffort` | boolean | URL 自检 | 支持 `reasoning_effort` |
| `reasoningEffortMap` | `Partial<Record<Effort,string>>` | — | effort→线值映射 |
| `maxTokensField` | `"max_completion_tokens"\|"max_tokens"` | URL 自检 | max token 字段名 |
| `supportsUsageInStreaming` | boolean | true | 流式 usage |
| `requiresToolResultName` | boolean | URL 自检 | tool 结果需 `name` |
| `requiresMistralToolIds` | boolean | URL 自检 | Mistral 工具 id 格式 |
| `thinkingFormat` | `"openai"\|"openrouter"\|"zai"\|"qwen"\|"qwen-chat-template"` | `"openai"` | reasoning 参数格式 |
| `reasoningContentField` | `"reasoning_content"\|"reasoning"\|"reasoning_text"` | URL 自检 | reasoning 内容字段 |
| `requiresReasoningContentForToolCalls` | boolean | false | 工具调用消息需 reasoning_content |
| `allowsSyntheticReasoningContentForToolCalls` | boolean | true | 允许合成占位 reasoning_content |
| `requiresAssistantContentForToolCalls` | boolean | false | 工具调用消息需非空 content |
| `supportsToolChoice` | boolean | true | 支持 `tool_choice` |
| `supportsForcedToolChoice` | boolean | true | 支持强制 `tool_choice` |
| `disableReasoningOnForcedToolChoice` | boolean | 自检 | 强制工具时丢 reasoning |
| `disableReasoningOnToolChoice` | boolean | 自检 | 任何 tool_choice 时丢 reasoning |
| `openRouterRouting` | `{only?:string[], order?:string[]}` | — | OpenRouter 路由 |
| `vercelGatewayRouting` | `{only?,order?,caching?,cacheAnchorItems?,cacheTtl?}` | — | Vercel AI Gateway |
| `extraBody` | `Record<string,unknown>` | — | 额外请求体字段 |
| `cacheControlFormat` | `"anthropic"` | — | prompt cache 标记 |
| `supportsStrictMode` | boolean | 自检 | tool 定义 `strict` |
| `toolStrictMode` | `"all_strict"\|"none"` | — | 工具 schema 严格模式 |
| `streamIdleTimeoutMs` | `number>=0` | 自检 | 流式空闲超时 |
| `supportsLongPromptCacheRetention` | boolean | 自检 | 24h 缓存保留 |
| `supportsReasoningParams` | boolean | 自检 | 是否允许发 reasoning 参数 |
| `alwaysSendMaxTokens` | boolean | 自检 | 总发 max_tokens |
| `strictResponsesPairing` | boolean | 自检 | Responses 工具历史严格配对 |
| `supportsImageDetailOriginal` | boolean | 自检 | `detail:"original"` |
| `whenThinking?` | `Partial<OpenAICompat>` | — | 仅 thinking 模式生效的 compat 增量 |

models.yml schema 里 `OpenAICompatFields`（bundle L21-58）是上述的一个子集（精简了 Anthropic 专用 flags，但 `ApiCompatSchema` 同时合并了两者，见 bundle L107）。

### 6.2 `remoteCompaction`（`RemoteCompactionConfig`，types.ts L~790）

```ts
{ enabled?: boolean; api?: Api; endpoint?: string;
  v2StreamingEnabled?: boolean; v2Endpoint?: string;
  streamingEndpoint?: string; model?: string; }
```

### 6.3 `thinking`（`ModelThinkingSchema`，bundle L110-150）

```yaml
thinking:
  mode: effort|budget|google-level|anthropic-adaptive|anthropic-budget-effort
  efforts: [minimal, low, medium, high, xhigh, max]   # 或用 legacy minLevel/maxLevel
  defaultLevel: medium
  effortMap: { high: "high", max: "max" }
  supportsDisplay: true
```

---

## 7. config.yml —— 模型选择 / 角色 / 路由

> 源码：`packages/coding-agent/src/config/settings-schema.ts`（5835 行的 settings 表）

config.yml 的模型相关字段（这些不在 models.yml 里）：

| 字段 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `modelRoles` | `Record<string,string>`（L564） | `{}` | 角色→选择器。键是角色名，值是 `provider/modelId` 或规范 id（如 `gpt-5.3-codex`），可带 `:thinkingLevel` 后缀 |
| `enabledModels` | `array`（L522） | `[]` | 启用模型；支持规范 id（展开所有 variant）、`provider/modelId`、glob、**path-scoped**（见下） |
| `disabledProviders` | `array`（L524） | `[]` | 禁用 provider；支持 path-scoped |
| `modelProviderOrder` | `array`（L568） | `[]` | 规范 provider 优先级 |
| `cycleOrder` | `array`（L570） | `["smol","default","slow"]`（L315） | `Ctrl+P` 循环顺序 |
| `modelRoleStorage` | `"global"\|"project"`（L546） | `"global"` | 角色存哪一层 |
| `modelTags` | `record`（L566） | `{}` | 模型标签 |
| `retry.fallbackChains` | `Record<string,string[]>`（L1581） | `{}` | 角色/`provider/modelId`/`provider/*` → 有序 fallback 选择器 |
| `retry.fallbackRevertPolicy` | `"cooldown-expiry"\|"never"`（L1622） | `"cooldown-expiry"` | 何时回退主模型 |
| `providers.maxInFlightRequests` | `Record<string,number>`（L526） | `{}` | 每 provider 最大并发请求 |
| `providers.anthropic.serverSideFallback` | `boolean`（L1612） | `false` | Anthropic 服务端 fallback |
| `providers.kimiApiFormat` | `"openai"\|"anthropic"` | — | Kimi 请求格式 |
| `providers.openaiWebsockets` | `"auto"\|"off"\|"on"` | — | OpenAI Codex websocket |

**支持的角色**（`docs/models.md`）：`default`、`smol`、`slow`、`vision`、`plan`、`designer`、`commit`、`tiny`、`task`、`advisor`。

**path-scoped 示例**：

```yaml
enabledModels:
  - claude-sonnet-4-5            # 字符串项，全局生效
  - path: ~/work                 # scoped 项
    models:
      - anthropic/claude-opus-4-5
disabledProviders:
  - ollama
  - path: ~/private
    providers: [anthropic]
```

（`path`/`paths`/`pathPrefix`/`pathPrefixes` 任一；`models`/`providers`/`values` 任选对应键）

---

## 8. 与上游 pi 的差异（重点）

> 上游 = [badlogic/pi-mono](https://github.com/badlogic/pi-mono)（即 [earendil-works/pi-coding-agent](https://github.com/earendil-works/pi-coding-agent) / `@earendil-works/*` / `@mariozechner/*`）。
> 差异来源：README "Fork of Pi"、`docs/porting-from-pi-mono.md`、本地已装的 pi（`~/.pi/agent/*.json`）对照。

### 8.1 配置目录与文件名（**最大差异，直接影响你的转换**）

| 维度 | 上游 pi | oh-my-pi (omp) |
| --- | --- | --- |
| 配置根目录 | `~/.pi/` | `~/.omp/` |
| agent 子目录 | `~/.pi/agent/` | `~/.omp/agent/` |
| 项目级 | `<cwd>/.pi/` | `<cwd>/.omp/` |
| 主配置文件 | `settings.json`（JSON） | `config.yml`（**YAML**，fallback `.yaml`） |
| provider/model 文件 | `models.json`（JSON） | `models.yml`（**YAML**，fallback `.yaml`；旧 `.json` 自动迁移） |
| 凭证文件 | `auth.json`（JSON） | `auth.db`（**SQLite**） |
| 模型存储 | `models.json` + `models-store.json` | catalog 内置 + SQLite 模型缓存 |
| 二进制/CLI | `pi` | `omp` |
| npm scope | `@earendil-works/*`、`@mariozechner/*` | `@oh-my-pi/*` |
| profile 变量 | `PI_PROFILE` | `OMP_PROFILE`（`PI_PROFILE` 兼容） |

> omp **刻意不读 `.pi` 目录**（`config.ts` 发现顺序 `.omp→.claude→.codex→.gemini`，不含 `.pi`）。唯一读旧配置的方式是把 `PI_CONFIG_DIR=.pi`。

### 8.2 配置内容字段差异

| 字段/概念 | 上游 pi (models.json) | oh-my-pi (models.yml) |
| --- | --- | --- |
| 顶层结构 | `{ providers: { <id>: {...} } }` | **相同** `{ providers: {...} }`（+ 新增 `equivalence`） |
| provider 字段 | `baseUrl/apiKey/api/headers/models/...` | **超集**：+ `auth`/`discovery`/`compat`/`disableStrictTools`/`transport`/`authHeader`/`modelOverrides`/`remoteCompaction` |
| model thinking 配置 | `thinkingLevelMap`（对象，key=effort，value=线值或 null） | **改为 `thinking` 对象**：`{mode, efforts, defaultLevel, effortMap, ...}`（`thinking.effortMap` 替代 `thinkingLevelMap`）；schema 还兼容 legacy `levels`/`minLevel`+`maxLevel` |
| `compat` | 较少 flags | **大幅扩展**：数十个新 flag（`thinkingFormat`、`reasoningContentField`、`vercelGatewayRouting`、`toolSchemaFlavor`、`whenThinking`、`streamIdleTimeoutMs` 等） |
| `cost` | `{input,output,cacheRead,cacheWrite}` + 可选 `tiers`（阶梯定价） | `{input,output,cacheRead,cacheWrite}`（**无 `tiers`**）+ provider 级 `premiumMultiplier` |
| 角色系统 | `default`/`smol`/`slow`/`plan`/`commit` 等 | **扩展**：+ `vision`/`designer`/`tiny`/`task`/`advisor` |
| fallback | 基础 | `retry.fallbackChains`（per-role/per-model/`provider/*`）+ `retry.fallbackRevertPolicy` + path-scoped `enabledModels`/`disabledProviders` |
| 发现 | ollama/llama.cpp/lm-studio | + `openai-models-list`/`proxy`/`litellm` discovery + 隐式自动发现 + LiteLLM rich metadata |
| 内置 provider 数 | 较少 | **~60 个**（README "40+"），大量国产/网关：cursor/copilot/gitlab-duo/kimi/alibaba/qwen/minimax/z.ai/xiaomi/qianfan/nanoGpt/novita/venice/kilo/zenmux/opencode-go/opencode-zen 等 |
| 规范模型 (canonical) | 无/弱 | 完整 canonical coalescing + `equivalence.overrides/exclude` + `modelProviderOrder` |
| provider 注册方式 | `pi.registerProvider()`（扩展 API） | `pi.registerProvider()` **保留**（兼容）+ models.yml 声明式（更强） |
| provider 预设来源 | pi-ai registry 内联 | **拆成两半**：catalog 半边（`packages/catalog/.../descriptors.ts`）+ auth 半边（`packages/ai/src/registry/*.ts`），单一来源派生 |
| schema 引擎 | Zod-like | **ArkType**（`scope({},{jitless:true})`） |

### 8.3 运行时/架构差异（README）

- **Rust 原生核**（~55k 行，`crates/pi-natives` 等）：ripgrep/glob/shell(brush)/AST/tree-sitter/PTY/highlight/BPE 全部 in-process，不再 fork-exec `rg`/`grep`/`find`/`bash`。
- **LSP 全面接入**写操作（`workspace/willRenameFiles` 等）、**DAP 调试器**（lldb/dlv/debugpy）、**Python+Bun 持久 kernel**（可回调 agent 工具）、**hashline 编辑**（内容哈希锚点）、**subagent**（typed results）、**advisor**（第二模型旁观）、**collab**（relay 共享会话）、**Hindsight memory**（SQLite，跨会话）、**ACP**（编辑器协议）。
- 内置 importer：直接读 `.claude`/`.cursor`/`.codex`/`.gemini`/`.cline`/`.windsurf`/`AGENTS.md`/copilot 等（无需迁移脚本）。

### 8.4 转换注意事项（写 model-sync 代码时）

1. **JSON↔YAML 互转**：pi→omp 时把 `models.json` 的 JSON 写成 `models.yml`（YAML）；omp→pi 时反向。字段大小写/嵌套需处理 `thinkingLevelMap`↔`thinking.effortMap`。
2. **目录映射**：`~/.pi/agent` ↔ `~/.omp/agent`；注意 omp 项目级是 `<cwd>/.omp`。
3. **角色名**：pi 的角色集是 omp 的子集；omp→pi 时丢弃 `vision`/`designer`/`tiny`/`task`/`advisor`。
4. **compat 字段**：omp→pi 时大量新 flag 无对应，需丢弃或降级；`cost.tiers`（pi 有）在 omp 无，需特殊处理。
5. **apiKey 语义**：两边都支持字面量；omp 额外支持 env 名/`!cmd`，pi→omp 时字面 key 直接放 `apiKey` 即可。
6. **discovery**：omp 新增的 `proxy`/`litellm`/`openai-models-list` 在 pi 无对应。
7. **规范 id / equivalence / modelProviderOrder / fallbackChains**：omp 专有，pi 无。

---

## 9. 完整配置示例（真实）

### 9.1 `~/.omp/agent/models.yml`（自定义 OpenAI-兼容 provider，来自 README）

```yaml
providers:
  spark:
    baseUrl: http://192.168.10.223:8000/v1
    api: openai-completions
    apiKey: dummy
    models:
      - id: minimax-m3
        name: MiniMax M3
        contextWindow: 100000
        maxTokens: 32000
```

### 9.2 完整 `models.yml`（综合：多 provider、override、discovery、auth 变体）

```yaml
# ~/.omp/agent/models.yml
providers:
  # 自定义 OpenAI-兼容网关，带完整字段
  my-gateway:
    baseUrl: https://api.example.com/v1
    apiKey: MY_GATEWAY_API_KEY        # 先查环境变量，查不到当字面量
    api: openai-completions
    authHeader: true
    headers:
      X-Team: platform
    disableStrictTools: false
    models:
      - id: gpt-pro
        name: GPT Pro
        reasoning: true
        input: [text, image]
        contextWindow: 128000
        maxTokens: 16384
        cost: { input: 10, output: 30, cacheRead: 1.25, cacheWrite: 0 }
        thinking:
          mode: effort
          efforts: [low, medium, high]
          defaultLevel: medium
        headers:
          X-Model: pro
        compat:
          supportsStore: true
          supportsDeveloperRole: true
          supportsReasoningEffort: true
          maxTokensField: max_completion_tokens
          thinkingFormat: openai
          extraBody: { gateway: m1-01 }

  # override-only：改内置 anthropic 的 baseUrl/key
  anthropic:
    baseUrl: https://proxy.anthropic.example
    apiKey: "!op read op://dev/anthropic/key"   # 执行命令取 key
    headers:
      X-Team-Key: "!bw get password omp-team-key"

  # 免鉴权本地 ollama（discovery）
  ollama:
    baseUrl: http://127.0.0.1:11434
    api: openai-responses
    auth: none
    discovery:
      type: ollama

  # LiteLLM proxy（discovery）
  litellm-gateway:
    baseUrl: http://gateway.example:4000/v1
    apiKey: LITELLM_API_KEY
    api: openai-completions
    discovery:
      type: litellm

  # 对内置 openai 模型做元数据覆盖
  openai:
    modelOverrides:
      gpt-5.5:
        name: GPT 5.5 (tuned)
        contextWindow: 400000

# 规范模型分组
equivalence:
  overrides:
    my-gateway/gpt-pro: gpt-5.5
  exclude:
    - demo/gpt-pro-preview
```

### 9.3 `~/.omp/agent/config.yml`（模型选择片段）

```yaml
# ~/.omp/agent/config.yml
modelRoles:
  default: anthropic/claude-opus-4-8
  smol: "@slow"                # 角色别名，引用另一角色
  slow: openai/gpt-5.5
  advisor: openai-codex/gpt-5.5
  commit: anthropic/claude-haiku-4-5
  tiny: openai/gpt-5.5-mini

enabledModels:
  - claude-sonnet-4-5          # 规范 id，展开所有 variant
  - anthropic/claude-opus-4-5  # 精确
  - path: ~/work               # 仅在该目录树下启用
    models:
      - anthropic/claude-opus-4-5

disabledProviders:
  - ollama
  - path: ~/private
    providers: [anthropic]

modelProviderOrder: [anthropic, openai, google]
cycleOrder: [smol, default, slow]

retry:
  fallbackChains:
    default: ["openai/gpt-4o-mini"]
    "google-antigravity/*": ["google/*", "google-vertex/*"]
  fallbackRevertPolicy: cooldown-expiry

providers:
  maxInFlightRequests: { anthropic: 4, openai: 8 }
  anthropic:
    serverSideFallback: false
```

### 9.4 对照：上游 pi 的 `~/.pi/agent/models.json`（真实用户文件）

```json
{
  "providers": {
    "llm": {
      "baseUrl": "https://llm.cccloud.xin/anthropic",
      "api": "anthropic-messages",
      "apiKey": "ah-fd1963b99f162249dcc45d2aecc61033a85e9be37dcc571f6fb74068423a0b37",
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
          "id": "deepseek-v4-flash",
          "reasoning": true,
          "input": ["text"],
          "contextWindow": 1000000,
          "maxTokens": 384000,
          "thinkingLevelMap": {          // ← pi 用这个；omp 用 thinking.effortMap
            "minimal": null, "low": null, "medium": null,
            "high": "high", "xhigh": null, "max": "max"
          },
          "cost": { "input": 0.14, "output": 0.28, "cacheRead": 0.0028, "cacheWrite": 0 }
        }
      ]
    }
  }
}
```

> 注意 pi 的 `thinkingLevelMap`（含 `null` 值表示禁用该 effort）与 omp `thinking.effortMap` 的语义差异——转换时要映射。

---

## 10. 配置 schema 源码位置索引（文件 + 行号）

| 内容 | 文件 | 行号 |
| --- | --- | --- |
| 路径常量（`.omp`、`config.yml`） | `packages/utils/src/dirs.ts` | L20, L23, L26 |
| `getAgentDir()` / `getProjectAgentDir()` | `packages/utils/src/dirs.ts` | L493, L498-499 |
| `getConfigDirName()`（`PI_CONFIG_DIR` 覆盖） | `packages/utils/src/dirs.ts` | L206-207 |
| profile 重定位（`~/.omp/profiles/<n>/agent`） | `packages/utils/src/dirs.ts` | L210-213 |
| `ConfigFile<T>`（格式支持、JSON→YAML 迁移、ArkType 校验） | `packages/coding-agent/src/config/config-file.ts` | 全文件（`migrateJsonToYml` L40-77，格式判定 L160-180） |
| **`models.yml` schema（ArkType）** | `packages/coding-agent/src/config/models-config-schema-bundle.ts` | `ApiSchema` L89、`ModelDefinitionSchema` L169、`ModelThinkingSchema` L110、`ProviderDiscoverySchema` L263、`ProviderAuthSchema` L267、`ProviderConfigSchema` L269、`ModelsConfigSchema` L300 |
| `ModelsConfigFile`（加载器 + 跨字段校验） | `packages/coding-agent/src/config/models-config.ts` | 末尾（`validateProviderConfiguration` L17-95） |
| `resolveConfigValue`（apiKey 的 env/字面/`!cmd` 语义） | `packages/coding-agent/src/config/model-registry.ts` | L320-330 |
| apiKey 解析优先级 / `getApiKey*` | `packages/coding-agent/src/config/model-registry.ts` | L2382, L2400, L2420 |
| **config.yml 的 settings schema** | `packages/coding-agent/src/config/settings-schema.ts` | `enabledModels` L522、`disabledProviders` L524、`providers.maxInFlightRequests` L526、`modelRoleStorage` L546、`modelRoles` L564、`modelTags` L566、`modelProviderOrder` L568、`cycleOrder` L570、`retry.fallbackChains` L1581、`retry.fallbackRevertPolicy` L1622、`providers.anthropic.serverSideFallback` L1612 |
| settings 加载（global/project/CLI overlay 优先级、迁移） | `packages/coding-agent/src/config/settings.ts` | L379-380（`configPath`）、L1244（project `.omp/config.yml`）、L1216-1326（迁移） |
| **`Model<TApi>` / `ModelSpec` / `Api` / `Provider` 类型** | `packages/catalog/src/types.ts` | `KnownApi` L8、`Api` L23、`Provider` L90、`OpenAICompat` L169、`AnthropicCompat` L403、`Model` **L810**、`ModelSpec` **L935** |
| `ThinkingConfig` | `packages/catalog/src/types.ts` | L70-89 |
| `Usage`（cost 计算） | `packages/catalog/src/types.ts` | L94-160 |
| 内置模型库（生成产物） | `packages/catalog/src/models.json` | （2.1MB） |
| catalog 加载（`getBundledModels`/`calculateCost`） | `packages/catalog/src/models.ts` | 全文件 |
| **内置 provider 预设表（catalog 半边）** | `packages/catalog/src/provider-models/descriptors.ts` | `anthropic` L113、`ollama` L321、`openai` L335 等（~60 项） |
| `ProviderCatalogEntry` / `ProviderDescriptor` 类型 | `packages/catalog/src/provider-models/descriptor-types.ts` | 全文件 |
| **`ProviderDefinition`（auth 半边）** | `packages/ai/src/registry/types.ts` | L36-57 |
| auth registry `ALL`（login 列表顺序） | `packages/ai/src/registry/registry.ts` | — |
| 凭证存储（SQLite、round-robin、broker） | `packages/ai/src/auth-storage.ts` | （340KB；`StoredAuthCredential` L155、`SerializedAuthStorage` L138） |
| model-registry 主流程（merge/override/discovery） | `packages/coding-agent/src/config/model-registry.ts` | L1822, L1914（refresh pipeline） |
| 文档：models.yml/config 全参考 | `docs/models.md` | — |
| 文档：配置发现/优先级 | `docs/config-usage.md` | — |
| 文档：添加 provider | `docs/adding-a-provider.md` | — |
| 文档：从 pi-mono 移植（差异） | `docs/porting-from-pi-mono.md` | — |
| 文档：本地模型/discovery | `docs/local-models.md` | — |
| 文档：auth broker/gateway | `docs/auth-broker-gateway.md` | — |

---

## 附：转换代码（model-sync）建议的最小字段映射

**Provider 映射**（omp `models.yml` → 中间表示）：

```yaml
providers.<id>:
  baseUrl   → provider.baseURL
  apiKey    → provider.apiKey（注意 env-名/字面/!cmd 三态）
  api       → provider.apiProtocol
  headers   → provider.headers
  auth      → provider.authMode ("apiKey"|"none"|"oauth")
  discovery → provider.discovery
  models[]  → provider.models[]
  modelOverrides → provider.modelOverrides
  # omp 专有（pi 无）：compat, disableStrictTools, transport, authHeader, remoteCompaction
```

**Model 映射**：

```yaml
id, name, reasoning, input, supportsTools, contextWindow, maxTokens,
cost{input,output,cacheRead,cacheWrite}, headers → 直接映射
omp thinking{mode,efforts,effortMap,...}  ↔  pi thinkingLevelMap{effort: wireValue|null}
omp compat.*（大量） → pi 仅有少量对应，其余降级/丢弃
omp contextPromotionTarget/compactionModel/remoteCompaction → pi 无（omp 专有）
pi cost.tiers[]（阶梯定价） → omp 无（pi 专有，需在中间表示保留）
```

**角色映射**：omp `modelRoles`（含 `default/smol/slow/plan/commit/vision/designer/tiny/task/advisor`）→ pi 子集（丢弃 `vision/designer/tiny/task/advisor`）。
