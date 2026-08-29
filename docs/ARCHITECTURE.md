# 架构说明

## 目标与边界

Internet Explorer 是一个“浏览器外壳 + 现代系统 WebView”的桌面应用，而不是旧版 IE 的二进制兼容实现。页面渲染依赖 Windows WebView2；Rust、Tauri 和 React 分别承担信任边界、桌面宿主和界面职责。

```text
┌──────────────────────────────────────────────────────────────┐
│ React shell（主 WebView：受 Tauri capability 约束）           │
│ 标题栏 / 地址栏 / 标签页 / 收藏夹 / 历史 / 设置               │
└─────────────────────────┬────────────────────────────────────┘
                          │ invoke
┌─────────────────────────▼────────────────────────────────────┐
│ Rust BrowserCore                                               │
│ URL 标准化 / 标签状态机 / 会话 / 收藏夹 / 历史 / 设置 / SQLite │
└─────────────────────────┬────────────────────────────────────┘
                          │ 原生窗口与 WebView 管理
┌─────────────────────────▼────────────────────────────────────┐
│ Tauri + WebView2                                               │
│ main（应用壳）          browser-page（远程网页子视图）         │
└──────────────────────────────────────────────────────────────┘
```

## 组件职责

### React 外壳

`src/App.tsx` 维护 UI 瞬时状态，例如打开的侧边栏、设置对话框、地址栏草稿和提示信息。`src/bridge/tauri.ts` 是唯一的前端原生命令入口，集中声明前后端数据类型与 `invoke` 调用。

开发服务器场景下，应用会降级为纯前端预览：标签时间线、收藏夹和设置仅存在内存中。这不是数据丢失故障，而是为了让 UI 可以独立预览；真实持久化只在 Tauri 桌面运行时启用。

### Rust BrowserCore

`BrowserCore` 位于 `src/lib.rs`，负责加载、修改和保存浏览器状态。其核心不依赖 UI，因此可通过 `tests/core.rs` 测试。

- `src/model.rs`：标签历史栈、数据模型、搜索 URL 生成与协议限制。
- `src/commands.rs`：标签创建/关闭/激活、导航、收藏夹、历史、设置与下载记录命令。
- `src/storage.rs`：`browser.sqlite3` 的 schema 初始化与序列化读写。
- `src/security.rs`：外部协议拒绝和安全下载路径生成。

### Tauri 入口与原生页面

`src-tauri/src/main.rs` 创建 BrowserCore、注册 command，并为发布版启用 Windows GUI 子系统。远程页面使用标签为 `browser-page` 的原生子 WebView；React 负责根据内容区域大小更新该子视图的位置与尺寸。

Windows 上，原生层通过 WebView2 的“文档创建前脚本”机制注入单视图导航策略：网页请求新窗口时，普通链接和表单导航会留在当前浏览标签。为已显示页面也会即时执行相同策略，避免首次打开搜索结果页时出现不可点击的跳转。

## 导航流程

1. 用户在地址栏提交文本。
2. React 调用 `navigate(tab_id, target)`。
3. Rust 去除空白并判断输入：域名、IP、`localhost` 或带端口的值被视作地址；其他输入交给当前搜索引擎编码。
4. Rust 只接受 `http` 与 `https`，随后更新当前标签的 URL、标题占位、导航栈和加载状态，并保存会话。
5. React 的状态更新触发 `BrowserFrame` 重新装载原生页面视图。
6. 页面加载完成后，界面调用 `finish_navigation`，将记录写入历史数据库。

当前页面在站内自行导航时，WebView2 会维护其真实文档状态。浏览器外壳的地址栏/历史状态仅以由外壳发起的导航为准；这是当前实现的已知限制，完整的原生导航事件同步属于后续工作。

## SQLite 数据

`Storage` 会在应用本地数据目录创建 `browser.sqlite3` 并以幂等方式创建表：

| 表 | 作用 |
| --- | --- |
| `favorites` | 收藏夹 ID、标题、URL、父节点与顺序 |
| `history` | URL、标题、最近访问时间与访问计数 |
| `downloads` | 下载任务的元数据和状态记录 |
| `settings` | 主页、搜索引擎、下载目录、会话恢复和缩放 |
| `sessions` | 标签 JSON 与当前活动标签 |

SQLite 的 schema 由运行时初始化；对 schema 的兼容性变更必须附带迁移方案和测试，不能通过删除用户数据库来“升级”。

## 权限模型

能力定义于 `src-tauri/capabilities/default.json`。主 WebView 只能执行窗口控制和浏览子 WebView 必需的基础操作。不要把 shell、文件系统、进程启动或任意网络能力添加到默认 capability；若确有需求，应以最小 scope 单独声明并写入安全评审。

远程网页不是应用主 WebView。不要向它暴露 Tauri API，也不要基于网页传来的未验证字符串调用原生命令。

## 依赖和平台说明

- React/Vite 负责 UI 构建。
- Tauri 2 负责窗口、命令、权限及应用打包。
- WebView2 负责 Windows 网页呈现。
- `rusqlite` 使用 bundled SQLite，避免依赖用户系统上是否预装 SQLite。
- `webview2-com` 用于 Windows 下的原生文档创建导航策略。

新增依赖前应考虑二进制体积、许可证、Windows 兼容性和供应链风险。
