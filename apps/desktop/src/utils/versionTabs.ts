export interface VersionTabItem {
  id: string;
  version: string;
  date?: string;
  isIncoming: boolean;
  isCurrent: boolean;
}

export interface ComputeVisibleVersionTabsInput {
  incomingVersion?: string | null;
  builtInVersions: ReadonlyArray<{ version: string; date?: string }>;
  currentVersion: string;
  selectedTab: string;
  maxVisibleCount: number;
}

export interface VisibleVersionTabsResult {
  visibleTabs: VersionTabItem[];
  overflowTabs: VersionTabItem[];
  selectedOverflowTab: VersionTabItem | null;
}

/**
 * Computes a single-row What's New version tab strip (#23):
 * - Keeps an incoming release tab first when available.
 * - Folds excess versions into `overflowTabs` so the row never wraps.
 * - Always guarantees the user's `currentVersion` remains visible on row 1 — pinning it at the
 *   trailing slot (just before the `More` trigger) whenever it would otherwise be folded away or
 *   when the user is running an older release outside the first visible slice.
 */
export function computeVisibleVersionTabs({
  incomingVersion = null,
  builtInVersions,
  currentVersion,
  selectedTab,
  maxVisibleCount,
}: ComputeVisibleVersionTabsInput): VisibleVersionTabsResult {
  const allTabs: VersionTabItem[] = [];
  if (incomingVersion) {
    allTabs.push({
      id: `incoming:${incomingVersion}`,
      version: incomingVersion,
      isIncoming: true,
      isCurrent: false,
    });
  }
  for (const rel of builtInVersions) {
    allTabs.push({
      id: rel.version,
      version: rel.version,
      date: rel.date,
      isIncoming: false,
      isCurrent: rel.version === currentVersion,
    });
  }

  const limit = Math.max(1, Math.floor(maxVisibleCount));
  if (allTabs.length <= limit) {
    return {
      visibleTabs: allTabs,
      overflowTabs: [],
      selectedOverflowTab: null,
    };
  }

  // Reserve one slot conceptually for the caller's `More (N)` button if maxVisibleCount already
  // accounts for it, or fill up to `limit` directly.
  const visible = allTabs.slice(0, limit);
  const currentTab = allTabs.find((tab) => tab.isCurrent);
  if (currentTab && !visible.some((tab) => tab.id === currentTab.id)) {
    if (visible.length === 1) {
      visible[0] = currentTab;
    } else {
      visible[visible.length - 1] = currentTab;
    }
  }

  const visibleIds = new Set(visible.map((tab) => tab.id));
  const overflow = allTabs.filter((tab) => !visibleIds.has(tab.id));
  const selectedOverflowTab = overflow.find((tab) => tab.id === selectedTab) ?? null;

  return {
    visibleTabs: visible,
    overflowTabs: overflow,
    selectedOverflowTab,
  };
}

/**
 * Estimates how many version tab buttons fit on a single row alongside the `More (N)` trigger.
 */
export function estimateVisibleVersionTabCount(containerWidth: number, hasIncoming: boolean): number {
  if (!Number.isFinite(containerWidth) || containerWidth <= 0) {
    return 7;
  }
  const moreTriggerReserve = 108;
  const incomingExtra = hasIncoming ? 44 : 0;
  const currentExtra = 52;
  const avgTabWidth = 82;
  const usable = Math.max(0, containerWidth - moreTriggerReserve - incomingExtra - currentExtra);
  return Math.max(2, Math.min(12, Math.floor(usable / avgTabWidth) + 1));
}
