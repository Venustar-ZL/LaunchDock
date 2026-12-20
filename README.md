<div align="center">
  <img src="src-tauri/icons/128x128.png" width="84" height="84" alt="LaunchDock Logo" />
  <h1>LaunchDock</h1>
  <p><strong>轻量、可视化的 macOS launchd 用户级任务管理器</strong></p>
  <p>
    一站式查看、启停、调试与编辑 <strong>~/Library/LaunchAgents</strong><br />
    零特权 Helper · 命令透明预览 · 无损 Plist 表单编辑 · Doctor 自动诊断
  </p>
  <p>
    <strong>简体中文</strong> · <a href="README_en.md">English</a>
  </p>
  <p><a href="#核心能力">核心能力</a> · <a href="#与常见方式的差异">方式对比</a> · <a href="#首次使用">首次使用</a> · <a href="#从源码构建与验证">从源码构建</a></p>
  <p>
    <a href="https://github.com/Venustar-ZL/LaunchDock/actions/workflows/release.yml"><img src="https://github.com/Venustar-ZL/LaunchDock/actions/workflows/release.yml/badge.svg?branch=main" alt="macOS Universal Release" /></a>
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="License: MIT OR Apache-2.0" /></a>
    <img src="https://img.shields.io/badge/platform-macOS%2013%2B%20Universal-0078D4.svg" alt="Platform: macOS 13+ Universal" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB.svg" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-2021-DEA584.svg" alt="Rust" />
    <img src="https://img.shields.io/badge/React-19-61DAFB.svg" alt="React 19" />
  </p>
</div>

---

## 为什么做 LaunchDock？

macOS 里的定时脚本、开机自启与后台保活都跑在 `launchd` 上，平时排查却往往绕不开手改 XML plist，还要硬啃 `Bootstrap failed: 5: Input/output error`、`last exit code = 78: EX_CONFIG` 这类提示。任务到底有没有加载、下次什么时候触发、日志落到哪里、为什么一直在后台崩溃重启，命令行里要敲好几条 `launchctl` 才能拼出全貌。

**LaunchDock** 是 [StackDock](https://github.com/Venustar-ZL/StackDock) 的姊妹项目，同样基于 **Rust + Tauri v2 + React 19** 构建，只做「管理当前用户的 `~/Library/LaunchAgents`」这一件事：

- **零提权、零私有 API**：全部操作走用户域 `/bin/launchctl`（`gui/<uid>`）和磁盘 plist 文件，不碰系统 `LaunchDaemons`，不安装特权 Helper，也不弹窗索要管理员密码。
- **低占用菜单栏驻留**：没有独立的后台守护进程，也无需数据库。窗口打开时每 3 秒通过单次 `launchctl print gui/<uid>` 刷新列表；关窗后销毁 WebView 进程并切为 `Accessory` 驻留菜单栏，停止后台轮询，仅在交互菜单栏图标时即时刷新。
- **操作透明、编辑可回退**：每次启停、加载或禁用前都展示精确的 `launchctl` 命令，可直接复制学习；每次表单保存前先展示 XML Diff 并自动备份原文件，所有未建模的未知键原样保留。

### 实测体量与内存

在 Apple Silicon Mac（macOS 27.2.1，v0.1.0 Release 构建）上的单次实测采样：

| 指标 | 实测数据 | 统计说明 |
| --- | ---: | --- |
| Release `.app` 整包体积 | **4.31 MiB** | LTO + `opt-level = "s"` + `strip = true` |
| Rust 主进程内存（`launchdock`） | **32 MiB** | `top` 物理内存占用（`MEM`），空载 CPU `0.0%` |
| WebView 渲染进程（`WebKit.WebContent`） | **96 MiB** | 仅主窗口打开时存在，关窗即销毁释放 |

关窗驻留菜单栏时不再持有 WebView 进程，空闲驻留内存目标控制在 40 MiB 以内。

### 与常见方式的差异

LaunchDock 不替代系统级运维工具，也不接管需要 root 权限的守护进程，只面向开发者日常维护自己的用户级后台任务。

| 维度 | LaunchDock | 手写 plist + `launchctl` | 商业 GUI（如 LaunchControl / Lingon） | `crontab` |
| --- | --- | --- | --- | --- |
| 权限边界 | 只管 `~/Library/LaunchAgents`，零提权 | 需手动区分用户域与系统域 | 覆盖系统级 daemon，常需安装特权组件 | 用户级定时任务 |
| 调度可读性 | 间隔与日历转成人话，展示下次运行时间 | 需人工对照 XML 键心算 | 完整可视化展示 | 需解析 5 段 cron 表达式 |
| 排障效率 | 内置 10 项 Doctor 检查与一键修复、日志尾随 | 需反复组合 `print` / `plutil` / `tail` | 校验与排障完备，闭源付费 | 缺少日志管理与异常解释 |
| 修改安全性 | 无损保留未知键、保存前 Diff + 自动备份恢复 | 手改易漏标签或破坏格式 | 内置语法校验与表单编辑 | 仅纯文本编辑 |
| 资源与形态 | 开源双许可，4.31 MiB 轻量原生包 | 零常驻占用，但无界面 | 原生应用，商业授权 | 仅定时触发，不支持保活与目录监听 |

---

## 核心能力

### 1. 任务聚合与人话调度
- **6 级状态分级**：扫描 `~/Library/LaunchAgents/*.plist`（带 `mtime + size` 缓存）并合并单次 `launchctl print gui/<uid>` 快照，清晰区分 `运行中 (PID)`、`等待触发`、`失败 (退出码)`、`已禁用`、`未加载` 与 `配置无效`。兼容 macOS 13 的 `true / false` 与 macOS 14+ 的 `enabled / disabled` 禁用表。
- **人话触发描述**：自动将 `StartInterval`（如 `3600` 读作「每小时」）、`StartCalendarInterval`（如「每周一 09:30」）、`RunAtLoad`、`KeepAlive` 和 `WatchPaths` 转成自然语言，并计算日历调度的下一次运行时间（遵循 launchd 中 `Weekday` 0 与 7 同指周日，以及 `Day` 与 `Weekday` 同时出现时的并集规则）。
- **macOS 原生风格界面**：主从双栏布局、`⌘K` 快速检索、智能拆分逆向域名 Label，内置 **跟随系统 / 浅色 / 深色** 主题与 **简体中文 / English** 即时切换。

### 2. 透明命令控制与日志控制台
- **一键生命周期管理**：支持立即运行（`kickstart`）、停止（`kill SIGTERM`）、重启（`kickstart -k`）、加载（`bootstrap`）、卸载（`bootout`）、启用（`enable`）与禁用（`disable`）。所有命令一律以 argv 数组直接传给 `/bin/launchctl`，不经过 shell 拼接。
- **执行前预览与错误翻译**：点任何控制按钮都会先弹出精确命令确认框并支持一键复制；执行失败时自动翻译 `Bootstrap failed: 5`、`78: EX_CONFIG`、`126`、`127` 与常见负信号退出码。
- **有界日志尾随**：直接在应用内查看 `StandardOutPath` 与 `StandardErrorPath`（指向同一文件时自动提示），初始读取末尾 64 KiB 并按 1.5 秒增量尾随，自动处理日志截断与轮转，支持行号显示、`error / warn` 行高亮与关键字过滤。

### 3. 无损表单编辑、备份与模板新建
- **未知键无损保留**：底层以 `plist::Dictionary` 为基础只更新表单托管字段（`Label`、`Program`、`ProgramArguments`、`RunAtLoad`、`KeepAlive`、`StartInterval`、`StartCalendarInterval`、`WorkingDirectory`、`StandardOutPath`、`StandardErrorPath`、`WatchPaths`、`EnvironmentVariables`），其余未知键和条件 `KeepAlive` 字典原样保留；支持识别二进制 plist，并在保存前明确提示将备份原二进制文件后转为标准 XML。
- **保存前 Diff 与一键回滚**：每次保存前展示完整 unified diff，确认后自动备份到 `~/Library/Application Support/LaunchDock/backups`（单任务保留最近 20 份），再以临时文件 + `rename` 原子替换并保持 `0644` 权限；支持勾选「保存后自动重载」和随时从历史备份恢复。
- **4 类新建模板**：内置「定时脚本」「登录启动」「保活进程」「文件夹监听」模板，带文件/目录选择器、实时 XML 预览与创建后立即加载选项。

### 4. Doctor 10 项诊断与菜单栏驻留
- **自动排障检查**：覆盖 plist 语法损坏与缺必需键、plist 权限过宽（组/其他可写）、路径含未展开 `~`、程序缺失（按 launchd 默认 `PATH=/usr/bin:/bin:/usr/sbin:/sbin` 校验并提示 Homebrew 路径）、程序缺 `+x`、`com.apple.quarantine` 隔离属性、日志父目录缺失、`penalty box` 重启循环、已启用未加载、已加载路径或文件名与 `Label` 不一致。
- **确认后一键修复**：可直接执行 `chmod +x`、`chmod 0644`、移除 quarantine、自动展开 `~`（带备份）、创建日志目录、`bootstrap` / `bootout` / 重载等修复动作，同样先预览再执行。
- **菜单栏快捷入口**：支持将常用任务置顶到菜单栏，直接查看运行状态、异常计数与快捷启停，点失败项或置顶项可直达主窗口对应任务。

---

## 首次使用

1. 启动 **LaunchDock** 后，左侧会自动列出 `~/Library/LaunchAgents` 中的全部任务，优先选中正常任务展示概览。
2. 切到 **日志** 查看实时输出，或在顶栏点击 **立即运行 / 重启 / 卸载**，在确认框中核对具体 `launchctl` 命令后再执行。
3. 点击左侧底部 **诊断（Doctor）** 扫描常见配置与运行问题，对带修复按钮的项按提示一键处理。
4. 需要新建或调整任务时，使用 **新建任务** 模板向导或 **编辑** 表单，检查 Diff 预览后备份保存。点窗口左上角关闭按钮（或 `⌘W`）可驻留到菜单栏，按 `⌘Q` 或在菜单栏选择退出可彻底关闭。

---

## 平台支持与项目边界

- **系统要求**：macOS 13（Ventura）及以上，支持 Apple Silicon 与 Intel 通用架构。
- **构建与签名**：发布流水线（[.github/workflows/release.yml](.github/workflows/release.yml)）在推送 `v*` 标签或手动触发时构建 Universal `.app.zip` 与 `.dmg`，采用 ad-hoc 签名并附 `SHA256SUMS.txt`，首版暂不做 Apple 公证。
- **明确非目标**：不管理 `/Library/LaunchDaemons`、`/System/Library/*` 或其他用户的 agents，不安装特权 helper，不做 cron 迁移、远程管理与云同步。

---

## 从源码构建与验证

### 环境要求
- **macOS**：13 及以上，已安装 Xcode Command Line Tools
- **Rust**：`stable` 工具链（`rust-version = "1.80"`）
- **Node.js & pnpm**：Node.js 22+ 与 pnpm 10+

### 常用命令

```bash
# 1. 安装前端依赖并构建静态资源
pnpm install
pnpm build

# 2. 运行 Rust 单元测试（纯离线，不触碰本机 LaunchAgents）
cargo test --manifest-path src-tauri/Cargo.toml

# 3. 可选：运行只读实机冒烟测试（扫描本机 ~/Library/LaunchAgents 与 launchctl gui/<uid>）
cargo test --manifest-path src-tauri/Cargo.toml live_macos_smoke_scan -- --ignored --nocapture

# 4. 启动桌面热更新开发模式
pnpm tauri dev

# 5. 打包 Release .app（输出至 src-tauri/target/release/bundle/macos/LaunchDock.app）
pnpm tauri build --bundles app
```

---

## 目录结构

```text
LaunchDock/
├── README.md / README_en.md        # 中英双语说明
├── LICENSE-MIT / LICENSE-APACHE    # MIT OR Apache-2.0 双许可
├── .github/workflows/release.yml   # macOS Universal 构建、ad-hoc 签名与 SHA256 发布流
├── src-tauri/                      # Rust 桌面后端（纯 Tauri IPC，无自有守护进程）
│   ├── Cargo.toml                  # Release 瘦身配置（LTO + strip + opt-level="s"）
│   ├── tauri.conf.json             # 窗口、图标与 macOS 打包配置
│   ├── capabilities/default.json   # Tauri v2 最小权限声明
│   ├── icons/                      # macOS .icns 图标与菜单栏 template 图标
│   └── src/
│       ├── main.rs                 # 应用入口
│       ├── lib.rs                  # 窗口销毁驻留、Accessory 切换与原生菜单
│       ├── commands.rs             # 异步 Tauri IPC 命令层
│       ├── service.rs              # mtime 缓存扫描与任务状态聚合
│       ├── tray.rs                 # 菜单栏托盘、指纹防重绘与快捷控制
│       └── core/                   # 无 UI 依赖的纯 Rust 核心模块
│           ├── models.rs           # 前后端共享数据模型
│           ├── launchctl.rs        # launchctl 解析、命令预览、执行与错误码翻译
│           ├── plist_store.rs      # plist 读取、无损补丁、Diff、备份与原子写盘
│           ├── schedule.rs         # 调度人话化与日历下次运行时间计算
│           ├── logs.rs             # stdout / stderr 有界尾随与轮转检测
│           ├── templates.rs        # 4 类任务模板生成与 Label 校验
│           ├── doctor.rs           # 10 项故障诊断与安全修复动作
│           └── prefs.rs            # 置顶任务与界面语言 JSON 偏好存储
└── src/                            # React 19 + TypeScript + Vite 6 + Tailwind v4
    ├── App.tsx                     # 主从双栏壳、3 秒轮询、主题与双语切换
    ├── api.ts / types.ts / i18n.ts / utils.ts
    └── components/                 # OverviewTab / LogsTab / EditTab / DoctorView / NewJobModal / CommandPreviewModal / ui
```

---

## 开源协议

本项目采用 **[MIT](LICENSE-MIT)** 或 **[Apache-2.0](LICENSE-APACHE)** 双重许可协议（任选其一）：

- Copyright © 2026 [Venustar-ZL](https://github.com/Venustar-ZL)
- 姊妹项目：[StackDock](https://github.com/Venustar-ZL/StackDock)（面向本地全栈开发的轻量桌面服务控制台）
- 欢迎通过 Issue 反馈问题或提交 PR。
