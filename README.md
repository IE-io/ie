# Internet Explorer

> 一个向经典 IE 浏览器布局与交互致敬的现代 Windows 桌面浏览器外壳。

Internet Explorer（本项目）使用 Rust、Tauri、React 与 SQLite 构建。它复刻的是经典 IE 的窗口、标签页、工具栏、收藏夹和“Internet 选项”式体验；网页则由 Windows WebView2 渲染，因此能够访问现代网站。

本项目与 Microsoft、Internet Explorer 商标及其旧版 Trident 内核均无隶属、赞助或授权关系。请勿将本项目用于暗示微软官方出品，也不要把它当作运行 ActiveX、VBScript 或企业 IE 文档模式的替代品。

## 功能一览

当前版本已经提供：

- 自定义无系统边框标题栏，含最小化、最大化、关闭和窗口拖动。
- IE 风格的标签栏、地址栏、前进、后退、刷新、收藏夹栏、状态栏及侧边栏。
- 地址栏 URL/关键词识别；默认搜索引擎为 Bing 国际版。
- 原生 WebView2 页面视图，可打开 `http` 与 `https` 网站。
- 单标签浏览策略：站点发起的 `target="_blank"`、`window.open` 与带目标窗口的表单会继续在当前标签中打开，不会被无声丢弃。
- SQLite 持久化：会话、标签导航栈、收藏夹、历史记录、设置和下载记录模型。
- 设置页：主页、搜索地址、下载目录、恢复会话及全局缩放比例。
- 收藏夹的添加、删除、侧边栏浏览与收藏夹栏快捷访问；历史记录浏览与清除。
- Rust 核心层的 URL 协议校验、下载文件名净化和路径穿越防护。

尚未作为完整用户功能发布的项目会明确保留在路线图中，例如实际下载任务执行/进度 UI、导入导出、隐私会话、站点权限界面、标签固定和拖拽排序。底层存在下载数据模型不代表浏览器已经具备完整下载器。

## 技术架构

```text
React 19 + TypeScript + Vite
  └─ IE 风格窗口、工具栏、标签、设置与侧边栏
                 │ Tauri invoke
Rust BrowserCore ─┼─ 标签/导航状态机、收藏夹、历史、设置
                 └─ SQLite（会话与用户数据）
                 │
Tauri 2 + WebView2
  └─ 独立的原生子 WebView 渲染远程页面
```

React 只处理浏览器外壳和用户意图；Rust 是持久化与输入校验边界。远程网页放在独立的 WebView 中，不能直接获得应用的 Tauri command 权限。详见 [架构说明](docs/ARCHITECTURE.md)。

## 环境要求

- Windows 10/11（x64）。
- Microsoft Edge WebView2 Runtime（多数 Windows 11 设备已经包含）。
- Node.js 20 或更高版本，以及 npm。
- Rust stable 工具链；Windows 上建议安装 MSVC C++ Build Tools。

项目目前针对 Windows/WebView2 开发和测试。其他桌面平台没有被作为已支持目标发布。

## 快速开始

```powershell
git clone git@github.com:IE-io/ie.git
Set-Location ie
npm ci
npm run tauri dev
```

`npm run tauri dev` 会先启动固定在 `8007` 端口的 Vite 开发服务器，再启动 Tauri 窗口。若端口已被占用，Vite 会明确失败；请先释放该端口，不要让两个开发服务器同时使用它。

只预览 React 外壳时，可运行：

```powershell
npm run dev
```

浏览器预览模式不调用 SQLite 或原生 WebView，仅用于检查界面布局和非原生交互。

## 构建、测试与安装包

```powershell
# 前端类型检查与生产构建
npm run build

# Rust 核心测试
cargo test

# 检查桌面入口
cargo check --manifest-path src-tauri/Cargo.toml

# 生成 Windows NSIS 安装包
npm run tauri build -- --bundles nsis
```

生成的安装程序位于：

```text
src-tauri/target/release/bundle/nsis/Internet Explorer_0.1.0_x64-setup.exe
```

生产版 Rust 入口使用 Windows GUI 子系统，因此不会在启动应用时额外弹出终端窗口。

## 数据与隐私

应用数据写入系统本地数据目录下的 `IE Browser` 文件夹。在典型 Windows 环境中，数据库路径为：

```text
%LOCALAPPDATA%\IE Browser\browser.sqlite3
```

该 SQLite 数据库保存收藏夹、历史、设置、会话和下载记录。删除数据库会清空这些本地数据；请在操作前自行备份。项目当前没有内置遥测或云同步服务，但你访问的网站仍会按照其自身隐私政策处理网络请求、Cookie 和脚本。

## 安全边界

- 地址栏只接受 `http`、`https` 和内部 `about:blank`；`javascript:`、`data:`、`file:`、`vbscript:`、`shell:` 等危险外部协议会被核心层拒绝。
- 下载路径使用文件名净化和目录边界检查，禁止路径穿越。
- Tauri capability 只向浏览器外壳 WebView 授予创建、关闭、定位、缩放浏览子视图和窗口控制所需权限。
- 远程页面通过独立原生 WebView 承载，不应被视作受信任内容。

更多披露方式和安全限制见 [SECURITY.md](SECURITY.md)。

## 项目结构

```text
src/                    React 浏览器外壳与 Tauri 前端桥接
src-tauri/              Windows/Tauri 入口、能力清单和打包配置
src/lib.rs              BrowserCore：内存状态与 SQLite 生命周期
src/commands.rs         可测试的核心命令和 Tauri command 适配层
src/model.rs            标签、历史、设置及 URL 规范化模型
src/storage.rs          SQLite schema 与读写实现
src/security.rs         协议与下载路径校验
tests/core.rs           核心行为测试
docs/                   架构、贡献与安全文档
references/ie-ui/       仅用于设计研究的界面参考和来源说明
```

## 开发约定

- 提交前至少运行 `npm run build` 和 `cargo test`。
- 不要把 `node_modules`、`dist`、`target`、安装产物、真实浏览器数据库或个人访问记录提交到仓库。
- 对页面渲染、导航、权限或下载的更改必须说明安全影响。
- 所有外部输入（URL、文件名、标签 ID 和设置）都应在 Rust 边界再次校验。

详细流程见 [CONTRIBUTING.md](CONTRIBUTING.md)。项目的产品取舍与路线图记录在 [DESIGN.md](DESIGN.md)。

## 许可证

本项目使用 [MIT License](LICENSE)，版权所有者为 **ie-io 团队**。

## 致谢与商标说明

本项目的视觉研究参考来自公开可访问的 IE 界面资料；来源记录在 `references/ie-ui/SOURCES.md`。其中材料不自动转为本项目资产或授权。Internet Explorer、Microsoft 和相关标识可能是其各自权利人的商标；本项目不主张其权利。
