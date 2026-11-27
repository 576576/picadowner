# picadowner（原 picacomic-downloader）：Tauri → Rust + GPUI 迁移规划（含暗黑模式）

- 文档状态：规划稿 v1
- 编写日期：2026-11-27
- 适用分支：`main` / `develop`（最后提交 `77c8b62`，2026-01-05，版本 0.8.0）
- 本文是后续 Agent 的执行入口；每个阶段都给出了「改动范围 / 退出标准」，未达标不要进入下一阶段。

---

## 1. 背景与目标

### 1.1 现状盘点

| 层 | 现状 | 关键文件 |
|---|---|---|
| 桌面壳 | Tauri 2 + Wry/WebView | `src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json` |
| Rust 核心 | 独立的下载/API 逻辑，但通过 `AppHandle`、`tauri::command`、`tauri_specta::Event` 与壳深度耦合 | `src-tauri/src/commands.rs`（26 个 command）、`events.rs`（8 类事件）、`download_manager.rs`、`pica_client.rs`、`config.rs`、`export.rs` |
| 前端 | Vue 3 + Pinia + Naive UI + UnoCSS + TS，5 个页签 + 4 个对话框 | `src/AppContent.vue`、`src/panes/`、`src/dialogs/`、`src/store.ts`、`src/bindings.ts` |
| 类型桥 | `tauri-specta` / `specta` 在 debug 构建时生成 `src/bindings.ts` | `src-tauri/src/lib.rs`、`src/bindings.ts` |
| 构建链 | Node + pnpm + Vite + Tauri CLI，三条命令才能出包 | `package.json`、`pnpm-lock.yaml`、`vite.config.ts`、README |

核心业务资产（必须完整保留）：PicACG 签名请求、代理模式、登录/搜索/收藏/排行、章节图片并发下载、暂停/恢复/取消、目录格式模板、CBZ/PDF 导出、元数据扫描与去重、文件日志。

### 1.2 目标

1. 去掉 WebView 与 Node 工具链，UI 改为纯 Rust + GPUI 原生渲染，构建只需 Cargo。
2. 新增暗黑模式：**跟随系统 / 强制浅色 / 强制深色**三档，配置持久化，重启保持，切换即时生效。
3. 保持磁盘数据兼容：`config.json`、`元数据.json`、`章节元数据.json`、已下载目录结构不改格式。
4. 保持功能对等：现有 5 个页签、4 个对话框、下载列表/进度/日志、导出能力全部迁移。
5. 让核心逻辑与 UI 解耦，核心可在无窗口环境下测试。
6. 双 crate 结构：`picadowner-core`（纯业务）+ `picadowner-app`（GPUI UI）；crate 名称一律使用 **picadowner** 全称，不缩写为 pica。
7. token 顺带接入系统密钥链（Windows Credential Manager / macOS Keychain / Linux Secret Service），并兼容读取旧 `config.json` 中的明文 token。

### 1.3 非目标

- 不重写下载调度算法、签名算法、图片格式转换逻辑。
- 不改 API 请求头、签名常量、元数据 JSON 字段名（仍为 camelCase）。
- 不做 Web / 移动端；Windows 为首要目标平台，macOS/Linux 保持可构建。

---

## 2. 技术选型（已核实，2026-11-27）

### 2.1 结论

**采用 `gpui-kit` 0.11.0（内含 GPUI Component 0.11.0）作为唯一 UI 依赖，不直接依赖 crates.io 的裸 `gpui` 0.2.2。**

依据：

- crates.io 上 `gpui` 最新为 **0.2.2**（版本发布于 2025-10-22，crate 页面 2026-10-30 有更新），官方说明仍在积极开发、API 未稳定；裸 GPUI 只提供元素/布局原语，Tabs、Input、Dialog、Checkbox、Progress、List、VirtualList、Image、Scrollable 等都要自己造。
- `gpui-kit` 最新 **0.11.0**（2026-11-23 更新），是 Longbridge 生产使用的组件栈，提供 75+ 组件、`application()/init()/open_window()` 启动入口、内置主题系统、无障碍与无头 UI 测试；默认固定配套的 GPUI 快照（`gpui-pre` 0.3.14），避免 GPUI 与组件库版本错配。
- 已确认组件清单覆盖本项目需要：`Tabs`、`List` / `VirtualList`、`Input`、`Dialog`、`Checkbox`、`Progress`、`Image`、`Scrollable`、`Notification`、`Select`、`Icon`。
- 不选 `rgpui` 等衍生分支：虽然系统能力更多，但 macOS 未真机验证、生态与文档更窄，与本项目的跨平台目标不匹配。
- 所有版本必须写入 `Cargo.lock` 并随仓库提交；不要在代码里混用上游 `gpui` 与 Kit 的 re-export 类型。

参考：
- https://crates.io/crates/gpui
- https://crates.io/crates/gpui-kit
- https://gpui-kit.com/docs/getting-started
- https://gpui-kit.com/docs/installation
- https://gpui-kit.com/component

### 2.2 环境前提（写进 README 与 CI）

- Rust **1.92+**（Kit 当前锁定的 Linux 依赖要求）。
- Windows 10+：MSVC 工具链、VS2022 C++ 桌面开发负载、Windows SDK、CMake 在 `PATH`。
- macOS 15+：Xcode Command Line Tools（Kit 默认已开 `font-kit`，无需额外 feature）。
- Linux：Ubuntu 24.04 需 `clang libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libvulkan1` 等，且必须运行在有 Vulkan 驱动的图形会话中。
- Debug 下 GPU 相关依赖未优化、运行偏慢；在根 `Cargo.toml` 里给 `gpui-pre`、`gpui-component`、`gpui-kit`、`taffy`、`rustybuzz` 等设置 `[profile.dev.package] opt-level = 3`，只优化依赖、不牺牲应用代码的调试体验。

### 2.3 暗黑模式方案

已核实的 API 事实（gpui-component 0.11.0）：

- `ThemeMode` **只有 `Light` / `Dark` 两个变体**，组件库不提供 `System`。
- `Theme::change(mode, None, cx)` 切换模式；`Theme::global` / `Theme::global_mut` / `Theme::update` 读写全局主题。
- `Theme::sync_system_appearance(window, cx)` 可把主题同步到系统外观；`window.observe_window_appearance(...)` 可监听系统外观变化。
- `cx.theme()`（需 `use gpui_kit::component::ActiveTheme as _`）取语义色，如 `cx.theme().background`、`cx.theme().foreground`、`cx.theme().primary`。
- 直接改 `Theme::global_mut` 必须手动 `Theme::sync_base(cx)`；优先用 `Theme::update` / `Theme::change`，它们会自动同步 tokens、base 层和所有窗口。

实施约定：

1. 应用层自定义 `ThemePref { System, Light, Dark }`，序列化为字符串存进 `Config.themeMode`（默认 `System`）。旧 `config.json` 无此字段，`Config::merge_config` 已有补默认值逻辑，天然兼容。
2. `System` 档：启动时调用 `Theme::sync_system_appearance(Some(window), cx)`，并注册 `observe_window_appearance` 订阅，系统切换深浅色时实时跟随；`Light` / `Dark` 档调用 `Theme::change(ThemeMode::Light|Dark, None, cx)`。
3. 禁止硬编码颜色值（含 Naive UI 迁移过来的 `rgb(239,239,245)` 之类边框色）；所有背景、前景、边框、进度条、日志级别色均从 `cx.theme()` 语义 token 取，暗色模式才能整体一致。
4. 图片/封面本身不变色，但其占位骨架边框、卡片的 hover/selected 态必须走主题 token。
5. 切换入口：配置对话框中的三选一（RadioGroup），与 `token` 等配置一样走 `save_config` 路径即时持久化。

---

## 3. 架构映射

### 3.1 目标结构

建议从一开始就分成两个 crate（core 不依赖 GPUI，可无窗口测试）：

```text
Cargo.toml                  # workspace：picadowner-core + picadowner-app
crates/
  picadowner-core/                # 纯 Rust 业务层（tokio / reqwest / serde / tracing）
    src/config.rs           # 由旧 config.rs 去 AppHandle 化
    src/pica_client.rs      # 由旧 pica_client.rs 去 AppHandle 化
    src/download_manager.rs # 保留并发/状态机，事件改为 channel
    src/export.rs           # 保留 CBZ/PDF
    src/events.rs           # 改为普通 serde 事件枚举 + mpsc 推送
    src/types/ responses/   # 去掉 specta::Type derive，保留 serde camelCase
    src/logger.rs  utils.rs extensions.rs
  picadowner-app/                 # GPUI UI 层（gpui-kit）
    src/main.rs             # application().run → init → open_window
    src/state.rs            # Entity<AppState>：替代 Pinia store
    src/theme.rs            # ThemePref、系统外观监听、持久化
    src/views/              # 5 个页签 + 下载列表 + 根布局
    src/dialogs/            # 登录 / 配置 / 关于 / 日志
    src/bridge.rs           # core channel → GPUI 前台实体更新
```

> 若希望更小改动量，也可先做单 crate + `core/` / `ui/` 模块边界；但必须保证 `core/` 内不出现 `gpui_kit` / `Window` / `Context` 类型，否则第 4 阶段的 UI 测试无法隔离。

### 3.2 逐文件迁移表

| 旧文件 | 处理 | 迁移要点 |
|---|---|---|
| `commands.rs` | 拆分重写 | 去掉 `#[tauri::command]` / `#[specta::specta]`；函数变成 core 的普通 async 方法；UI 侧通过 `AppState` 方法调用；`show_path_in_file_manager` 用 `opener` crate，目录选择用 `rfd` crate 替代 `tauri-plugin-dialog` |
| `events.rs` | 改造 | 保留 8 类事件的 serde 结构；去掉 `tauri_specta::Event` 和 `.emit(&app)`，改为 `tokio::sync::mpsc::UnboundedSender<CoreEvent>`；由 `bridge.rs` 在前台 `entity.update(...)` 里分发 |
| `lib.rs` | 删除 | `collect_commands!` / `collect_events!` / `generate_context!` 全部移除；不再生成 `bindings.ts` |
| `config.rs` | 改造 | `Config::new(app)` → `ConfigStore::load(path)`；路径用 `dirs::data_dir()` 对齐旧 Tauri app_data_dir；`save(&AppHandle)` → `save(&self, path)`；新增 `themeMode`；保留 `merge_config` 兼容逻辑 |
| `pica_client.rs` | 改造 | 保留签名、重试、代理；`tauri::http::StatusCode` → `reqwest::StatusCode`；配置从 `Arc<RwLock<Config>>` 或 `ConfigStore` 取，不再持有 `AppHandle` |
| `download_manager.rs` | 改造 | 保留 `Semaphore` / `watch` / `JoinSet` / `rayon` 状态机；`tauri::async_runtime::spawn` → `tokio::spawn`；事件发射换成 mpsc；保留目录模板、临时目录、元数据写入逻辑原样 |
| `export.rs` | 改造 | 纯文件逻辑基本不动；替换进度事件发射与路径获取方式 |
| `logger.rs` | 改造 | `tracing` 保留；`LogEvent` 经 channel 转发到 UI 日志对话框；文件日志开关仍走 `reload_file_logger` |
| `types/**`、`responses/**` | 改造 | 删除 `specta::Type` derive；保留 `#[serde(rename_all = "camelCase")]` 与 `skip_serializing_if`，确保旧元数据可读 |
| `extensions.rs` | 拆分 | `AppHandleExt` 删除；`AnyhowErrorToStringChain`、`PathIsImg`、`WalkDirEntryExt`（含 v0.6 元数据兼容重命名逻辑）原样保留到 core |
| `tauri.conf.json`、`capabilities/`、`build.rs` | 删除 | 不再需要 |
| `src/**`（Vue/TS 全部）、`package.json`、`pnpm-lock.yaml`、`vite.config.ts`、`uno.config.ts`、`eslint.config.js`、`*.d.ts`、`index.html` | 删除 | 全部由 `crates/picadowner-app/src/**` 替代 |
| `src-tauri/icons/**` | 保留并迁移 | 打包器改造时复用，尤其 `icon.ico` / `icon.icns` / `icon.png` |
| `README.md` | 重写构建段 | 从「Node+pnpm+Tauri 三条命令」改为 Cargo 命令与环境前提；保留免责声明与下载来源警告 |

### 3.3 UI 组件映射

| Vue / Naive UI | GPUI Kit 组件 | 备注 |
|---|---|---|
| `AppContent.vue` 根布局 | 自定义 `RootView`：顶部 token/登录条 + 左侧 Tabs + 右侧下载列表 | 外层用 Kit 的 `Root` 承载 Dialog / Notification 层 |
| `n-tabs`（search/favorite/rank/downloaded/chapter） | `Tabs` / `TabBar` + 各 feature View | 页签状态放进 `AppState`，切换只做显示/隐藏，避免重查网络 |
| `n-input`、`n-input-number`、`n-select`、`n-checkbox`、`n-switch` | `Input`、`NumberInput`、`Select`、`Checkbox`、`Switch` | 带状态的控件用 `Entity<InputState>`，不要在 `render` 里重建 |
| `n-dialog` / 登录、配置、关于、日志 | `Dialog` + `window.open_dialog(...)` | 配置页用 `Form` / `Field` 组织 |
| `n-progress`、下载进度列表 | `Progress` + `List` / `VirtualList` | 收藏/库存量大时用 VirtualList；下载任务表保持 `HashMap` 键为 chapter_id |
| `n-notification` / `useMessage` | `Notification` | 对应「保存配置成功」「日志超过 50MB」等提示 |
| `@phosphor-icons/vue` | Kit 内置 Lucide `IconName` / `Icon` | 注意用 `gpui_component::IconName`，与注册的 assets 保持一致 |
| 网络封面 / 头像 / 章节图片 | `Image` 组件 + 本地缓存 | 图片解码放后台线程，避免阻塞 UI；加载失败用主题色占位 |
| Pinia `useStore` | `Entity<AppState>` + 少量全局 Entity | 核心事件经 `bridge.rs` 更新实体后调用 `cx.notify()` |

---

## 4. 阶段计划与退出标准

### P0 — 脚手架与可行性尖刺（先做，不可跳过）

- 建 workspace（`picadowner-core` / `picadowner-app`），锁定 `gpui-kit = 0.11.0`，提交 `Cargo.lock`。
- 写一个最小窗口：Kit `application().run` → `init(cx)` → `open_window`，放一个 `Tabs` + `Button` 切换三档主题，验证跟随系统。
- 验证 Windows MSVC + CMake 工具链能编译出 exe，能正常渲染中文文本（字体回退）。
- 验证 `rfd` 目录选择、`opener` 在文件管理器中显示、网络图片加载这三项能力。

**退出标准**：`cargo run -p picadowner-app` 出窗口，三档主题肉眼可辨且切换即时；三项平台能力均跑通；若任一失败，先解决或调整选型，再进入 P1。

### P1 — core 去 Tauri 化（保留全部业务语义）

- 按 3.2 表改造 `picadowner-core`：删除 tauri / specta / tauri-plugin-* 依赖，`AppHandle` 全部替换为显式依赖注入。
- `ConfigStore` 路径对齐旧 Tauri app_data_dir，确认 Windows/macOS/Linux 三平台路径；新增 `themeMode: System` 默认值。
- `DownloadManager` 完成事件通道改造；加一个 headless 集成测试：登录（可用 token 注入）、搜索、下载一个章节、扫描已下载漫画、导出 CBZ。
- 用旧版本的 `config.json` 和 `元数据.json` 样本跑兼容性测试。

**退出标准**：`cargo test -p picadowner-core` 全绿；无 GPUI/Tauri 依赖；headless 流程能下载一章并在磁盘上产生与旧版同结构的元数据；旧配置文件缺 `themeMode` 时自动补默认值。

### P2 — UI 骨架与主题系统

- 搭 `RootView`、顶部条、五个页签容器、右侧下载列表容器、四个对话框入口。
- 实现 `theme.rs`：`ThemePref` 持久化 + `Theme::sync_system_appearance` + `observe_window_appearance` + `Theme::change`；所有页面颜色取自 `cx.theme()`。
- 建立 `AppState` 与 `bridge.rs`：core 事件能在前台实体里更新 UI 状态。

**退出标准**：三档主题切换与重启持久化都正确；系统深浅色变化时 `System` 档实时跟随；用无头 UI 测试验证主题切换不改变状态数据。

### P3 — 页面与对话框迁移

- 逐页迁移：搜索 → 收藏 → 排行 → 章节详情 → 本地库存 → 下载列表。
- 迁移登录、配置、关于、日志四个对话框；补齐通知提示、错误链展示、封面/头像加载。
- 保留交互细节：章节多选、一键下载漫画、下载整个收藏夹、更新库存、导出 CBZ/PDF、打开下载目录；日志超过 50MB 提醒。

**退出标准**：旧 README「使用方法」四步在新 UI 上完整可走通；四个对话框功能齐全；大数据量列表滚动不卡顿。

### P4 — 打磨与回归

- 焦点/键盘操作（Tab 导航、Esc 关对话框）、窗口初始尺寸 800×600、关闭时下载任务处理策略。
- 下载速度、休眠倒计时、导出进度、收藏夹/库存批处理进度逐项对照旧事件核对。
- 中文 IME 输入、长漫画标题截断、目录格式非法时的错误提示。

当前功能对等清单（代码已落地 ≠ 人工验收通过）：

| 旧功能 | 新 UI 落点 | 状态 |
| --- | --- | --- |
| 账号登录 / token 输入 | 顶部 `Authorization` 输入 +「应用」/「登录」按钮 + 头像昵称 | 已实现，待真实登录验证 |
| 漫画搜索 | 「搜索」页签：关键词 + 四种排序 + 漫画ID直达 | 已实现 |
| 收藏夹 / 整夹下载 | 「收藏夹」页签：两种排序 +「加载收藏夹」/「下载整个收藏夹」 | 已实现 |
| 排行榜 | 「排行榜」页签：过去24小时/7天/30天切换 | 已实现 |
| 漫画封面 | 卡片 88×118 的 3:4 封面、章节页 96×128 封面，加载/失败占位 | 已实现，待真机图片加载验证 |
| 用户头像 | 顶部 32px 圆形头像 + 昵称，缺省回退到旧版兜底图 | 已实现，待真机图片加载验证 |
| 长标题显示 | 卡片标题两行 `line_clamp(2)`、分类/下载项单行截断 | 已实现，待真机视觉验收 |
| 章节详情勾选下载 | 勾选框禁用已下载/下载中章节；底部封面+作者+分类+打开目录 | 已实现 |
| 下载速度 / 休眠倒计时 / 进度 | 右侧下载列表，由 `bridge.rs` 消费 `CoreEvent` | 事件桥接已实现，待真机观察数值 |
| 暂停 / 继续 / 取消 | 下载项操作按钮 | 已实现 |
| 日志 / 配置 / 关于按钮位置 | 右侧「下载列表」标题栏，顺序与旧版一致 | 已实现 |
| 下载列表分栏 | 未完成 / 已完成 / 导出进度三个页签 + 下载目录输入框 + 速度显示 | 已实现 |
| 本地库存 / 更新库存 | 「本地库存」页签：导出目录 + 勾选 + 批量 cbz/pdf + 刷新/更新 | 已实现 |
| CBZ / PDF 导出 | 库存勾选项批量导出 | 已实现，待真机导出验证 |
| 打开下载目录 | 库存卡片、章节详情、右侧下载目录行，走 `opener::reveal` | 已实现 |
| 日志查看 / 配置 | 右侧按钮打开；配置含下载格式、四类休息秒数、代理、目录格式、封面日志开关、主题 | 已实现，50MB 文件提示待确认 |
| 主题跟随系统 / 浅色 / 深色 | 「配置」对话框；默认 System，实时跟随系统外观 | 代码已实现，待切换系统外观验证 |
| Esc 关对话框 / Tab 焦点导航 | GPUI Kit 对话框与输入框默认行为 | 待人工验收 |
| 中文 IME | 输入框渲染 | 待人工验收 |
| 初始窗口尺寸 | 1180×760（比规划的 800×600 更大，便于容纳五页签） | 已实现，偏离规划并已记录 |

**退出标准**：上表全部完成真机验收；三平台各跑一次真实下载。当前仅完成代码级核对，人工验收未开始。

### P5 — 打包、发布与清理

- 替换 Tauri bundler：Windows 已定 **NSIS**（沿用 `src-tauri/icons`，对齐旧版 per-machine 安装体验），macOS `.app`/`.dmg`，Linux `.deb`/AppImage；CI 增加三平台构建矩阵。
- 更新 README：环境前提、`cargo build --release`、安装包获取方式；保留「仅从 Release 下载」的安全警告与免责声明。
- 确认代码签名方案（未签名仍会有杀软误判风险，这一点不会因为换 UI 框架而消失）。
- 删除所有旧前端与 Tauri 文件（清单见 3.2），确认 `git status` 中无残留引用。

**退出标准**：CI 能产出可安装的三平台包；安装后完成一次登录 + 下载 + 导出；仓库中 `grep -r tauri` 只剩历史文档/依赖锁文件中的传递依赖（如有）。

---

## 5. 兼容性与数据迁移

1. **配置路径**：Tauri 2 的 app_data_dir 由 identifier `com.lanyeeee.picacomic-downloader` 决定。新实现用 `dirs::data_dir()`（或等价 API）显式拼同一路径；必须在三平台实测，不能简单改用 `dirs::config_dir()`，否则用户配置会「消失」。
2. **配置字段**：保持全部既有字段与 camelCase 命名；仅新增 `themeMode`。`merge_config` 的「默认值补齐」逻辑必须原样保留，防止升级后配置被重置。
3. **下载目录**：`downloadDir` / `exportDir` 在配置里是绝对路径，直接沿用；默认相对 app_data_dir 的行为也保持一致。
4. **元数据**：`元数据.json` / `章节元数据.json` 的文件名、字段、`skip_serializing_if` 规则一律不动；`extensions.rs` 中 v0.6 的旧章节元数据自动重命名兼容逻辑保留。
5. **Token**：新增系统密钥链存储（优先读 keyring，读不到再回退旧 `config.json` 明文）；首次成功读取后把 token 迁入密钥链并清空旧明文；配置对话框继续遮蔽展示。密钥链不可用的环境（如无 Secret Service 的 Linux）自动回退明文并提示用户。

---

## 6. 风险与对策

| 风险 | 影响 | 对策 |
|---|---|---|
| GPUI / Kit 版本迭代快，API 可能在小版本变化 | 编译失败、返工 | 锁定版本 + 提交 `Cargo.lock`；所有 GPUI 类型只出现在 `picadowner-app`，core 不感知 |
| Kit 的 `ThemeMode` 无 `System` | 跟随系统功能缺失 | 应用层 `ThemePref` + `observe_window_appearance` + `sync_system_appearance` 自行实现；P0 尖刺先验证 |
| tokio 与 GPUI executor 混用 | UI 卡顿或跨线程更新 panic | core 保留 tokio；结果经 mpsc 送到 `bridge.rs`，只在 GPUI 前台 `entity.update()` 里改状态；图片转换继续走 rayon |
| Windows 上 GPU / 驱动问题（含远程桌面） | 窗口创建失败或渲染异常 | P0 在目标机器验证；README 写明驱动要求，CI 不把渲染冒烟当作唯一依据 |
| 迁移期功能对等遗漏 | 用户可感知退化 | 按 4.P4 的功能清单逐项勾验；保留旧版作为对照 |
| 打包链替换 | 出包方式变化、签名/误判问题依旧 | P5 单独决策打包器；不承诺换框架能解决杀软误判 |
| 裸 GPUI 的功能缺口被低估 | 工期膨胀 | 使用 gpui-kit 组件库；若某组件缺失，优先自建最小 View 而不是换框架 |

---

## 7. 已确认决策（2026-11-27）

1. **crate 结构**：`picadowner-core` + `picadowner-app` 双 crate；crate 名坚持 `picadowner` 全称，不缩写为 `pica`。
2. **系统主题默认值**：`System`（跟随系统），另提供 `Light` / `Dark` 手动档。
3. **Windows 安装包格式**：NSIS，复用现有 `src-tauri/icons`，保持与旧版接近的安装体验。
4. **token 存储**：本期顺带做系统密钥链（keyring），保留旧明文配置的读取回退。

---

## 8. 给后续 Agent 的执行提示

- 从 P0 开始，严格按阶段退出标准推进；不要一边改 core 一边写 UI，避免两套未知同时爆炸。
- 任何涉及 `config.json` 字段或元数据格式的改动，先补兼容性测试再改代码。
- 同一次修改不要并发编辑同一个文件；批量改动后用 `grep -c` 核对关键符号出现次数。
- 本仓库的 git 初始化若需要显式指定分支，使用 `git init -b main`，不要依赖机器上的 `init.defaultBranch`。
- 每个阶段结束后，把实际完成情况、踩坑和偏离本规划的决定追加到 `.workbuddy-ai/memory/` 的当日日志，便于下一阶段接续。
