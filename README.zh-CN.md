<div align="center">
  <img src="assets/brand/boottime.svg" width="84" alt="BootTime logo">
  <h1>BootTime</h1>
  <p><b>Windows 开机耗时分析、分层启动项管理与优化前后对比工具。</b><br>
  基于 Rust、Tauri 与 SQLite 构建——无需任何后台常驻服务。</p>

  <p><a href="README.md">English</a> · <b>简体中文</b></p>

  <p>
    <a href="https://github.com/uGoSPA/BootTime/releases"><img src="https://img.shields.io/github/v/release/uGoSPA/BootTime?include_prereleases&sort=semver&label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC&color=0067C0" alt="最新版本"></a>
    <a href="https://github.com/uGoSPA/BootTime/actions/workflows/ci.yml"><img src="https://github.com/uGoSPA/BootTime/actions/workflows/ci.yml/badge.svg" alt="CI 状态"></a>
    <img src="https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows%2010%20%2F%2011%20(x64%20%C2%B7%20ARM64)-0078D4" alt="Windows 10 和 11">
    <a href="LICENSE"><img src="https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-MITNC--1.0-A42E2B" alt="MITNC-1.0 许可证"></a>
  </p>

  <p>
    <a href="#-功能特性">功能特性</a> ·
    <a href="#-为什么选择-boottime">对比</a> ·
    <a href="#-安装">安装</a> ·
    <a href="#-cli-与-ai-访问mcp">CLI 与 MCP</a> ·
    <a href="#-卸载">卸载</a> ·
    <a href="#-从源码构建">构建</a>
  </p>
</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.png">
  <img src="docs/images/screenshot-light.png" alt="BootTime v3 总览与趋势页：展示 BIOS POST 耗时、叠加变更基线的开机趋势图以及高频拖慢项排行">
</picture>

<br>

BootTime 按需读取 Windows 内置事件日志并归档至本地 SQLite 数据库，提供贴近 Windows 11 原生 Fluent 风格的桌面端（`BootTime.exe`）与轻量命令行/只读 MCP 服务（`boottime.exe`）。

## ⚡ 为什么选择 BootTime

| 能力 | BootTime v3 | 任务管理器启动项 / 常规工具 |
| --- | --- | --- |
| 完整阶段瀑布图（冷启动 / 快速启动 / 休眠恢复） | BIOS/UEFI POST + Event 100 冷启动各阶段 + Event 300 / Power-Troubleshooter 快速启动与休眠恢复阶段 | 不支持 |
| 冷启动 / 快速启动 / 休眠恢复区分 | 基于 `Kernel-Boot` Event 27 自动识别，并在对比混合模式时发出提示 | 不区分 |
| 启动项扫描覆盖 | 默认 5 大高相关来源 + 可展开系统任务、服务与高级自启点 | 覆盖不全（仅 `Run`/文件夹）或信息杂乱 |
| 优化收益验证 | 启停自动记录**变更基线**与快照，支持 A/B 阶段差值对比 | 靠体感猜测 |
| 后台资源占用 | 无后台常驻进程或托盘；可选一次性登录后开机检查（可在设置中关闭） | 常需常驻助手 |
| 自动化与 AI | 原生 CLI（`--json`）+ 独立只读 stdio MCP（7 个工具）+ Agent Skill | 仅图形界面 |

## ✨ 功能特性

<table>
<tr>
<td width="50%" valign="top"><b>完整开机阶段瀑布图</b><br>拆解从固件交接到桌面就绪与桌面后完成的每个阶段，区分桌面出现前瓶颈与桌面后启动活动，并明确提醒 Event 101/106 可能包含非自启进程。</td>
<td width="50%" valign="top"><b>A/B 对比与变更基线</b><br>每次启用或禁用启动项都会自动记录<b>变更基线</b>与快照；重启后可对比任意两次开机或变更前后窗口的各阶段耗时差值与启动项 Diff。</td>
</tr>
<tr>
<td width="50%" valign="top"><b>分层启动项管理</b><br>默认聚焦 5 大高相关来源（<code>Run / RunOnce / Policies</code>、启动文件夹、MSIX <code>StartupTask</code>、非系统计划任务、第三方自启/延迟启动服务），一键展开系统条目与高级自启点。</td>
<td width="50%" valign="top"><b>桌面端 + 原生 CLI 双入口</b><br>共享同一套 Rust 核心：<code>BootTime.exe</code>（Windows 11 Fluent 风格、浅/深/跟随系统、中英双语、<code>Ctrl+1</code>–<code>5</code>、内置检查更新与 What's New）与 <code>boottime.exe</code>（管道干净、支持版本形态识别 <code>update</code>、无黑窗闪烁）。</td>
</tr>
<tr>
<td width="50%" valign="top"><b>开机 / 休眠恢复简报通知与系统设置集成</b><br>可选的一次性登录后检查（<code>BootTime.exe --post-boot</code>）与可选休眠恢复计划任务（<code>BootTime.exe --post-resume</code>）会弹出原生 Windows Toast，汇总耗时、阶段拆解、与上次同类型对比及主要拖慢项（点击直达瀑布图）。所有开关均清晰展示父子依赖；注册专属 AUMID 与图标，在 Windows <b>应用 &gt; 启动</b>与<b>系统 &gt; 通知</b>中规范显示。</td>
<td width="50%" valign="top"><b>只读 AI 访问（MCP）与干净卸载</b><br><code>boottime --mcp</code> 通过 stdio 提供 7 个严格只读工具并自动脱敏路径与参数，附带 <a href="skills/boottime/SKILL.md">Agent Skill</a>。卸载仅清理自身 5 项 HKCU 注册记录，且<b>绝不会重新启用</b>你此前禁用的启动项。</td>
</tr>
</table>

## 📦 安装

可直接从 [GitHub Releases](https://github.com/uGoSPA/BootTime/releases) 下载（每个版本均提供 `x64` / `arm64` 产物及 `SHA256SUMS.txt`）：

| 方式 | 产物 | 说明 |
| --- | --- | --- |
| **桌面安装包（NSIS）** | `BootTime_<ver>_<arch>-setup.exe` | 安装 `BootTime.exe` 与内置 `bin/boottime.exe`，写入 `PATH`、开始菜单与系统卸载入口 |
| **免安装便携包** | `BootTime_<ver>_<arch>-portable.zip` | 解压即用（含 `BootTime.exe`、`bin/boottime.exe`、`SKILL.md`），零注册表写入 |
| **CLI + MCP 压缩包** | `BootTime_<ver>_<arch>-cli.zip` | 仅含 `boottime.exe` 与 `SKILL.md`，适合终端与 AI 客户端 |

### 完整版（桌面端 GUI + CLI + MCP）

PowerShell：

```powershell
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex
```

Git Bash / MSYS2：

```sh
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh
```

### 仅安装 CLI + MCP（免 UAC）

PowerShell：

```powershell
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.ps1 | iex
```

Git Bash / MSYS2：

```sh
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.sh | sh
```

所有安装脚本都会在解压或执行前严格校验 `SHA256SUMS.txt`。如需固定版本，可在执行前设置 `$env:BOOTTIME_VERSION = 'v3.0.0'`（PowerShell）或 `BOOTTIME_VERSION=v3.0.0`（sh）。

## 🧹 卸载

- **NSIS 安装版**：在 Windows **设置 → 应用 → 已安装的应用 → BootTime → 卸载**。卸载程序会结束运行中的进程、清理安装目录、快捷方式与 `PATH`，并询问是否删除本地数据及恢复事件日志 ACL 备份。
- **脚本安装版**：

PowerShell：

```powershell
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.ps1 | iex
```

Git Bash / MSYS2：

```sh
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.sh | sh
```

如需同时恢复事件日志 ACL 备份并删除 `%APPDATA%\BootTime` 与 `%LOCALAPPDATA%\BootTime`，可在执行前设置 `$env:BOOTTIME_PURGE = '1'`（PowerShell）或 `BOOTTIME_PURGE=1`（sh）。

> [!NOTE]
> 卸载 BootTime **绝不会**重新启用你此前主动禁用的 Windows 启动项。

## 🔐 事件日志权限与隐私

Windows 默认仅允许管理员读取 `Microsoft-Windows-Diagnostics-Performance/Operational`。未授权时启动项管理仍可正常使用；授予一次可逆的只读权限（`0x1`）后，桌面端、CLI 与 MCP 均可免管理员读取开机耗时：

| 命令 | 作用 |
| --- | --- |
| `boottime setup-acl --status` | 查看当前事件日志只读 ACL 与备份状态 |
| `boottime setup-acl` | 授予可逆只读权限（`0x1`）并备份原始 SDDL |
| `boottime setup-acl --restore` | 从备份恢复 Windows 默认 ACL |

所有开机记录、拖慢项、启动项快照与变更基线均仅保存在本地 SQLite 数据库中，无任何使用遥测或自动崩溃上报。通过 MCP 查询时，路径中的用户名与主机名会自动替换为 `%USERPROFILE%`、`%LOCALAPPDATA%`、`%APPDATA%`、`<user>` 与 `<host>`，命令行参数默认隐藏为 `<args redacted>`。

## ⌨️ CLI 与 AI 访问（MCP）

全局参数 `--json`、`--lang en|zh` 与 `--db <path>` 适用于所有命令。

| 命令 | 用途 |
| --- | --- |
| `boottime` / `-c 5 -a 10` / `-v` | 最近开机摘要、最近 N 次记录与均值，或附带 Shell-Core 与拖慢明细 |
| `boottime phases [--boot <id>]` | 完整 Event 100 阶段瀑布图 |
| `boottime startup [--all]` | 默认 5 类来源启动项清单（`--all` 展开系统与高级自启项） |
| `boottime disable <id> [--note "..."]` | 安全禁用启动项并自动记录变更基线 |
| `boottime enable <id>` | 恢复启用启动项并自动记录变更基线 |
| `boottime compare --before <id1> --after <id2>` | 对比任意两次开机的阶段差值与启动项 Diff |
| `boottime compare --baseline <id> --window 3` | 按变更基线前后窗口对比优化收益 |
| `boottime history [--limit 20]` | 查看已记录的变更基线 |
| `boottime background [status\|enable-startup\|disable-startup\|enable-notify\|disable-notify\|enable-hibernate-notify\|disable-hibernate-notify\|test-notify\|repair-identity]` | 查看或开关开机后检查任务、开机/休眠恢复简报通知与 Windows 身份注册 |
| `boottime update [--check] [--yes] [--version <tag>]` | 按当前安装形态（完整安装包 / 便携版 / 仅 CLI+MCP）检测并校验 SHA-256 更新 |
| `boottime ui` | 唤起上级目录的 `BootTime.exe` 桌面端 |
| `boottime --mcp` | 启动独立只读 stdio JSON-RPC 2.0 MCP 服务 |

```json
{
  "mcpServers": {
    "boottime": {
      "command": "boottime",
      "args": ["--mcp"]
    }
  }
}
```

| 只读 MCP 工具 | 用途 |
| --- | --- |
| `get_boot_overview` | 本次开机锚点、固件 POST 耗时、最新摘要、历史统计与 ACL 状态 |
| `list_boots` | 最近开机记录（含 `boot_type`、阶段耗时、异常标识与启动应用数） |
| `get_boot_detail` | 单次开机完整阶段明细、拖慢项与 Shell-Core Run 键归因 |
| `compare_boots` | 任意两次开机或变更基线前后的阶段差值与启动项 Diff |
| `get_slowdown_ranking` | 跨多次开机的高频拖慢项排行与关联启动项 |
| `list_startup_items` | 分层启动项清单（含状态、触发方式、发布商与安全控制能力） |
| `list_change_history` | 由 GUI/CLI 启停生成的变更基线记录 |

搭配 [skills/boottime/SKILL.md](skills/boottime/SKILL.md) 可引导智能体遵循标准排障流程（查 ACL → 校验冷/快速启动 → 区分桌面出现前与出现后瓶颈 → 按风险分级建议 → 重启后验证收益）。

## 💻 系统要求

- **操作系统**：Windows 10 22H2 或 Windows 11（`x64` / `arm64`）
- **桌面端运行环境**：Microsoft Edge WebView2 Runtime（Windows 11 默认内置）
- **CLI / MCP**：零外部运行时依赖

## 📚 架构与文档

| 路径 | 说明 |
| --- | --- |
| `crates/boottime-core/` | 跨平台领域模型、XML 解析、归因、A/B 对比、隐私脱敏与主机接缝 |
| `crates/boottime-storage/` | WAL 模式 SQLite 按需归档历史库与版本化迁移 |
| `crates/boottime-win/` | 跨平台纯逻辑 + Windows 事件日志、启动项与 ACL 后端 |
| `crates/boottime-cli/` | 原生 `boottime` CLI 与独立只读 stdio `--mcp` 服务 |
| `apps/desktop/` | React 19 + TypeScript + Vite 6 + Tailwind v4 前端（`src-tauri/` 为 Tauri v2 桌面壳） |
| `packaging/nsis/installer-hooks.nsh` | NSIS 进程关闭、`PATH` 维护、ACL 恢复与可选清空钩子 |
| `scripts/` | 安装/卸载脚本（`install.{ps1,sh}`、`cli.{ps1,sh}`、`uninstall.{ps1,sh}`） |
| [GLOSSARY.md](GLOSSARY.md) 与 [docs/adr/](docs/adr/) | 领域词汇表与架构决策记录 |

## 🔧 从源码构建

需要 Rust stable、Node.js 22+ 与 `pnpm`（Windows 下构建 Tauri 桌面端另需 Visual Studio C++ 构建工具与 WebView2 SDK）。

常用开发、校验、构建与清理流程已整理到根目录 [Makefile](Makefile)（运行 `make help` 查看全部目标）：

```sh
make install-ui     # 安装桌面端前端依赖
make dev-ui         # 以演示模式启动 Vite 前端开发服务
make ci             # 一键运行格式检查、Clippy、Rust/前端测试、类型检查与前端打包
make build          # 构建发布版 CLI 与独立桌面端 BootTime.exe
make clean          # 清理 Rust 与前端构建产物（保留 node_modules；全清用 make distclean）
```

也可直接执行底层命令：

Rust 工作区校验：

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

桌面端前端校验（非 Tauri 环境自动进入交互式演示模式）：

```sh
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build
```

- [.github/workflows/ci.yml](.github/workflows/ci.yml) 在 Ubuntu（Rust、Shell 脚本、前端）与 Windows（Rust、PowerShell 脚本、前端、`src-tauri`）双平台自动运行校验。
- [.github/workflows/release.yml](.github/workflows/release.yml) 在推送 `v*` 标签时构建 `x64`/`arm64` 产物、随 NSIS 安装包打包 `boottime.exe`、生成 `SHA256SUMS.txt` 并发布至 GitHub Releases。

## 🙏 鸣谢

- 感谢 **Google Antigravity** 协助完成 BootTime v3 的 Rust / Tauri 架构设计、Windows 遥测与启动项适配、Fluent 桌面端界面、安装包构建以及自动化测试验证。

## 📄 许可证

[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) © 2026 Jiaze Xiao。本许可证为自定义协议（非标准 MIT），明确排除 Anthropic, PBC 及其关联方获取授权。

<div align="center">
<br>
<sub>BootTime · Windows 开机耗时分析与启动项管理工具 · © 2026 Jiaze Xiao</sub>
</div>
