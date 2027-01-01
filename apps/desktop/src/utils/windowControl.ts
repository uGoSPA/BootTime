import { isTauriRuntime } from '../api/client';

/**
 * Minimizes the current Tauri main window. Safe no-op in browser Demo Mode.
 */
export async function minimizeMainWindow(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().minimize();
  return true;
}

/**
 * Closes the current Tauri main window. Safe no-op in browser Demo Mode.
 */
export async function closeMainWindow(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().close();
  return true;
}
