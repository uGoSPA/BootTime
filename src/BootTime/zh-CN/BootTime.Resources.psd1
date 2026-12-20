# BootTime 的中文文本。键必须与 en-US\BootTime.Resources.psd1 一致（测试会检查）。
@{
    NoEvents      = '没有读到开机记录。可能是当前账户没有读取该日志的权限，或日志已被清空。'
    ReadFailed    = '读取开机记录失败：{0}'
    LastBoot      = '本次开机时刻：{0:yyyy-MM-dd HH:mm:ss}'
    Bios          = '本次 BIOS 用时：{0:N1} 秒'
    Pending       = '提示：本次开机的记录还没生成（要等开机完成、系统空闲一段时间后才写入）。'
    TooFew        = '只找到 {0} 条记录，平均值按 {0} 次计算。'
    AvgLabel      = '平均（最近 {0} 次）'
    ColStart      = '开机时刻'
    ColMain       = '进桌面前(秒)'
    ColPost       = '进桌面后(秒)'
    ColTotal      = '总计(秒)'
    ColApps       = '启动项数'
    VHeader       = '▶ {0:yyyy-MM-dd HH:mm} 这次开机'
    VHeaderAt     = '▶ {0:yyyy-MM-dd HH:mm} 这次开机（桌面出现于 {1:HH:mm:ss}）'
    PreTitle      = '【桌面出现前】'
    PostTitle     = '【桌面出现后】'
    UnkTitle      = '【分不清前后】'
    RunTitle      = '登录时 Run 注册表项启动的命令：'
    RunTitleAt    = '登录时 Run 注册表项启动的命令（{0:HH:mm:ss} 那次登录）：'
    SlowTitle     = '拖慢开机的系统组件（驱动、服务、组策略等，Windows 开机性能事件）：'
    SlowApp       = '拖慢开机的应用（Windows 没有记录它们的开始时间，分不清在桌面出现前还是后）：'
    NoRun         = '  没有。Run 项命令是桌面程序在桌面出现之后才启动的。'
    NoRunPost     = '  没有。这次登录没有启动 Run 项命令。'
    NoRunOld      = '  这次开机早于日志保存范围（日志里最早的记录是 {0:yyyy-MM-dd HH:mm}），无法确认它的启动命令，不列出。'
    NoRunLog      = '  读取不到 Shell-Core 日志（没有权限或日志是空的），无法列出启动命令。'
    NoBoot        = '  这条开机记录里没有开机起始时刻，无法对应到登录记录，不列出。'
    NoSession     = '  日志里没有找到这次开机桌面出现时的登录记录（日志可能被清空或丢了事件），无法确认有没有，不列出。'
    LateOnly      = '  日志里没有这次开机桌面出现时的登录记录，只有 {0:HH:mm:ss} 一次后来的登录（注销后重新登录或切换用户），那不是开机时的登录，不列出。'
    Ambiguous     = '  桌面出现前后有 {0} 次登录（{1}），分不清哪一次是开机时的登录，不列出。'
    OtherUser     = '  开机时登录的是另一个账户（{0:HH:mm:ss} 登录），不列出别的账户的启动命令。'
    Later         = '  这次开机后来还有 {0} 次登录（注销后重新登录或切换用户），它们启动的命令不算在内。'
    NoSlow        = '  没有记录到拖慢开机的项目。'
    ListSeparator = '、'
    ColCmd        = '启动命令'
    ColAfter      = '桌面后(秒)'
    ColTook       = '耗时(秒)'
    ColKind       = '类型'
    ColName       = '名称'
    ColSlowTot    = '总耗时(秒)'
    ColDelay      = '拖慢(秒)'
    Kinds         = @{
        101 = '应用'
        102 = '驱动'
        103 = '服务'
        104 = '系统核心'
        105 = '预读'
        106 = '后台预读'
        107 = '计算机策略'
        108 = '用户策略'
        109 = '设备'
        110 = '会话管理器'
    }
    Footnote      = '说明：以桌面出现的时刻（开机起点 + 进桌面前耗时）为界分成前后两部分。登录时的 Run 项命令由桌面程序在桌面出现之后才启动，所以“桌面出现前”通常没有；“桌面出现后”只列这次开机时那次登录（当前账户）启动的命令，后来注销重登、切换用户启动的不算；日志对不上时写明原因，不下“没有”的结论。“桌面后”是命令在桌面出现后多少秒开始启动，“耗时”是登录程序启动它所用的时间，不是程序完全就绪的时间。拖慢开机的项目来自 Windows 的开机性能事件，系统没有记录每一项的开始时间：驱动、服务、核心初始化、预读、组策略、设备、会话管理器属于桌面出现前的系统启动阶段；应用和后台预读分不清前后，单独列出。“启动项数”是 Windows 自己统计的登录启动应用个数，没有具体名单，可能和上面列出的命令数不同。'
    VersionText     = 'boottime 版本 {0}'
    UpdNotInstalled = '当前的 boottime 是从 {0} 加载的，不是安装版，所以没有改动。要更新 git 仓库，请在仓库里运行 git pull。'
    UpdChecking     = '正在 GitHub 上查询 {0} 的最新版本……'
    UpdCheckFailed  = '无法从 GitHub 获取最新版本：{0}'
    UpdBadTag       = '最新版本的标签是 {0}，不是版本号；没有做任何改动。'
    UpdUpToDate     = 'boottime {0} 已是最新版本（GitHub 上的最新版本：{1}）。'
    UpdDownloading  = '正在下载并安装 boottime {0}……'
    UpdBadPackage   = '版本 {0} 的压缩包里没有 BootTime {1}'
    UpdFailed       = '升级失败：{0}。已安装的 boottime {1} 没有变。'
    UpdOldLeft      = '无法删除旧版本 {0}：{1}'
    UpdDone         = '已把 boottime 从 {0} 升级到 {1}。'
    UpdReloadFailed = '无法在当前窗口切换到新版本（{0}）。请新开一个 PowerShell 窗口使用。'
    # {0} 是模块版本号，{1} 是项目链接。
    Help          = @(
        '用法：boottime [参数]',
        '',
        'BootTime v{0}：查看 Windows 开机耗时，数据来自系统自带的事件日志。',
        '',
        '参数：',
        '  -c, -Count <N>      列出最近 N 次开机（1-1000，默认 1）。',
        '  -a, -Average <N>    加一行最近 N 次开机的平均值（1-1000）；不带 -c 时只显示平均值。',
        '  -v, -Verbose        同时列出每次开机的启动项，分桌面出现前、后。',
        '  -h, -Help           显示这份帮助。',
        '      -Version        显示 boottime 的版本号。',
        '',
        '维护：',
        '      -Update         把 boottime 升级到 GitHub 上的最新版本。',
        '',
        '表格各列：',
        '  进桌面前            从开机（内核启动）到桌面出现的时间。',
        '  进桌面后            桌面出现之后到系统空闲下来的时间。',
        '  总计                以上两项之和。',
        '  启动项数            Windows 统计的登录启动应用个数（没有具体名单）。',
        '',
        '运行 "Get-Help Get-BootTime -Full" 查看完整说明（英文）。',
        '',
        '更多帮助：{1}'
    )
}
