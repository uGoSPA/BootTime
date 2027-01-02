import type {
  AclStatus,
  BootDegradationInfo,
  BootRecord,
  ChangeBaseline,
  CurrentBootInfo,
  SlowdownItem,
  StartupAttribution,
  StartupInventory,
  StartupItem,
  StartupSourceResult,
} from '../types/boottime';

export const MCP_READ_ONLY_TOOLS: string[] = [
  'get_boot_overview',
  'list_boots',
  'get_boot_detail',
  'compare_boots',
  'get_slowdown_ranking',
  'list_startup_items',
  'list_change_history',
];

export const DEMO_DB_PATH = 'C:\\Users\\demo\\AppData\\Local\\BootTime\\boottime.db';
export const DEMO_LOG_PATH = 'C:\\Users\\demo\\AppData\\Local\\BootTime\\logs\\boottime.log';

export const DEMO_CURRENT_BOOT: CurrentBootInfo = {
  last_boot_utc: '2026-12-29T18:10:00.000Z',
  firmware_ms: 8420,
  current_user_sid: 'S-1-5-21-3194028812-4091827361-1029384756-1001',
};

export const DEMO_INITIAL_ACL: AclStatus = {
  state: 'not_granted',
  backup_exists: false,
  message: 'Read access to Microsoft-Windows-Diagnostics-Performance/Operational is not yet configured.',
};

interface SeedBootSpec {
  id: string;
  start: string;
  type: 'cold' | 'fast_startup';
  degraded: boolean;
  degradation?: BootDegradationInfo | null;
  fw: number;
  kernel: number;
  driver: number;
  devices: number;
  prefetch: number;
  smss: number;
  winlogon: number;
  explorer: number;
  shell: number;
  post: number;
  logonWait: number;
  apps: number;
}

const BOOT_SPECS: SeedBootSpec[] = [
  // Before Baseline 1 (OneDrive enabled, Adobe CC enabled)
  {
    id: '2026-12-16T08:02:14.000Z',
    start: '2026-12-16T08:02:14.000Z',
    type: 'cold',
    degraded: true,
    degradation: {
      delta_ms: 9240,
      is_step: true,
      is_gradual: false,
      root_cause_identified: true,
    },
    fw: 8610,
    kernel: 1920,
    driver: 2840,
    devices: 1580,
    prefetch: 920,
    smss: 1640,
    winlogon: 3820,
    explorer: 2640,
    shell: 2180,
    post: 21400,
    logonWait: 1200,
    apps: 11,
  },
  {
    id: '2026-12-17T08:11:40.000Z',
    start: '2026-12-17T08:11:40.000Z',
    type: 'fast_startup',
    degraded: true,
    degradation: {
      delta_ms: 6850,
      is_step: false,
      is_gradual: true,
      root_cause_identified: true,
    },
    fw: 8290,
    kernel: 1140,
    driver: 1790,
    devices: 1120,
    prefetch: 680,
    smss: 1180,
    winlogon: 2890,
    explorer: 2150,
    shell: 1960,
    post: 19800,
    logonWait: 900,
    apps: 11,
  },
  {
    id: '2026-12-18T08:05:09.000Z',
    start: '2026-12-18T08:05:09.000Z',
    type: 'cold',
    degraded: true,
    degradation: {
      delta_ms: 11420,
      is_step: true,
      is_gradual: true,
      root_cause_identified: true,
    },
    fw: 8740,
    kernel: 1980,
    driver: 2910,
    devices: 1640,
    prefetch: 960,
    smss: 1710,
    winlogon: 3910,
    explorer: 2720,
    shell: 2240,
    post: 22100,
    logonWait: 1450,
    apps: 11,
  },
  {
    id: '2026-12-19T09:18:22.000Z',
    start: '2026-12-19T09:18:22.000Z',
    type: 'fast_startup',
    degraded: false,
    fw: 8360,
    kernel: 1180,
    driver: 1850,
    devices: 1090,
    prefetch: 710,
    smss: 1210,
    winlogon: 2950,
    explorer: 2190,
    shell: 1890,
    post: 18900,
    logonWait: 820,
    apps: 11,
  },
  // --- Change Baseline 1: 2026-12-20T10:00:00Z — Disabled OneDrive (saves ~6.4s post-boot!) ---
  {
    id: '2026-12-20T19:42:11.000Z',
    start: '2026-12-20T19:42:11.000Z',
    type: 'cold',
    degraded: false,
    fw: 8510,
    kernel: 1890,
    driver: 2780,
    devices: 1510,
    prefetch: 890,
    smss: 1590,
    winlogon: 3560,
    explorer: 2380,
    shell: 1720,
    post: 14900,
    logonWait: 1050,
    apps: 10,
  },
  {
    id: '2026-12-21T08:15:33.000Z',
    start: '2026-12-21T08:15:33.000Z',
    type: 'fast_startup',
    degraded: false,
    fw: 8240,
    kernel: 1090,
    driver: 1710,
    devices: 1040,
    prefetch: 640,
    smss: 1150,
    winlogon: 2740,
    explorer: 1980,
    shell: 1510,
    post: 13200,
    logonWait: 780,
    apps: 10,
  },
  {
    id: '2026-12-22T08:09:45.000Z',
    start: '2026-12-22T08:09:45.000Z',
    type: 'cold',
    degraded: false,
    fw: 8580,
    kernel: 1910,
    driver: 2810,
    devices: 1530,
    prefetch: 910,
    smss: 1620,
    winlogon: 3620,
    explorer: 2410,
    shell: 1690,
    post: 14650,
    logonWait: 1120,
    apps: 10,
  },
  {
    id: '2026-12-23T08:22:01.000Z',
    start: '2026-12-23T08:22:01.000Z',
    type: 'fast_startup',
    degraded: false,
    fw: 8310,
    kernel: 1120,
    driver: 1740,
    devices: 1060,
    prefetch: 660,
    smss: 1170,
    winlogon: 2790,
    explorer: 2010,
    shell: 1480,
    post: 13850,
    logonWait: 840,
    apps: 10,
  },
  // --- Change Baseline 2: 2026-12-24T12:00:00Z — Disabled Adobe Creative Cloud (saves ~2.3s post-boot!) ---
  {
    id: '2026-12-25T10:14:28.000Z',
    start: '2026-12-25T10:14:28.000Z',
    type: 'cold',
    degraded: false,
    fw: 8490,
    kernel: 1860,
    driver: 2740,
    devices: 1490,
    prefetch: 870,
    smss: 1540,
    winlogon: 3420,
    explorer: 2210,
    shell: 1460,
    post: 12100,
    logonWait: 950,
    apps: 9,
  },
  {
    id: '2026-12-26T09:04:12.000Z',
    start: '2026-12-26T09:04:12.000Z',
    type: 'fast_startup',
    degraded: false,
    fw: 8220,
    kernel: 1060,
    driver: 1680,
    devices: 1010,
    prefetch: 620,
    smss: 1110,
    winlogon: 2630,
    explorer: 1870,
    shell: 1290,
    post: 11150,
    logonWait: 740,
    apps: 9,
  },
  {
    id: '2026-12-27T08:30:55.000Z',
    start: '2026-12-27T08:30:55.000Z',
    type: 'cold',
    degraded: false,
    fw: 8460,
    kernel: 1850,
    driver: 2710,
    devices: 1470,
    prefetch: 860,
    smss: 1520,
    winlogon: 3390,
    explorer: 2180,
    shell: 1420,
    post: 11920,
    logonWait: 910,
    apps: 9,
  },
  {
    id: '2026-12-28T08:19:03.000Z',
    start: '2026-12-28T08:19:03.000Z',
    type: 'fast_startup',
    degraded: false,
    fw: 8340,
    kernel: 1080,
    driver: 1690,
    devices: 1030,
    prefetch: 630,
    smss: 1130,
    winlogon: 2650,
    explorer: 1890,
    shell: 1310,
    post: 11380,
    logonWait: 760,
    apps: 9,
  },
];

function makeBootRecord(spec: SeedBootSpec): BootRecord {
  const mainPath =
    spec.kernel +
    spec.driver +
    spec.devices +
    spec.prefetch +
    spec.smss +
    spec.winlogon +
    spec.explorer +
    spec.shell;
  const total = mainPath + spec.post;
  const recorded = new Date(new Date(spec.start).getTime() + total + 120_000).toISOString();
  return {
    boot_id: spec.id,
    boot_start_utc: spec.start,
    recorded_at_utc: recorded,
    start_known: true,
    boot_start_raw: spec.start,
    boot_type: spec.type,
    is_degraded: spec.degraded,
    degradation: spec.degraded ? (spec.degradation ?? null) : null,
    firmware_ms: spec.fw,
    phases: {
      firmware_ms: spec.fw,
      hiber_read_ms: null,
      kernel_init_ms: spec.kernel,
      driver_init_ms: spec.driver,
      devices_init_ms: spec.devices,
      prefetch_init_ms: spec.prefetch,
      smss_init_ms: spec.smss,
      winlogon_init_ms: spec.winlogon,
      explorer_init_ms: spec.explorer,
      shell_startup_ms: spec.shell,
      main_path_ms: mainPath,
      post_boot_ms: spec.post,
      total_ms: total,
      user_logon_wait_ms: spec.logonWait,
    },
    startup_apps_count: spec.apps,
  };
}

export const DEMO_BOOTS: BootRecord[] = BOOT_SPECS.map(makeBootRecord);

export function buildDemoSlowdowns(): Record<string, SlowdownItem[]> {
  const map: Record<string, SlowdownItem[]> = {};
  for (let idx = 0; idx < BOOT_SPECS.length; idx++) {
    const spec = BOOT_SPECS[idx];
    const items: SlowdownItem[] = [
      {
        boot_start_raw: spec.start,
        event_id: 102,
        kind: 'driver',
        placement: 'before_desktop',
        name: 'nvlddmkm.sys',
        friendly_name: 'NVIDIA Windows Kernel Mode Driver',
        display_name: 'NVIDIA Display Driver (nvlddmkm.sys)',
        total_ms: 1480 + (idx % 3) * 140,
        degradation_ms: 620 + (idx % 4) * 95,
      },
      {
        boot_start_raw: spec.start,
        event_id: 103,
        kind: 'service',
        placement: 'before_desktop',
        name: 'WSearch',
        friendly_name: 'Windows Search',
        display_name: 'Windows Search (WSearch)',
        total_ms: 1120 + (idx % 2) * 180,
        degradation_ms: 410 + (idx % 3) * 70,
      },
      {
        boot_start_raw: spec.start,
        event_id: 109,
        kind: 'device',
        placement: 'before_desktop',
        name: 'USB4 Root Router',
        friendly_name: 'Thunderbolt / USB4 Dock Controller',
        display_name: 'Thunderbolt / USB4 Dock Controller',
        total_ms: 880 + (idx % 2) * 120,
        degradation_ms: 290 + (idx % 3) * 60,
      },
      {
        boot_start_raw: spec.start,
        event_id: 101,
        kind: 'app',
        placement: 'unknown',
        name: 'Discord.exe',
        friendly_name: 'Discord',
        display_name: 'Discord (Discord.exe)',
        total_ms: 3420 + (idx % 3) * 260,
        degradation_ms: 1480 + (idx % 3) * 180,
      },
      {
        boot_start_raw: spec.start,
        event_id: 106,
        kind: 'background_prefetch',
        placement: 'unknown',
        name: 'MsMpEng.exe',
        friendly_name: 'Microsoft Defender Antivirus',
        display_name: 'Microsoft Defender Antivirus (MsMpEng.exe)',
        total_ms: 2150 + (idx % 4) * 150,
        degradation_ms: 640 + (idx % 2) * 110,
      },
    ];

    if (idx < 4) {
      items.push({
        boot_start_raw: spec.start,
        event_id: 101,
        kind: 'app',
        placement: 'unknown',
        name: 'OneDrive.exe',
        friendly_name: 'Microsoft OneDrive',
        display_name: 'Microsoft OneDrive (OneDrive.exe)',
        total_ms: 6820 + idx * 240,
        degradation_ms: 4850 + idx * 210,
      });
    }

    if (idx < 8) {
      items.push({
        boot_start_raw: spec.start,
        event_id: 101,
        kind: 'app',
        placement: 'unknown',
        name: 'Creative Cloud.exe',
        friendly_name: 'Adobe Creative Cloud',
        display_name: 'Adobe Creative Cloud (Creative Cloud.exe)',
        total_ms: 3890 + (idx % 3) * 190,
        degradation_ms: 2120 + (idx % 2) * 160,
      });
    }

    map[spec.id] = items;
  }
  return map;
}

export function buildDemoAttributions(): Record<string, StartupAttribution> {
  const map: Record<string, StartupAttribution> = {};
  for (let idx = 0; idx < BOOT_SPECS.length; idx++) {
    const boot = DEMO_BOOTS[idx];
    const desktopMs = new Date(boot.boot_start_utc).getTime() + boot.phases.main_path_ms;

    // Older boots fall outside the rolling Shell-Core log window
    if (idx < 4) {
      map[boot.boot_id] = {
        pre_desktop: {
          state: 'out_of_range',
          commands: [],
          logon_at_utc: null,
          ambiguous_times: [],
          later_logon_count: 0,
        },
        post_desktop: {
          state: 'out_of_range',
          commands: [],
          logon_at_utc: null,
          ambiguous_times: [],
          later_logon_count: 0,
        },
      };
      continue;
    }

    const logonAt = new Date(desktopMs - 950).toISOString();
    const preCommands = [
      {
        command: 'C:\\Windows\\System32\\SecurityHealthSystray.exe',
        executable_path: 'C:\\Windows\\System32\\SecurityHealthSystray.exe',
        process_id: 4120,
        started_utc: new Date(desktopMs - 680).toISOString(),
        after_desktop_ms: -680,
        launch_duration_ms: 240,
      },
    ];
    const postCommands = [
      {
        command: 'C:\\Users\\demo\\AppData\\Local\\Discord\\Update.exe --processStart Discord.exe',
        executable_path: 'C:\\Users\\demo\\AppData\\Local\\Discord\\Update.exe',
        process_id: 7420,
        started_utc: new Date(desktopMs + 1450).toISOString(),
        after_desktop_ms: 1450,
        launch_duration_ms: 1120,
      },
      {
        command: 'C:\\Program Files\\Slack\\slack.exe --startup',
        executable_path: 'C:\\Program Files\\Slack\\slack.exe',
        process_id: 8012,
        started_utc: new Date(desktopMs + 2890).toISOString(),
        after_desktop_ms: 2890,
        launch_duration_ms: 780,
      },
      {
        command: 'C:\\Program Files\\LogiOptionsPlus\\logioptionsplus_agent.exe',
        executable_path: 'C:\\Program Files\\LogiOptionsPlus\\logioptionsplus_agent.exe',
        process_id: 8360,
        started_utc: new Date(desktopMs + 4120).toISOString(),
        after_desktop_ms: 4120,
        launch_duration_ms: 390,
      },
    ];

    if (idx < 8) {
      postCommands.unshift({
        command: 'C:\\Program Files\\Adobe\\Adobe Creative Cloud\\ACC\\Creative Cloud.exe --showwindow=false',
        executable_path: 'C:\\Program Files\\Adobe\\Adobe Creative Cloud\\ACC\\Creative Cloud.exe',
        process_id: 6910,
        started_utc: new Date(desktopMs + 820).toISOString(),
        after_desktop_ms: 820,
        launch_duration_ms: 1640,
      });
    }

    map[boot.boot_id] = {
      pre_desktop: {
        state: 'ok',
        commands: preCommands,
        logon_at_utc: logonAt,
        ambiguous_times: [],
        later_logon_count: 0,
      },
      post_desktop: {
        state: 'ok',
        commands: postCommands,
        logon_at_utc: logonAt,
        ambiguous_times: [],
        later_logon_count: idx % 3 === 0 ? 1 : 0,
      },
    };
  }
  return map;
}

export const DEMO_INITIAL_BASELINES: ChangeBaseline[] = [
  {
    id: 'baseline-onedrive-001',
    changed_at_utc: '2026-12-20T10:00:00.000Z',
    startup_item_id: 'hkcu-run:onedrive',
    startup_item_name: 'OneDrive',
    source_kind: 'registry_run',
    previous_state: 'enabled',
    new_state: 'disabled',
    note: 'Disabled sync autostart to verify post-boot drop',
  },
  {
    id: 'baseline-adobe-002',
    changed_at_utc: '2026-12-24T12:00:00.000Z',
    startup_item_id: 'task:adobe-creative-cloud',
    startup_item_name: 'Adobe Creative Cloud',
    source_kind: 'scheduled_task',
    previous_state: 'enabled',
    new_state: 'disabled',
    note: 'Launch manually when editing assets',
  },
];

export const DEMO_INITIAL_STARTUP_ITEMS: StartupItem[] = [
  // Default tier (5 sources)
  {
    id: 'hkcu-run:onedrive',
    name: 'OneDrive',
    source_kind: 'registry_run',
    tier: 'default',
    scope: 'current_user',
    state: 'disabled',
    control_capability: 'toggleable',
    location: 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run',
    command: '"C:\\Users\\demo\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe" /background',
    executable_path: 'C:\\Users\\demo\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe',
    exists: true,
    publisher: 'Microsoft Corporation',
    description: 'Cloud file sync tray client',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: 4850,
    observed_launch_ms: 6820,
  },
  {
    id: 'hkcu-run:discord',
    name: 'Discord',
    source_kind: 'registry_run',
    tier: 'default',
    scope: 'current_user',
    state: 'enabled',
    control_capability: 'toggleable',
    location: 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run',
    command: '"C:\\Users\\demo\\AppData\\Local\\Discord\\Update.exe" --processStart Discord.exe',
    executable_path: 'C:\\Users\\demo\\AppData\\Local\\Discord\\Update.exe',
    exists: true,
    publisher: 'Discord Inc.',
    description: 'Voice and text chat desktop client',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: 1480,
    observed_launch_ms: 1120,
  },
  {
    id: 'hkcu-run:slack',
    name: 'Slack',
    source_kind: 'registry_run',
    tier: 'default',
    scope: 'current_user',
    state: 'enabled',
    control_capability: 'toggleable',
    location: 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run',
    command: '"C:\\Program Files\\Slack\\slack.exe" --startup',
    executable_path: 'C:\\Program Files\\Slack\\slack.exe',
    exists: true,
    publisher: 'Slack Technologies',
    description: 'Team messaging client',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: 780,
  },
  {
    id: 'hklm-run:security-health',
    name: 'SecurityHealth',
    source_kind: 'registry_run',
    tier: 'default',
    scope: 'machine',
    state: 'enabled',
    control_capability: 'system_protected',
    location: 'HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run',
    command: 'C:\\Windows\\System32\\SecurityHealthSystray.exe',
    executable_path: 'C:\\Windows\\System32\\SecurityHealthSystray.exe',
    exists: true,
    publisher: 'Microsoft Corporation',
    description: 'Windows Security notification icon',
    triggers: ['logon'],
    requires_elevation: true,
    observed_delay_ms: null,
    observed_launch_ms: 240,
  },
  {
    id: 'hklm-run:logi-options',
    name: 'Logi Options+',
    source_kind: 'registry_run',
    tier: 'default',
    scope: 'machine',
    state: 'enabled',
    control_capability: 'elevation_required',
    location: 'HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run',
    command: '"C:\\Program Files\\LogiOptionsPlus\\logioptionsplus_agent.exe"',
    executable_path: 'C:\\Program Files\\LogiOptionsPlus\\logioptionsplus_agent.exe',
    exists: true,
    publisher: 'Logitech Inc.',
    description: 'Mouse and keyboard customization agent',
    triggers: ['logon'],
    requires_elevation: true,
    observed_delay_ms: null,
    observed_launch_ms: 390,
  },
  {
    id: 'hkcu-runonce:installer-cleanup',
    name: 'PendingUpdaterCleanup',
    source_kind: 'registry_run_once',
    tier: 'default',
    scope: 'current_user',
    state: 'enabled',
    control_capability: 'read_only',
    location: 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce',
    command: 'C:\\Users\\demo\\AppData\\Local\\Temp\\old-cleanup.exe /silent',
    executable_path: 'C:\\Users\\demo\\AppData\\Local\\Temp\\old-cleanup.exe',
    exists: false,
    publisher: null,
    description: 'One-shot post-install cleanup entry',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },
  {
    id: 'hklm-policy:corp-vpn',
    name: 'CorpVPN Agent',
    source_kind: 'registry_policy_run',
    tier: 'default',
    scope: 'machine',
    state: 'enabled',
    control_capability: 'policy_managed',
    location: 'HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer\\Run',
    command: '"C:\\Program Files\\CorpVPN\\vpnagent.exe" --tray',
    executable_path: 'C:\\Program Files\\CorpVPN\\vpnagent.exe',
    exists: true,
    publisher: 'Contoso Security IT',
    description: 'Managed enterprise VPN client enforced via Group Policy',
    triggers: ['logon'],
    requires_elevation: true,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },
  {
    id: 'folder:autohotkey-shortcuts',
    name: 'KeyBindings.ahk',
    source_kind: 'startup_folder',
    tier: 'default',
    scope: 'current_user',
    state: 'enabled',
    control_capability: 'toggleable',
    location: '%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\KeyBindings.lnk',
    command: '"C:\\Users\\demo\\Scripts\\KeyBindings.ahk"',
    executable_path: 'C:\\Users\\demo\\Scripts\\KeyBindings.ahk',
    exists: true,
    publisher: 'Personal Script',
    description: 'Custom window tiling shortcuts',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },
  {
    id: 'msix:microsoft-teams',
    name: 'Microsoft Teams',
    source_kind: 'msix_startup_task',
    tier: 'default',
    scope: 'current_user',
    state: 'disabled',
    control_capability: 'toggleable',
    location: 'MicrosoftTeams_8wekyb3d8bbwe!TeamsStartupTask',
    command: 'ms-teams.exe',
    executable_path: 'C:\\Program Files\\WindowsApps\\MSTeams\\ms-teams.exe',
    exists: true,
    publisher: 'Microsoft Corporation',
    description: 'Packaged MSIX StartupTask',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },
  {
    id: 'msix:powertoys',
    name: 'PowerToys',
    source_kind: 'msix_startup_task',
    tier: 'default',
    scope: 'current_user',
    state: 'enabled',
    control_capability: 'toggleable',
    location: 'Microsoft.PowerToys_8wekyb3d8bbwe!PowerToysStartup',
    command: 'PowerToys.exe',
    executable_path: 'C:\\Users\\demo\\AppData\\Local\\PowerToys\\PowerToys.exe',
    exists: true,
    publisher: 'Microsoft Corporation',
    description: 'Windows productivity utilities suite',
    triggers: ['logon'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },

  // Advanced tier (scheduled tasks, Windows services, advanced autoruns)
  {
    id: 'task:adobe-creative-cloud',
    name: 'Adobe Creative Cloud',
    source_kind: 'scheduled_task',
    tier: 'advanced',
    scope: 'current_user',
    state: 'disabled',
    control_capability: 'toggleable',
    location: '\\Adobe\\CreativeCloudUpdateTask',
    command: '"C:\\Program Files\\Adobe\\Adobe Creative Cloud\\ACC\\Creative Cloud.exe" --showwindow=false',
    executable_path: 'C:\\Program Files\\Adobe\\Adobe Creative Cloud\\ACC\\Creative Cloud.exe',
    exists: true,
    publisher: 'Adobe Inc.',
    description: 'Adobe background updater & launcher task',
    triggers: ['logon', 'time'],
    requires_elevation: false,
    observed_delay_ms: 2120,
    observed_launch_ms: 1640,
  },
  {
    id: 'task:google-updater',
    name: 'GoogleUpdaterTaskUser',
    source_kind: 'scheduled_task',
    tier: 'advanced',
    scope: 'current_user',
    state: 'enabled',
    control_capability: 'toggleable',
    location: '\\GoogleUser\\GoogleUpdaterTaskUser',
    command: '"C:\\Users\\demo\\AppData\\Local\\Google\\GoogleUpdater\\updater.exe" --wake',
    executable_path: 'C:\\Users\\demo\\AppData\\Local\\Google\\GoogleUpdater\\updater.exe',
    exists: true,
    publisher: 'Google LLC',
    description: 'Periodic browser update check',
    triggers: ['logon', 'time'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },
  {
    id: 'svc:wsearch',
    name: 'Windows Search (WSearch)',
    source_kind: 'windows_service',
    tier: 'advanced',
    scope: 'machine',
    state: 'enabled',
    control_capability: 'elevation_required',
    location: 'HKLM\\SYSTEM\\CurrentControlSet\\Services\\WSearch',
    command: 'C:\\Windows\\system32\\SearchIndexer.exe /Embedding',
    executable_path: 'C:\\Windows\\system32\\SearchIndexer.exe',
    exists: true,
    publisher: 'Microsoft Corporation',
    description: 'Content indexing service (Delayed Auto-Start)',
    triggers: ['boot'],
    requires_elevation: true,
    observed_delay_ms: 410,
    observed_launch_ms: 1120,
  },
  {
    id: 'svc:defender',
    name: 'Microsoft Defender (WinDefend)',
    source_kind: 'windows_service',
    tier: 'advanced',
    scope: 'machine',
    state: 'enabled',
    control_capability: 'system_protected',
    location: 'HKLM\\SYSTEM\\CurrentControlSet\\Services\\WinDefend',
    command: '"C:\\ProgramData\\Microsoft\\Windows Defender\\Platform\\MsMpEng.exe"',
    executable_path: 'C:\\ProgramData\\Microsoft\\Windows Defender\\Platform\\MsMpEng.exe',
    exists: true,
    publisher: 'Microsoft Corporation',
    description: 'Core real-time malware protection service',
    triggers: ['boot'],
    requires_elevation: true,
    observed_delay_ms: 640,
    observed_launch_ms: 2150,
  },
  {
    id: 'adv:shell-ext-7zip',
    name: '7-Zip Shell Extension',
    source_kind: 'advanced_autorun',
    tier: 'advanced',
    scope: 'machine',
    state: 'enabled',
    control_capability: 'read_only',
    location: 'HKLM\\SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers\\7-Zip',
    command: 'C:\\Program Files\\7-Zip\\7-zip.dll',
    executable_path: 'C:\\Program Files\\7-Zip\\7-zip.dll',
    exists: true,
    publisher: 'Igor Pavlov',
    description: 'Explorer context-menu handler loaded on shell init',
    triggers: ['shell_load'],
    requires_elevation: false,
    observed_delay_ms: null,
    observed_launch_ms: null,
  },
];

export function groupStartupInventory(
  items: StartupItem[],
  includeAdvanced: boolean,
  scannedAtUtc: string,
): StartupInventory {
  const filtered = includeAdvanced ? items : items.filter((i) => i.tier === 'default');
  const sourceOrder: Array<{
    source_id: string;
    source_kind: StartupItem['source_kind'];
    tier: StartupItem['tier'];
    status: StartupSourceResult['status'];
    error_message: string | null;
  }> = [
    { source_id: 'registry_run', source_kind: 'registry_run', tier: 'default', status: 'complete', error_message: null },
    { source_id: 'registry_run_once', source_kind: 'registry_run_once', tier: 'default', status: 'complete', error_message: null },
    { source_id: 'registry_policy_run', source_kind: 'registry_policy_run', tier: 'default', status: 'complete', error_message: null },
    { source_id: 'startup_folder', source_kind: 'startup_folder', tier: 'default', status: 'complete', error_message: null },
    { source_id: 'msix_startup_task', source_kind: 'msix_startup_task', tier: 'default', status: 'complete', error_message: null },
    { source_id: 'scheduled_task', source_kind: 'scheduled_task', tier: 'advanced', status: 'complete', error_message: null },
    { source_id: 'windows_service', source_kind: 'windows_service', tier: 'advanced', status: 'partial', error_message: 'Protected services are read-only.' },
    { source_id: 'advanced_autorun', source_kind: 'advanced_autorun', tier: 'advanced', status: 'complete', error_message: null },
  ];

  const activeSources = includeAdvanced ? sourceOrder : sourceOrder.filter((s) => s.tier === 'default');
  const sources: StartupSourceResult[] = activeSources.map((s) => ({
    ...s,
    items: filtered.filter((i) => i.source_kind === s.source_kind),
  }));

  return {
    scanned_at_utc: scannedAtUtc,
    include_advanced: includeAdvanced,
    sources,
    items: filtered.map((i) => ({ ...i })),
  };
}
