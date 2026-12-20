# BootTime 测试

[English](README.md) · [返回项目说明](../README.zh-CN.md)

测试让 `Get-BootTime` 读假的事件日志，从不读取真实的日志、注册表或 CIM，所以在任何电脑上结果都一样。

## 目录结构

```text
tests/
├── Fixtures/
│   ├── FakeEventLog.ps1      生成假的事件记录和假的 Get-WinEvent
│   └── Scenarios.ps1         26 个命名的假“世界”（开机历史、登录、损坏的日志……）
├── Harness/Show-Scenario.ps1 用某个场景运行真正的命令，供肉眼检查
├── TestHelpers.ps1           Pester 共用的辅助函数（运行场景、捕获输出、查找段落）
├── Unit/                     私有函数的单元测试
│   ├── Get-BtRunCommand.Tests.ps1
│   ├── Output.Tests.ps1
│   ├── Parsing.Tests.ps1
│   ├── Resolve-BtStartup.Tests.ps1
│   ├── Resources.Tests.ps1
│   ├── SystemAccess.Tests.ps1
│   └── Update.Tests.ps1
└── Scenarios/
    └── Get-BootTime.Tests.ps1 Get-BootTime 在每个场景下的端到端测试，中英文各一遍
```

- `Unit`：单独测试私有函数（事件解析、命令配对、开机与登录的归属、平均值、表格和段落输出、资源文件、`-Update` 的下载和安装）。
- `Scenarios`：在每个假世界里端到端运行 `Get-BootTime`，中英文各一遍。期望的文字取自资源文件，所以测试检查的是
  逻辑和排版，不把任何译文写死。

`src` 里除了四个小接口之外不直接读系统，测试会把这四个都替换掉：`Get-WinEvent`、`Get-BtLastBootTime`、
`Get-BtFirmwareTime` 和 `Get-BtCurrentUserSid`。只有 `-Update` 会联网；它的测试模拟了 `Invoke-RestMethod` 和
`Invoke-WebRequest`，并安装到临时目录（`$TestDrive`），所以没有任何测试会访问网络或改动真正的模块目录。

## 运行测试

测试需要 Pester 6。在仓库根目录用 `pwsh -NoProfile -File ./build.ps1 Bootstrap` 安装它（以及 PSScriptAnalyzer）。
Windows 自带 Pester 3.4，跑不了这些测试，所以请在用 `pwsh -NoProfile` 新开的会话里运行。

带代码覆盖率运行全部测试（覆盖率低于 95 % 时构建失败）：

```powershell
pwsh -NoProfile -File ./build.ps1 Test
pwsh -NoProfile -File ./build.ps1 Test -Output Detailed   # 列出每一个测试
```

开发时只跑一个文件：

```powershell
pwsh -NoProfile -Command "Import-Module Pester -MinimumVersion 6.0; Invoke-Pester ./tests/Unit/Resolve-BtStartup.Tests.ps1 -Output Detailed"
```

## Harness：看某个场景的真实输出

```powershell
./tests/Harness/Show-Scenario.ps1 -List                                  # 列出所有场景
./tests/Harness/Show-Scenario.ps1 typical                                # 用你当前的语言显示
./tests/Harness/Show-Scenario.ps1 typical -Culture zh-CN
./tests/Harness/Show-Scenario.ps1 history -Arguments @{ Count = 3; Average = 5 }
```

Harness 从 `src` 导入模块，把四个接口换成按场景作答的假实现，然后打印命令真正的彩色输出。结束后卸载模块，并重新
导入之前已经加载的 BootTime。

## 新增场景

在 [Fixtures/Scenarios.ps1](Fixtures/Scenarios.ps1) 的 `Get-BtScenario` 里加一项。场景测试会自动用上它，在中英文下
检查：只输出到主机、没有意料之外的警告、带 `-Verbose` 的场景以说明文字结尾。具体的断言加到
[Scenarios/Get-BootTime.Tests.ps1](Scenarios/Get-BootTime.Tests.ps1)。
