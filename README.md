### 已完成

- [x] opencode 配置规则调研（[research-opencode.md](./research-opencode.md)）
- [x] pi 配置规则调研（[research-pi.md](./research-pi.md)）
- [x] oh-my-pi 配置规则调研（[research-oh-my-pi.md](./research-oh-my-pi.md)）
- [x] Tauri 2 桌面端骨架（Rust 后端 + React/TS 前端）
- [x] 中间表示（IR）设计（[`src-tauri/src/ir/mod.rs`](./src-tauri/src/ir/mod.rs)）
- [x] 配置路径解析 + 工具检测命令（[`src-tauri/src/paths.rs`](./src-tauri/src/paths.rs)）

### 规划

- [ ] 实现三套配置的读写器（reader/writer）
- [ ] 实现三套转换器（IR ↔ 各格式）
- [ ] 同步 GUI 界面
- [ ] dry-run 预览 + deep-merge 安全写入

## 开发

```bash
pnpm install          # 安装前端依赖
pnpm tauri dev        # 启动桌面应用（首次编译 Rust 较慢）
pnpm tauri build      # 打包发布
```

前置依赖：[Rust](https://rustup.rs/)、Node 18+、Xcode CLT（macOS）。

## 技术栈

- **Tauri 2** —— 桌面应用框架
- **Rust** —— 核心转换引擎（类型安全、高性能）
- **React + TypeScript + Vite** —— 前端界面

## License

MIT
