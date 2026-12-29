# BootTime

[English README](README.md)

**BootTime v3** 是一款基于共享 Rust 核心的 Windows 开机耗时诊断、分层启动项管理与优化前后对比工具，提供原生 `boottime` CLI、独立只读 stdio MCP 服务以及 Tauri v2 桌面端。它直接读取 Windows 内置事件日志并按需归档至本地 SQLite 数据库——**无需任何后台常驻服务或常驻托盘**。

## 核心亮点

- **完整开机阶段瀑布图**：拆解 BIOS/UEFI POST 与 Event 100 的全部子阶段（内核、驱动、设备、预读、SMSS、Winlogon、Explorer、Shell 启动、等待登录、桌面后），明确区分**冷启动（Cold Boot）**与**快速启动（Fast Startup）**。
- **分层启动项清单与安全启停**：默认视图聚焦高相关的 5 大来源（`Registry Run / RunOnce / Policies\Explorer\Run`、启动文件夹、MSIX `StartupTask`、非系统计划任务、第三方自启/延迟启动 Windows 服务）；开启开关后可展开系统任务/服务与高级自启点（`Winlogon`、`AppInit_DLLs`、`BootExecute`、`IFEO`、`BHO`、打印监视器、`ShellExecuteHooks`、`Drivers32` 等）。
- **A/B 开机对比与变更基线**：每次启用/禁用启动项都会自动记录**变更基线（Change Baseline）**与启动项快照，支持任意两次开机或变更前后窗口的各阶段耗时差值与快照 Diff 对比。
- **桌面端 GUI + 原生 CLI 双入口**：`BootTime.exe`（GUI 子系统）与 `boottime.exe`（控制台子系统）共享核心，避免终端管道乱码、MCP stdio 杂讯与桌面启动黑窗闪烁。
- **独立只读 MCP 与配套 Agent Skill**：`boottime --mcp` 通过本地 stdio 暴露 7 个严格只读工具，自动执行 Argus 风格路径脱敏（`%USERPROFILE%`、`%LOCALAPPDATA%`、`<user>`、`<host>`）并隐藏命令行参数，附带 [skills/boottime/SKILL.md](skills/boottime/SKILL.md)。
- **干净可逆的零残留设计**：一次性可逆的只读事件日志 ACL 授权（`setup-acl` / `--restore`），卸载可选清空数据并恢复 ACL，且承诺**卸载绝不会重新启用你此前禁用的任何启动项**。

## 目录

- [安装](#安装)
- [卸载](#卸载)
- [事件日志只读权限](#事件日志只读权限)
- [桌面端页面](#桌面端页面)
- [CLI 用法](#cli-用法)
- [MCP 服务与 Agent Skill](#mcp-服务与-agent-skill)
- [开发与架构](#开发与架构)
- [CI 与发布流程](#ci-与发布流程)
- [旧版 PowerShell v2](#旧版-powershell-v2)
- [许可证](#许可证)

## 安装

[GitHub Releases](https://github.com/uGoSPA/BootTime/releases) 的每个正式版本均附带 `SHA256SUMS.txt`，并提供 Windows `x64` / `arm64` 三种安装方式：

| 方式 | 产物 / 命令 | 说明 |
| --- | --- | --- |
| **桌面安装包（NSIS）** | `BootTime_<ver>_<arch>-setup.exe` | 安装 `BootTime.exe` 与内置 `boottime.exe`，写入 `PATH`、开始菜单与系统卸载入口 |
| **免安装便携包** | `BootTime_<ver>_<arch>-portable.zip` | 解压即用（包含 `BootTime.exe`、`boottime.exe` 与 `SKILL.md`），零注册表写入 |
| **一行式安装脚本** | `scripts/install.ps1` / `scripts/install.sh` | 默认免 UAC 安装 `boottime.exe` 至 `%LOCALAPPDATA%\BootTime\bin` 并幂等写入用户 `PATH`；传 `-Full` / `--full` 自动校验并拉起桌面安装包 |

### 一行式安装（PowerShell）

```powershell
# 仅安装 CLI + MCP（默认，免 UAC）
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex

# 校验并拉起完整桌面安装包
$env:BOOTTIME_INSTALL_FULL = '1'
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex
```

### 一行式安装（Git Bash / MSYS2）

```sh
# 仅安装 CLI + MCP（默认，免 UAC）
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh

# 校验并拉起完整桌面安装包
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh -s -- --full
```

两个脚本都会在解压或执行前严格校验 `SHA256SUMS.txt`（缺失或不匹配立即中止）。如需指定版本，可设置 `$env:BOOTTIME_VERSION = 'v3.0.0'`（PowerShell）或 `BOOTTIME_VERSION=v3.0.0` / `--version v3.0.0`（sh）。

## 卸载

BootTime 卸载设计确保不留后台进程、残留 `PATH` 或垃圾文件：

- **NSIS 安装版**：在 Windows **设置 → 应用 → 已安装的应用**中卸载。卸载程序会自动结束运行中的 `BootTime.exe` / `boottime.exe`，清理安装目录、快捷方式与 `PATH`，并交互式询问是否：
  1. 删除本地设置、日志与 SQLite 历史库（`%APPDATA%\BootTime`、`%LOCALAPPDATA%\BootTime`）。
  2. 若曾通过 BootTime 授予 `Diagnostics-Performance/Operational` 只读权限，则先执行 `boottime.exe setup-acl --restore` 恢复默认 ACL。
- **一行式脚本版**：

```powershell
# PowerShell（追加 -Purge 可一并恢复 ACL 备份并清空本地数据）
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.ps1 | iex
```

```sh
# Git Bash / MSYS2（追加 --purge 可一并恢复 ACL 备份并清空本地数据）
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.sh | sh -s -- --purge
```

> **安全承诺：** 卸载 BootTime **绝不会**重新启用你此前主动禁用的 Windows 启动项。

## 事件日志只读权限

Windows 默认仅允许管理员读取 `Microsoft-Windows-Diagnostics-Performance/Operational`。未授权时启动项管理仍可正常使用；授予一次可逆的只读权限（`0x1`）后，普通终端 CLI、桌面端与 AI MCP 客户端均可免管理员读取开机耗时：

```powershell
# 查看当前 ACL 状态
boottime setup-acl --status

# 授予可逆只读权限（单次 UAC；自动备份原始 SDDL）
boottime setup-acl

# 从备份恢复 Windows 默认 ACL
boottime setup-acl --restore
```

桌面端也提供了同样的一键**授予只读权限**横幅与**恢复默认 ACL**按钮（位于**设置与 AI 访问**页）。

## 桌面端页面

直接启动 `BootTime.exe`（或在终端运行 `boottime ui`），支持中英双语与浅色 / 深色 / 跟随系统主题，包含 4 个核心页面：

1. **总览与趋势**：本次开机锚点、BIOS/UEFI POST 用时、最近总开机耗时、待生成提示、叠加可点击**变更基线**竖线的堆叠趋势图、跨次高频拖慢项排行。
2. **单次剖析与对比**：完整 Event 100 阶段瀑布图（含冷/快速启动标识、Event 101/106 非自启提醒与 Shell-Core Run 键归因时间轴）；**A/B 对比**模式支持任意两次开机或变更基线前后窗口的阶段差值发散条与启动项快照 Diff。
3. **开机项管理**：默认 5 大来源简洁视图 + **显示系统与高级自启项**切换开关、来源覆盖状态、搜索与筛选、权限保护标识（`elevation_required`、`read_only`、`system_protected`、`policy_managed`）及自动记录**变更基线**的安全启停开关。
4. **设置与 AI 访问**：语言/主题设置、ACL 授权与恢复、SQLite 历史统计与 JSON 导出、卸载安全承诺，以及 Argus 风格的 **AI 访问 (MCP)** 面板（一键复制 `mcpServers` JSON 配置与 AI 配置提示词）。

## CLI 用法

`boottime` 保留原有快捷参数并新增结构化子命令（`--json`、`--lang en|zh`、`--db <path>` 支持全局传入）：

```powershell
boottime                                # 最近一次开机摘要
boottime -c 5 -a 10                     # 最近 5 次开机 + 最近 10 次均值
boottime -v                             # 附带 Shell-Core 启动与拖慢明细
boottime phases                         # 最近一次开机的完整阶段瀑布图
boottime phases --boot <boot-id> --json # 输出 JSON 阶段明细
boottime startup                        # 默认 5 类来源启动项清单
boottime startup --all                  # 展开系统与高级自启项
boottime disable <item-id> --note "测试" # 安全禁用并记录变更基线
boottime enable <item-id>               # 恢复启用并记录变更基线
boottime compare --before <id1> --after <id2>
boottime compare --baseline <baseline-id> --window 3
boottime history --limit 20             # 查看已记录的变更基线
boottime setup-acl --status             # 查看事件日志 ACL 状态
boottime ui                             # 唤起同目录 BootTime.exe 桌面端
```

## MCP 服务与 Agent Skill

`boottime --mcp` 启动一个**独立按需、严格只读**的 stdio JSON-RPC 2.0 MCP 服务（无需常驻后台进程）：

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

### 公开的 7 个只读工具

| 工具 | 用途 |
| --- | --- |
| `get_boot_overview` | 本次开机信息、固件耗时、最新记录摘要、历史覆盖统计与 ACL 状态 |
| `list_boots` | 最近开机记录列表（含 `boot_type`、阶段耗时、异常标识与启动应用数） |
| `get_boot_detail` | 单次开机完整阶段明细、拖慢项与 Shell-Core Run 键启动归因 |
| `compare_boots` | 任意两次开机或变更基线前后的阶段差值与启动项 Diff |
| `get_slowdown_ranking` | 跨多次开机的高频拖慢项排行与关联启动项 |
| `list_startup_items` | 分层启动项清单（含状态、触发方式、发布商与安全控制能力） |
| `list_change_history` | 由 GUI/CLI 启停生成的变更基线记录 |

**隐私脱敏默认值**：路径自动替换为 `%USERPROFILE%`、`%LOCALAPPDATA%`、`%APPDATA%`、`<user>` 与 `<host>`，命令行参数默认隐藏为 `<args redacted>`。

**Agent Skill**：搭配 [skills/boottime/SKILL.md](skills/boottime/SKILL.md) 可让智能体遵循标准排障流程（先查 ACL → 校验冷/快速启动 → 区分桌面出现前与出现后瓶颈及 Event 101 误报 → 按风险分级给出建议 → 重启后调用 `compare_boots` 验证优化收益）。

## 开发与架构

```text
BootTime/
├── Cargo.toml                         Rust workspace 根配置
├── crates/
│   ├── boottime-core/                 跨平台领域模型、XML 解析、归因、诊断对比、隐私脱敏与主机接缝
│   ├── boottime-storage/              WAL 模式 SQLite 按需归档历史库与迁移
│   ├── boottime-win/                  跨平台纯逻辑 + Windows EventLog / 启动项 / ACL 适配器
│   └── boottime-cli/                  原生 `boottime` CLI + 独立只读 stdio `--mcp` 服务
├── apps/desktop/                      React 19 + TypeScript + Vite 6 + Tailwind v4 + Vitest 前端
│   └── src-tauri/                     Tauri v2 Windows 桌面壳（独立 Cargo workspace）
├── packaging/nsis/installer-hooks.nsh NSIS 进程关闭、PATH 维护、ACL 恢复与可选清空钩子
├── scripts/                           一行式安装/卸载脚本（ps1 + sh）
├── skills/boottime/SKILL.md           配套 `boottime --mcp` 的 Agent Skill
├── GLOSSARY.md & docs/adr/            领域词汇表与架构决策记录
└── src/BootTime/, tests/, build.ps1   旧版 PowerShell v2 模块（暂留参考）
```

### 本地验证命令

```sh
# Rust 核心、存储、Windows 辅助逻辑、CLI 与 MCP
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Shell 脚本语法检查
sh -n scripts/install.sh scripts/uninstall.sh

# 桌面端前端（非 Tauri 环境自动运行交互式演示模式）
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build
```

## CI 与发布流程

- **[.github/workflows/ci.yml](.github/workflows/ci.yml)**（每次 push / PR 到 `main` 自动运行）：
  - `ubuntu-latest`：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace`、`sh -n`/`bash -n`，以及前端 `pnpm typecheck`、`pnpm test`、`pnpm build`。
  - `windows-latest`：Rust clippy 与测试、`scripts/*.ps1` PowerShell 语法解析检查、前端构建测试，以及 Tauri crate 的 `fmt` / `clippy` / `test`。
- **[.github/workflows/release.yml](.github/workflows/release.yml)**（推送 `v*` 标签或手动 `workflow_dispatch` 触发）：
  - 构建 Windows `x64` / `arm64` 的 `boottime.exe` 并自动暂存打包进 NSIS 安装包资源目录。
  - 输出 `BootTime_<ver>_<arch>-cli.zip`、`BootTime_<ver>_<arch>-portable.zip` 与 `BootTime_<ver>_<arch>-setup.exe`。
  - 自动生成 `SHA256SUMS.txt` 并发布至 GitHub Releases。

## 旧版 PowerShell v2

原 PowerShell 7 模块仍保留在 `src/BootTime/`、`tests/` 和 `build.ps1` 中作为迁移参考；后续新功能与发布均基于 Rust / Tauri v3 工作区。

## 许可证

[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) © 2026 Jiaze Xiao。本许可证为自定义协议（非标准 MIT），明确排除 Anthropic, PBC 及其关联方获取授权。
