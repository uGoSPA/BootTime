import React from 'react';
import {
  Activity,
  BarChart3,
  Layers,
  Monitor,
  Moon,
  RefreshCw,
  Settings2,
  Sun,
} from 'lucide-react';
import { t, type Lang } from '../i18n';
import type { ThemePreference } from '../utils/theme';

export type NavPage = 'overview' | 'waterfall' | 'startup' | 'settings';

interface LayoutProps {
  activePage: NavPage;
  onNavigate: (page: NavPage) => void;
  lang: Lang;
  onLangChange: (lang: Lang) => void;
  theme: ThemePreference;
  onThemeChange: (theme: ThemePreference) => void;
  isDemo: boolean;
  onRefresh?: () => void;
  refreshing?: boolean;
  children: React.ReactNode;
}

export function Layout({
  activePage,
  onNavigate,
  lang,
  onLangChange,
  theme,
  onThemeChange,
  isDemo,
  onRefresh,
  refreshing,
  children,
}: LayoutProps) {
  const navItems: Array<{ id: NavPage; label: string; icon: React.ComponentType<{ className?: string }> }> = [
    { id: 'overview', label: t(lang, 'navOverview'), icon: BarChart3 },
    { id: 'waterfall', label: t(lang, 'navWaterfall'), icon: Activity },
    { id: 'startup', label: t(lang, 'navStartup'), icon: Layers },
    { id: 'settings', label: t(lang, 'navSettings'), icon: Settings2 },
  ];

  const themeOptions: Array<{ value: ThemePreference; icon: React.ComponentType<{ className?: string }>; label: string }> = [
    { value: 'system', icon: Monitor, label: t(lang, 'themeSystem') },
    { value: 'light', icon: Sun, label: t(lang, 'themeLight') },
    { value: 'dark', icon: Moon, label: t(lang, 'themeDark') },
  ];

  return (
    <div className="flex min-h-screen flex-col bg-[#f4f6f9] text-slate-900 md:flex-row dark:bg-[#0b1120] dark:text-slate-100">
      {/* Sidebar */}
      <aside className="flex w-full shrink-0 flex-col border-b border-slate-200/80 bg-white/90 backdrop-blur md:sticky md:top-0 md:h-screen md:w-60 md:border-r md:border-b-0 dark:border-slate-800/90 dark:bg-slate-900/85">
        <div className="flex items-center justify-between px-4 py-4 md:block">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-gradient-to-br from-teal-500 to-cyan-600 text-white shadow-sm">
              <svg viewBox="0 0 24 24" className="h-4.5 w-4.5" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M12 2v4" />
                <path d="M16.2 7.8l2.8-2.8" />
                <path d="M18 12h4" />
                <circle cx="12" cy="14" r="7" />
                <path d="M12 14l2.5-2.5" />
              </svg>
            </div>
            <div>
              <div className="flex items-center gap-1.5">
                <span className="text-sm font-semibold tracking-tight text-slate-900 dark:text-white">
                  {t(lang, 'appTitle')}
                </span>
                <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-semibold text-slate-500 dark:bg-slate-800 dark:text-slate-400">
                  v3
                </span>
              </div>
              <p className="hidden text-[11px] text-slate-500 md:block dark:text-slate-400">
                {t(lang, 'appSubtitle')}
              </p>
            </div>
          </div>

          {isDemo && (
            <span
              title={t(lang, 'demoModeHint')}
              className="inline-flex items-center gap-1 rounded-full border border-amber-200 bg-amber-50 px-2 py-0.5 text-[11px] font-medium text-amber-800 md:mt-3 dark:border-amber-800/70 dark:bg-amber-950/50 dark:text-amber-300"
            >
              <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />
              {t(lang, 'demoMode')}
            </span>
          )}
        </div>

        <nav className="flex gap-1 overflow-x-auto px-3 pb-3 md:flex-1 md:flex-col md:overflow-visible md:pb-0">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activePage === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onNavigate(item.id)}
                className={`group flex shrink-0 items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm font-medium transition ${
                  active
                    ? 'bg-teal-50 text-teal-700 shadow-xs ring-1 ring-inset ring-teal-500/20 dark:bg-teal-950/50 dark:text-teal-300 dark:ring-teal-400/25'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-400 dark:hover:bg-slate-800/70 dark:hover:text-slate-100'
                }`}
              >
                <Icon
                  className={`h-4 w-4 shrink-0 ${
                    active ? 'text-teal-600 dark:text-teal-400' : 'text-slate-400 group-hover:text-slate-600 dark:text-slate-500 dark:group-hover:text-slate-300'
                  }`}
                />
                <span className="truncate">{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="hidden space-y-2.5 border-t border-slate-200/80 p-3 md:block dark:border-slate-800/90">
          <div className="flex items-center justify-between gap-2">
            <div className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-0.5 dark:border-slate-700 dark:bg-slate-800/80">
              {themeOptions.map((opt) => {
                const Icon = opt.icon;
                const selected = theme === opt.value;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => onThemeChange(opt.value)}
                    title={opt.label}
                    aria-label={opt.label}
                    className={`rounded-md p-1.5 transition ${
                      selected
                        ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
                        : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-100'
                    }`}
                  >
                    <Icon className="h-3.5 w-3.5" />
                  </button>
                );
              })}
            </div>

            <button
              type="button"
              onClick={() => onLangChange(lang === 'zh-CN' ? 'en-US' : 'zh-CN')}
              className="rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              {lang === 'zh-CN' ? 'EN' : '中文'}
            </button>
          </div>

          {onRefresh && (
            <button
              type="button"
              onClick={onRefresh}
              disabled={refreshing}
              className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:bg-slate-50 disabled:opacity-60 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? 'animate-spin' : ''}`} />
              {t(lang, 'refresh')}
            </button>
          )}
        </div>
      </aside>

      {/* Main Content */}
      <main className="min-w-0 flex-1 px-4 py-6 sm:px-6 lg:px-8">
        <div className="mx-auto max-w-6xl space-y-6">{children}</div>
      </main>
    </div>
  );
}
