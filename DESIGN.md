# IE 浏览器复刻设计文档

## 1. 文档目的

本文档定义一个使用 Rust、Tauri 和 React 实现的 Windows 桌面浏览器产品。目标是复刻 Internet Explorer 的核心交互与视觉语言，而不是复制微软的 Trident/IE 源码。

首版产品应具备：多标签浏览、地址栏导航、前进/后退/刷新、收藏夹、历史记录、下载管理、隐私清理、IE 风格菜单和基础键盘快捷键。

## 2. 关键结论与范围

### 2.1 浏览器内核策略

Tauri 的系统 WebView 不能直接提供 IE 的 Trident 内核。Windows 上的 Tauri 默认适合使用 WebView2（Chromium），因此本项目分为两层：

1. **浏览器外壳复刻**：完整复刻 IE 的窗口、工具栏、标签页、菜单、收藏夹和状态反馈。
2. **页面渲染层**：首版使用 WebView2/Chromium，保证现代网站可用；通过兼容性设置模拟 IE 的用户代理、文档模式提示和站点列表体验。

真正的 Trident 兼容不作为首版承诺。若后续必须运行旧版 ActiveX、VBScript 或 IE 专有文档模式，应单独设计“遗留站点适配器”，通过受控的系统 IE/COM 进程或企业兼容方案接入，不能让不安全的旧内核成为默认渲染器。

### 2.2 非目标

- 不复制 IE 商标、微软专有图标或受版权保护的源码、资源。
- 不默认支持 ActiveX、浏览器辅助对象、未经用户确认的系统级插件。
- 不绕过 HTTPS 证书错误、不静默安装下载内容、不将网页权限提升为 Tauri 原生权限。

## 3. 用户体验目标

视觉方向为“Windows 7 时代的 IE 经典桌面浏览器”：浅灰工具栏、蓝色选中态、细边框、紧凑密度、传统下拉菜单和清晰的系统状态反馈。实现上保持现代可访问性和高 DPI 适配。

核心交互：

- 标签页支持新建、关闭、恢复最近关闭、拖拽排序和固定。
- 地址栏同时承担 URL 输入、搜索和历史建议。
- 后退/前进按钮根据当前标签页历史栈启用或禁用。
- 收藏夹以侧边栏和菜单两种形式呈现。
- 下载、弹窗、证书错误和权限请求均以可识别的浏览器级 UI 呈现。
- 所有核心操作都有快捷键和可见的焦点状态。

## 4. 总体架构

```text
React UI
  ├─ App Shell / Toolbar / Tabs / Menus
  ├─ Browser State Store
  ├─ Webview Host Bridge
  └─ Tauri Event Listeners
          │ invoke / events
Tauri Rust Core
  ├─ Window & Webview Manager
  ├─ Navigation / Tab Lifecycle
  ├─ History / Favorites / Downloads Service
  ├─ Permission & Security Policy
  ├─ Settings Service
  └─ SQLite Persistence
          │
OS / WebView2 / Filesystem / Network
```

### 4.1 React 层

建议采用 TypeScript、React、Vite 和 Zustand（或同等轻量状态库）。React 只负责浏览器壳 UI、状态展示和用户意图，不直接访问文件系统、网络或系统 API。

目录建议：

```text
src/
  app/                 应用装配、路由和全局 Provider
  components/          Toolbar、Tabs、Menu、Sidebar 等
  features/browser/    标签页、导航、地址栏、页面容器
  features/history/    历史记录界面
  features/favorites/  收藏夹界面
  features/downloads/  下载界面
  stores/              UI 状态与浏览器状态
  bridge/              Tauri invoke/event 类型封装
  styles/              主题、尺寸、Windows 经典风格令牌
  types/               前后端共享数据类型
```

### 4.2 Rust/Tauri 层

Rust 是唯一的受信任后端边界，负责：

- 创建主窗口和标签页对应的 Webview。
- 管理导航命令、页面生命周期、标题和加载状态。
- 持久化收藏夹、历史、下载记录和设置。
- 处理下载路径、清理浏览数据和权限决策。
- 对外只暴露最小化、参数可验证的 Tauri command。

建议模块：

```text
src-tauri/src/
  main.rs
  app_state.rs
  commands/
    tabs.rs
    navigation.rs
    favorites.rs
    history.rs
    downloads.rs
    settings.rs
  webview/
    manager.rs
    events.rs
    policies.rs
  storage/
    db.rs
    migrations.rs
  models.rs
  errors.rs
```

## 5. 标签页与窗口模型

首版使用一个 Tauri 主窗口，页面区域按标签页创建和销毁 Webview。标签页不应使用 React iframe 作为最终方案，因为 iframe 会受到跨域、焦点、下载和浏览器级导航限制。

标签页模型：

```text
Tab {
  id: string
  webview_label: string
  url: string
  title: string
  favicon: optional string
  loading: boolean
  can_go_back: boolean
  can_go_forward: boolean
  muted: boolean
  pinned: boolean
  created_at: timestamp
}
```

Rust 保存真实标签页生命周期；React 保存选中标签、菜单展开、侧边栏显隐等瞬时 UI 状态。标签切换时只改变可见 Webview，不重复创建页面。

若 Tauri 版本或平台能力无法在同一窗口内稳定动态管理多个 Webview，应退回“一个标签一个 Tauri 子窗口”的兼容实现，但该方案不是首选，因为窗口切换体验更差。

## 6. 前后端通信契约

所有 command 使用结构化参数和结构化错误，不接受任意 shell 命令或任意文件路径。

推荐 command：

```text
create_tab(url?) -> Tab
close_tab(tab_id) -> void
activate_tab(tab_id) -> void
navigate(tab_id, target) -> void
go_back(tab_id) -> void
go_forward(tab_id) -> void
reload(tab_id, force?) -> void
stop_loading(tab_id) -> void
get_history(query?) -> HistoryEntry[]
save_favorite(input) -> Favorite
remove_favorite(id) -> void
list_downloads() -> Download[]
clear_browsing_data(scope) -> void
update_settings(input) -> Settings
```

推荐事件：

```text
tab://updated       标签标题、URL、favicon、加载状态变化
tab://closed        标签关闭
navigation://state  前进/后退能力变化
download://changed  下载状态和进度变化
permission://asked  页面请求权限
browser://error     可恢复或不可恢复的浏览器级错误
```

事件 payload 必须包含 `tab_id`，避免多标签并发时状态串线。前端 bridge 层统一处理序列化、超时和错误映射。

## 7. 持久化设计

核心层已采用 SQLite，数据库文件为应用数据目录下的 `browser.sqlite3`。启动时执行幂等 schema 初始化，并通过 `schema_version` 表为后续迁移预留版本管理。

正式表结构：

- `favorites(id, parent_id, title, url, position, created_at, updated_at)`
- `history(id, url, title, visited_at, visit_count)`
- `downloads(id, url, filename, path, state, bytes_total, bytes_received, created_at)`
- `settings(id, homepage, search_engine, download_dir, restore_session, zoom)`
- `sessions(id, tabs_json, active_tab_id)`

启动时恢复上次会话，但应提供“以空白页启动”和“恢复上次会话”设置。历史记录、下载记录和收藏夹的导入导出使用明确的 JSON/HTML 格式，并在导入前校验大小和字段。

## 8. 安全设计

- 开启严格 CSP；React UI 与网页内容使用不同的 Webview 上下文和权限范围。
- Tauri capability 只授予必要窗口和 command 权限，默认拒绝文件、shell、进程和系统托盘等高风险能力。
- 网页不能调用内部 command；网页消息必须经过来源、标签页 ID 和 schema 校验。
- 下载默认进入用户下载目录，文件名规范化，禁止路径穿越；执行文件下载后不自动运行。
- 权限请求默认拒绝或逐站点询问，保存决策时使用 origin 而不是完整 URL。
- 禁止把 cookies、历史和密码写入 React localStorage；密码管理不属于首版范围。
- 外部链接、`mailto:`、`tel:` 等协议经过白名单和用户确认。
- 生产构建启用代码签名、更新包签名校验和崩溃日志脱敏。

## 9. IE 风格功能映射

| IE 体验 | 本项目实现 |
| --- | --- |
| 地址栏 | URL 解析 + 搜索引擎设置 + 历史建议 |
| 收藏夹 | SQLite 树形数据 + 菜单/侧边栏 |
| Internet 选项 | 设置页，首版覆盖启动页、搜索引擎、下载目录、隐私清理 |
| InPrivate 浏览 | 临时会话，关闭后不持久化历史与 cookies；需明确说明 WebView 限制 |
| 兼容性视图 | 站点规则和 UA/渲染策略提示，不承诺等同 IE 文档模式 |
| SmartScreen 类提示 | 下载/危险 URL 的风险提示接口，首版可先做本地规则和可插拔服务 |
| 状态栏 | 加载状态、缩放、锁图标、证书和安全提示 |
| 页面缩放 | WebView 页面级缩放，持久化到站点或全局设置 |

## 10. 状态与错误处理

浏览器状态分为 `idle`、`loading`、`loaded`、`failed`、`blocked`。导航使用请求序列号，旧页面的异步事件不能覆盖新导航状态。

错误页面至少区分：无网络、DNS 失败、TLS/证书错误、页面崩溃、下载被阻止和用户取消。错误页必须提供重试、复制 URL 和返回上一页操作，不能把底层 Rust 错误堆栈直接显示给用户。

## 11. 测试策略

- Rust 单元测试：URL 解析、路径规范化、收藏夹树操作、历史去重、下载状态机、权限策略。
- React 测试：地址栏提交、标签增删切换、菜单键盘操作、加载状态渲染。
- 集成测试：打开多个标签、快速连续导航、关闭正在加载的标签、恢复会话、下载取消与重试。
- Windows 手工验收：高 DPI、浅色/深色系统主题、多显示器、触摸板、键盘无障碍、代理和离线环境。
- 安全验收：恶意文件名、伪造网页消息、跨标签事件串线、越权 command、危险协议和证书错误。

## 12. 开发里程碑

### M0：技术验证

确认目标 Windows 版本、Tauri 版本、动态 Webview 生命周期、多标签焦点切换、下载拦截和页面级缩放能力。产出一个能打开三个标签并正确切换的垂直切片。

### M1：浏览器壳

完成主窗口、IE 风格工具栏、地址栏、标签页、导航按钮、加载状态和基础快捷键。

### M2：数据功能

接入 SQLite，完成收藏夹、历史、会话恢复、设置页和隐私清理。

### M3：下载与安全

完成下载面板、权限提示、危险协议拦截、错误页、日志脱敏和 Windows 安装包。

### M4：兼容性与发布

完成站点规则、代理/证书场景、性能优化、自动化测试、签名和升级机制。此阶段再评估是否值得引入遗留 Trident 适配器。

## 13. 首版验收标准

1. Windows 10/11 上可安装、启动、卸载，主窗口在 100% 至 200% 缩放下布局不溢出。
2. 可同时打开至少 10 个标签，切换、关闭和恢复最近关闭标签正确。
3. 地址栏可识别 URL 和搜索词；前进、后退、刷新、停止加载状态正确。
4. 收藏夹、历史和设置重启后可恢复；隐私清理结果可验证。
5. 下载可显示进度、暂停/取消状态和最终路径，不能越权写入任意位置。
6. 网页无法直接调用 Tauri 高权限 API，恶意输入不会导致路径穿越或命令执行。
7. 现代网站可正常打开；明确标注“IE 视觉与交互复刻”不等于 Trident 内核兼容。

## 14. 待决策项

- 最低支持 Windows 版本：建议先定为 Windows 10 1903+，最终以 WebView2 运行时策略确认。
- 是否允许联网下载 WebView2 Runtime，还是随安装包提供离线安装方案。
- 是否需要企业代理、证书策略和组策略配置。
- 是否需要原生菜单栏、系统托盘、默认浏览器注册和协议关联。
- 是否接受现代 WebView2 作为首版页面内核；若不接受，需要先验证遗留 IE/COM 方案的部署、稳定性和安全成本。

## 15. 推荐初始技术栈

- Rust + Tauri 2.x（以项目初始化时的稳定版本为准）
- React + TypeScript + Vite
- Zustand 或等价轻量状态管理
- SQLite（Rust 侧管理迁移）
- WebView2（Windows 页面渲染）
- Vitest/React Testing Library + Rust 原生测试

第一步应实现 M0 垂直切片，并把“多 Webview 在单窗口中的创建、销毁、切换和事件隔离”作为技术闸门；该部分验证通过后再扩展收藏夹、历史和视觉细节。
