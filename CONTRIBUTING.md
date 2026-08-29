# 贡献指南

感谢你为 Internet Explorer 项目贡献代码、文档、测试和问题报告。提交贡献即表示你同意按本仓库的 [MIT License](LICENSE) 授权你的贡献。

## 开始之前

1. 阅读 [README.md](README.md)、[架构说明](docs/ARCHITECTURE.md) 与 [安全政策](SECURITY.md)。
2. 在修改前搜索现有 issue/讨论，避免重复实现。
3. 对影响导航、WebView、权限、存储或下载的工作，先写清楚预期行为与安全影响。

## 本地环境

```powershell
npm ci
npm run tauri dev
```

所需环境为 Windows、Node.js 20+、Rust stable、MSVC Build Tools 与 WebView2 Runtime。开发服务端口固定为 `8007`。

## 分支和提交

- 从最新 `main` 创建一个单一主题的分支，例如 `fix/navigation-sync` 或 `docs/contribution-guide`。
- 保持每个提交可构建、可理解。建议使用 `feat:`、`fix:`、`docs:`、`test:`、`refactor:` 或 `chore:` 前缀。
- 不要将依赖目录、构建目录、安装包、数据库、访问记录、密钥、Cookie、令牌或个人配置提交到 Git。
- 避免无关格式化和大范围重排；它会掩盖真正的行为改动。

## 质量门槛

提交 Pull Request 前运行：

```powershell
npm run build
cargo test
cargo check --manifest-path src-tauri/Cargo.toml
```

涉及原生页面、窗口、缩放或导航时，请在 Windows 上手动确认：

- 地址栏 URL 与 Bing 搜索均能打开。
- 前进、后退、刷新和新建/关闭标签没有破坏会话。
- 搜索结果与站内链接能够继续导航，`target="_blank"` 不会无声失败。
- 标题栏拖动、最小化、最大化、关闭正常。
- 缩放与收藏夹/历史的 SQLite 持久化正常。

## 代码约定

### TypeScript/React

- 保持严格类型；Tauri command 的类型放在 `src/bridge/tauri.ts`。
- 组件不直接实现数据库、文件系统或安全策略。
- 用户可见文案使用简体中文，并为图标按钮提供 `aria-label`。
- 出错时给出可理解的提示，不把 Rust 内部错误栈直接显示给用户。

### Rust

- 外部输入必须在 Rust 边界验证，即使前端已经验证过。
- 为状态机、URL 解析、持久化或安全规则的行为变化添加/更新测试。
- 不持有互斥锁再进入会再次获取同一锁的方法；会话保存和状态更新要避免锁重入。
- 数据库变更必须向后兼容，或提供明确迁移逻辑和回滚说明。

### 安全敏感代码

以下目录或行为需要在 PR 中单独说明威胁模型与测试方式：

- `src/security.rs`
- `src-tauri/capabilities/`
- WebView2 初始化脚本、窗口/导航处理
- 下载目标路径、外部协议、文件系统与系统进程

不要为了“让页面可用”而放宽应用主 WebView 的 capability，或向远程页面提供 Tauri API。

## Pull Request 说明模板

```markdown
## 变更内容

## 用户可见影响

## 安全/隐私影响

## 验证
- [ ] npm run build
- [ ] cargo test
- [ ] Windows 手工验证（如适用）

## 未解决事项
```

## 报告问题

请说明：Windows 版本、WebView2 Runtime 情况、应用版本、可复现步骤、预期结果与实际结果。请勿把真实历史、数据库、Cookie、访问令牌或包含个人数据的截图直接贴到公开 issue。
