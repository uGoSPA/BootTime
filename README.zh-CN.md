# BootTime

[English](README.md)

`boottime` 是一个 PowerShell 7 命令，用来查看 Windows 开机花了多长时间。它读取 Windows 自己为开机性能诊断记录的
数据，所以不需要安装服务，也不会在开机时运行任何东西。

```text
PS> boottime -c 3 -a 5
本次开机时刻：2026-12-20 01:32:20
本次 BIOS 用时：3.0 秒

开机时刻          进桌面前(秒) 进桌面后(秒) 总计(秒) 启动项数
--------          ------------ ------------ -------- --------
2026-12-20 01:32          27.0         48.2     75.2        6
2026-12-20 01:13          27.2         26.3     53.5        7
2026-12-20 00:17          31.3         27.5     58.8        6
平均（最近 5 次）         29.3         34.1     63.3      6.6
```

- 最近一次开机、最近 *N* 次开机，以及（或）最近 *N* 次的平均值。
- `-v` 列出每次开机的启动项，按 **桌面出现前** 和 **桌面出现后** 分开。
- 根据 Windows 显示语言输出中文或英文。
- 只读：只读取事件日志、一个注册表值和一个 CIM 属性。

## 目录

- [运行要求](#运行要求)
- [安装](#安装)
- [用法](#用法)
- [看懂输出](#看懂输出)
- [工作原理](#工作原理)
- [局限](#局限)
- [开发](#开发)

## 运行要求

- Windows 10 或 11。
- PowerShell 7.0 或更新版本（`pwsh`）。不支持 Windows PowerShell 5.1。
- 能读取事件日志 `Microsoft-Windows-Diagnostics-Performance/Operational`。

  这个日志默认只有管理员和系统账户能读，所以在普通（非管理员）窗口里 `boottime` 会提示读不到开机记录。
  可以用管理员身份运行，也可以在 **管理员** PowerShell 窗口里给自己的账户开一次只读权限：

  ```powershell
  $log  = 'Microsoft-Windows-Diagnostics-Performance/Operational'
  $sid  = 'S-1-5-21-...'   # 要运行 boottime 的账户；用 whoami /user 查看
  $sddl = (Get-WinEvent -ListLog $log).SecurityDescriptor
  $sddl | Set-Content "$HOME\boottime-log-acl-backup.txt"   # 留着这个文件，撤销时要用
  wevtutil sl $log "/ca:$sddl(A;;0x1;;;$sid)"
  ```

  `0x1` 表示只读。要撤销，同样在管理员窗口里把保存的权限写回去：

  ```powershell
  wevtutil sl Microsoft-Windows-Diagnostics-Performance/Operational "/ca:$(Get-Content "$HOME\boottime-log-acl-backup.txt")"
  ```

  另一个日志 `Microsoft-Windows-Shell-Core/Operational`（只有 `-v` 会用到）默认允许交互登录的用户读取。

## 安装

两种方式 **选一种**。两种同时用会加载两份模块，后加载的那份生效。

### A. 安装成普通模块

```powershell
pwsh -NoProfile -File ./build.ps1 Install
```

它把 `src/BootTime` 复制到你的用户模块目录（`<文档>\PowerShell\Modules\BootTime\<版本>`）。之后在任何新开的
PowerShell 7 窗口里直接输入 `boottime` 就能用：第一次用到这个命令时 PowerShell 会自动加载模块。
用 `./build.ps1 Uninstall` 卸载。

### B. 直接从源码目录加载（开发时用）

在 PowerShell 配置文件（`notepad $PROFILE`）里加一行：

```powershell
Import-Module 'E:\OneDrive\Projects\boottime\src\BootTime\BootTime.psd1'
```

这样每个新窗口用的都是当前源码，改了代码不用重新安装就生效。

## 用法

```text
Get-BootTime [[-Count] <int>] [-Average <int>] [-Help] [-Verbose]
```

`boottime` 是 `Get-BootTime` 的别名。

| 参数 | 简写 | 含义 |
| --- | --- | --- |
| `-Count N` | `-c` | 列出最近 *N* 次开机（1–1000）。默认 1。 |
| `-Average N` | `-a` | 加一行最近 *N* 次开机的平均值（1–1000）。不带 `-Count` 时只显示平均值这一行。 |
| `-Verbose` | `-v` | 同时列出每次开机的启动项，分桌面出现前和出现后。 |
| `-Help` | `-h` | 用输出语言显示简短用法，然后退出。 |

```powershell
boottime                # 最近一次开机
boottime -c 5           # 最近 5 次开机
boottime -a 10          # 只显示最近 10 次的平均值
boottime -c 5 -a 10     # 最近 5 次，加上最近 10 次的平均值
boottime -v             # 最近一次开机和它的启动项
boottime -c 3 -v        # 最近 3 次开机，每次都列出启动项
Get-Help Get-BootTime -Full
```

输出语言跟随 Windows 显示语言：任何 `zh-*` 语言输出中文，其他语言一律英文。

## 看懂输出

### 表头上方

| 行 | 来源 |
| --- | --- |
| 本次开机时刻 | `Win32_OperatingSystem.LastBootUpTime`。 |
| 本次 BIOS 用时 | 上次开机的固件（BIOS/UEFI 自检）用时，来自 `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power` 下的 `FwPOSTTime`，就是任务管理器里的“上次 BIOS 所用时间”。Windows 没有记录时这一行不显示。 |
| 提示：本次开机的记录还没生成 | Windows 要等开机完成、系统空闲下来后才写这次开机的记录。在那之前，表格从上一次开机开始。 |

### 各列

| 列 | 事件 100 字段 | 含义 |
| --- | --- | --- |
| 开机时刻 | `BootStartTime` | 开机开始的时刻（内核启动，固件之后）。 |
| 进桌面前(秒) | `MainPathBootTime` | 从开机开始到桌面出现。再加上 BIOS 用时，大致就是从按下开机键到桌面出现的时间。 |
| 进桌面后(秒) | `BootPostBootTime` | 从桌面出现到系统空闲下来（启动项和服务加载完）。 |
| 总计(秒) | `BootTime` | 上面两项之和。 |
| 启动项数 | `BootNumStartupApps` | Windows 统计的登录启动应用个数。Windows 不保存名单，所以可能和 `-v` 列出的命令数不同。 |

平均值这一行是所选几次开机各列的平均。记录比要求的次数少时，会提示实际用了几次。

### 启动项（`-v`）

每次开机分三部分，以桌面出现的时刻（开机时刻 + 进桌面前耗时）为界：

```text
▶ 2026-12-20 01:32 这次开机（桌面出现于 01:32:47）
【桌面出现前】
登录时 Run 注册表项启动的命令：
  没有。Run 项命令是桌面程序在桌面出现之后才启动的。
拖慢开机的系统组件（驱动、服务、组策略等，Windows 开机性能事件）：

类型 名称                    总耗时(秒) 拖慢(秒)
---- ----                    ---------- --------
驱动 Vanguard (vgk.sys)             3.0      1.5
服务 Print Spooler (Spooler)        2.4      1.2

【桌面出现后】
登录时 Run 注册表项启动的命令（01:32:46 那次登录）：

启动命令                                                           桌面后(秒) 耗时(秒)
--------                                                           ---------- --------
C:\Program Files\Realtek\Audio\RtkAudUService64.exe -background           0.1      0.3
vgtray.exe                                                                0.6      0.3

【分不清前后】
拖慢开机的应用（Windows 没有记录它们的开始时间，分不清在桌面出现前还是后）：

类型     名称                                                 总耗时(秒) 拖慢(秒)
----     ----                                                 ---------- --------
应用     Microsoft Defender Antimalware Service (MsMpEng.exe)       45.1     40.1
后台预读 BgPrefetch                                                  9.0      8.0
```

- **Run 项命令** 是登录时从 `Run`/`RunOnce` 注册表项启动的程序。“桌面后”是命令在桌面出现后多少秒开始启动；
  “耗时”是登录程序启动它所用的时间，不是程序完全就绪的时间。日志里没有对应的“命令执行完毕”事件时，“耗时”显示 `?`。
- **拖慢开机的项目** 是 Windows 自己报告的拖慢开机的组件。“总耗时”是这一项用了多久，“拖慢”是它让开机慢了多少。
  驱动、服务、核心系统初始化、预读、组策略、设备和会话管理器都在桌面出现前运行。应用和后台预读 Windows 不记录开始
  时间，所以单独列出。列在那里的应用可能只是恰好在开机期间忙碌（比如病毒扫描、编辑器的搜索进程），不一定是启动项。
- 命令列表只来自 `Run`/`RunOnce` 注册表项的事件。计划任务、服务启动的程序不会出现在里面；“启动”文件夹里的快捷方式没有测试过。
- 日志无法证明某次开机有哪些命令时（日志被清空或已经滚动覆盖了那次开机、开机登录的是别的账户、同时有多次登录等），
  会写明原因，而不是说“没有”。

## 工作原理

| 数据 | 来源 |
| --- | --- |
| 开机耗时 | `Microsoft-Windows-Diagnostics-Performance/Operational`，事件 100 |
| 拖慢开机的项目 | 同一日志，事件 101–110（应用、驱动、服务、核心系统、预读、后台预读、计算机策略、用户策略、设备、会话管理器） |
| 登录锚点 | `Microsoft-Windows-Shell-Core/Operational`，任务为 `AllLogonTasks` 的事件 62170 |
| Run 项命令 | 同一日志，事件 9707（命令开始）和 9708（命令完成）；9705/9706 标记 Run 项处理的开始和结束，忽略 |
| 开机时刻、BIOS 用时、当前用户 | `Win32_OperatingSystem`、注册表值 `FwPOSTTime`、当前 Windows 身份 |

为了把 Run 项命令归到某次开机，`-v` 先找出 **开机那次登录**：Explorer 每次登录写一条 62170 事件，它必须落在开机
时刻与“桌面出现 + 登录等待时间 + 30 秒”之间。只有这次登录的事件才算：同一账户，从这次登录到这个账户的下一次登录
或下一次开机为止。启动 `WOW6432Node` 项的 32 位辅助进程，在主进程最后一条事件后 30 秒内的也算进去。所以同一次开机
里后来的注销重登、切换用户不计入命令，只提一句。全部逻辑在
[Resolve-BtStartup.ps1](src/BootTime/Private/Resolve-BtStartup.ps1)。

## 局限

- **日志保留时间。** 两个日志都是 1 MB 的循环日志，能回溯多久取决于写入有多频繁。在开发用的电脑上，
  Diagnostics-Performance 日志保存了大约七个月的开机（324 次），而写入频繁得多的 Shell-Core 日志只有大约三天。
  `-c` 和 `-a` 能用到前一个日志里所有的开机；`-v` 无法列出比 Shell-Core 日志更早的开机的命令，会明确说明。
- **按类型归类。** Windows 记录拖慢开机的项目时没有开始时间，所以它们按类型归到桌面出现前或后，而不是按时刻比较。
- **中文表格的显示宽度。** 表格按字符数对齐。多数终端里中文字符占两格宽，所以中文表格可能看起来稍微不齐。

## 开发

### 项目结构

```text
boottime/
├── build.ps1                     构建脚本：Bootstrap、Analyze、Test、Check、Install、Uninstall、Clean
├── PSScriptAnalyzerSettings.psd1 代码检查规则（build.ps1 和 VS Code 共用）
├── src/BootTime/
│   ├── BootTime.psd1             模块清单
│   ├── BootTime.psm1             先加载 Private/ 再加载 Public/，开启严格模式
│   ├── Public/Get-BootTime.ps1   命令本身（帮助、参数、输出）
│   ├── Private/                  每个文件一个函数：读取、解析、归属判断、表格输出
│   ├── en-US/                    英文文本
│   └── zh-CN/                    中文文本
└── tests/
    ├── Fixtures/
    │   ├── FakeEventLog.ps1      生成假的事件记录和假的 Get-WinEvent
    │   └── Scenarios.ps1         26 个命名的假“世界”（开机历史、登录、损坏的日志……）
    ├── Harness/Show-Scenario.ps1 用某个场景运行真正的命令，供肉眼检查
    ├── TestHelpers.ps1           Pester 共用的辅助函数（运行场景、捕获输出、查找段落）
    ├── Unit/                     私有函数的单元测试
    └── Scenarios/                Get-BootTime 在每个场景下的端到端测试，中英文各一遍
```

`src` 里除了四个小接口之外不直接读系统，测试会把这四个都替换掉：`Get-WinEvent`、`Get-BtLastBootTime`、
`Get-BtFirmwareTime` 和 `Get-BtCurrentUserSid`。

### 准备

- PowerShell 7。
- [Pester](https://pester.dev) 6 和 [PSScriptAnalyzer](https://github.com/PowerShell/PSScriptAnalyzer)。用下面的命令为当前用户安装：

  ```powershell
  pwsh -NoProfile -File ./build.ps1 Bootstrap
  ```

Windows 自带 Pester 3.4，跑不了这些测试。请在新会话（`pwsh -NoProfile`）里运行构建，避免先加载了旧版本；
如果已经加载了旧版本，构建会停下来并说明原因。

### 构建任务

```powershell
pwsh -NoProfile -File ./build.ps1                    # Check：Analyze + Test（默认）
pwsh -NoProfile -File ./build.ps1 Analyze            # 检查清单 + PSScriptAnalyzer
pwsh -NoProfile -File ./build.ps1 Test -Output Detailed
pwsh -NoProfile -File ./build.ps1 Check, Install
pwsh -NoProfile -File ./build.ps1 Clean              # 删除 out/
```

- **Analyze** 检查模块清单，检查 `FunctionsToExport` 和 `Public/` 里的文件是否一致，再对 `src`、`tests` 和
  `build.ps1` 运行 PSScriptAnalyzer。有任何问题构建就失败。
- **Test** 带代码覆盖率运行全部测试，输出 `out/testResults.xml`（NUnit）和 `out/coverage.xml`（JaCoCo）。
  有测试失败或覆盖率低于 95 % 时构建失败。

### 测试

- `tests/Unit`：单独测试私有函数（事件解析、命令配对、开机与登录的归属、平均值、表格和段落输出、资源文件）。
- `tests/Scenarios`：在每个假世界里端到端运行 `Get-BootTime`，中英文各一遍。期望的文字取自资源文件，所以测试检查的是
  逻辑和排版，不把任何译文写死。

开发时只跑一个文件：

```powershell
pwsh -NoProfile -Command "Import-Module Pester -MinimumVersion 6.0; Invoke-Pester ./tests/Unit/Resolve-BtStartup.Tests.ps1 -Output Detailed"
```

### Harness：看某个场景的真实输出

```powershell
./tests/Harness/Show-Scenario.ps1 -List                                  # 列出所有场景
./tests/Harness/Show-Scenario.ps1 typical                                # 用你当前的语言显示
./tests/Harness/Show-Scenario.ps1 typical -Culture zh-CN
./tests/Harness/Show-Scenario.ps1 history -Arguments @{ Count = 3; Average = 5 }
```

Harness 从 `src` 导入模块，把四个接口换成按场景作答的假实现，然后打印命令真正的彩色输出。结束后卸载模块，并重新
导入之前已经加载的 BootTime。

要加一个场景，在 [tests/Fixtures/Scenarios.ps1](tests/Fixtures/Scenarios.ps1) 的 `Get-BtScenario` 里加一项。
场景测试会自动用上它，在中英文下检查：只输出到主机、没有意料之外的警告、带 `-Verbose` 的场景以说明文字结尾。
具体的断言加到 [tests/Scenarios/Get-BootTime.Tests.ps1](tests/Scenarios/Get-BootTime.Tests.ps1)。

### 文本和语言

所有给用户看的文字都在 `src/BootTime/<语言>/BootTime.Resources.psd1`。两个文件的键必须相同，每条文字里的 `{n}`
占位符也必须相同，测试会检查。`Get-BtText` 把所有 `zh*` 语言对应到 `zh-CN`，其他都对应到 `en-US`。要加一种语言，
新增一个资源目录并扩展这个对应关系。

### 约定

- 每个文件一个函数，文件名就是函数名；私有函数的名词带 `Bt` 前缀。
- PowerShell 文件使用 **带 BOM 的** UTF-8 和 CRLF 换行。没有 BOM 时 Windows PowerShell 会把中文按 ANSI 读取，
  PSScriptAnalyzer 也会报警（`PSUseBOMForUnicodeEncodedFile`）。`.editorconfig`、`.gitattributes` 和
  `.vscode/settings.json` 会保持这一点。
- 模块在 `Set-StrictMode -Version 3.0` 下运行。
- 使用 `Write-Host` 是有意的：这个命令输出的是彩色控制台报告，不是给管道用的数据，所以关闭了 `PSAvoidUsingWriteHost`。

版本历史见 [CHANGELOG.md](CHANGELOG.md)。
