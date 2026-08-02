# model-sync

> 在 opencode、pi、oh-my-pi 三个 AI coding agent 之间同步供应商（provider）与模型（model）配置。

## 为什么需要这个工具？

目前主流的终端 AI coding agent（opencode、pi、oh-my-pi）各自维护独立的 provider/model 配置体系，字段定义、文件格式、存放位置都不一样。当你新增一个自建模型网关（例如 OpenAI 兼容代理）时，需要手动在三个地方重复配置，既繁琐又容易出错。

`model-sync` 用一个中间表示（IR）作为"单一事实源"，通过转换器在三者之间双向同步。

## 三个目标项目的配置规则速览

详细调研见 [`research-opencode.md`](./research-opencode.md)、[`research-pi.md`](./research-pi.md)、[`research-oh-my-pi.md`](./research-oh-my-pi.md)。

| 维度 | opencode | pi | oh-my-pi |
| ------ | ---------- | ---- | ---------- |
| **仓库** | [sst/opencode](https://github.com/sst/opencode) | [earendil-works/pi-coding-agent](https://github.com/earendil-works/pi-coding-agent) | [can1357/oh-my-pi](https://github.com/can1357/oh-my-pi) |
| **配置文件（全局）** | `~/.config/opencode/opencode.json` | `~/.pi/agent/models.json` | `~/.omp/agent/models.yml` |
| **格式** | JSON / JSONC | JSON | **YAML** |
| **Provider 容器** | `provider` map（key = provider_id） | `providers` map | `providers` map |
| **Model 关联** | 嵌套在 `provider.<id>.models` map | 嵌套在 `providers.<id>.models[]` | 嵌套在 `providers.<id>.models[]` |
| **API key 存放** | `~/.local/share/opencode/auth.json`（独立文件） | `~/.pi/agent/auth.json`（独立文件，优先级最高） | SQLite 凭证库 / `apiKey` 字段 |
| **环境变量** | `provider.<id>.env[]`（候选列表） | `apiKey: "$VAR"` 插值 | `apiKey` 先查环境变量 |
| **思考能力表达** | `model.reasoning`（布尔） | `reasoning` + `thinkingLevelMap` | `reasoning` + `thinking.effortMap` |
| **价格单位** | $/M tokens（`cost.input/output`） | $/M tokens（`cost.input/output/cacheRead/cacheWrite`） | $/M tokens（同 pi） |
| **Schema 引擎** | Effect Schema | TypeScript interface（custom-provider.md） | ArkType |

### 共同字段（可无损同步）

- provider：`id`、`baseUrl`、`api` 类型、`apiKey`、`headers`
- model：`id`、`name`、`reasoning`、`input`（多模态）、`contextWindow`、`maxTokens`、`cost`

### 差异点（转换时需映射）

- **格式**：pi=JSON、opencode=JSON/JSONC、oh-my-pi=YAML
- **思考级别映射**：pi 的 `thinkingLevelMap` ↔ oh-my-pi 的 `thinking.effortMap`；opencode 只有布尔 `reasoning`
- **compat 标志**：oh-my-pi 扩展最多，opencode 用透传 `options`，pi 居中
- **认证**：三者都支持 `auth.json`/独立凭证 + 环境变量，但解析优先级不同

## 状态

🚧 **早期开发中** —— 目前处于配置规则调研阶段，转换器尚未实现。

### 已完成

- [x] opencode 配置规则调研（[research-opencode.md](./research-opencode.md)）
- [x] pi 配置规则调研（[research-pi.md](./research-pi.md)）
- [x] oh-my-pi 配置规则调研（[research-oh-my-pi.md](./research-oh-my-pi.md)）

### 规划

- [ ] 设计中间表示（IR）Schema
- [ ] 实现三套配置的读写器（reader/writer）
- [ ] 实现三套转换器（IR ↔ 各格式）
- [ ] GUI / CLI 界面
- [ ] dry-run 预览 + deep-merge 安全写入

## 技术栈

- **Rust** —— 核心转换引擎（类型安全、高性能、易做多平台分发）
- **Node.js** —— 绑定与工具链
- App 形式交付

## License

MIT
