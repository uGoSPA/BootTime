import { useCallback, useEffect, useState } from 'react';
import type { CompareSubMode, WaterfallMode } from '../pages/WaterfallComparePage';
import type {
  BootComparison,
  BootDetailDto,
  BootRecord,
  BootTimeClient,
  ChangeBaseline,
} from '../types/boottime';
import type { NavEntry } from '../utils/navigation';
import type { PushToastFn } from './useAppShell';

export interface WaterfallSelectionState {
  selectedBootId: string;
  beforeBootId: string;
  afterBootId: string;
  selectedBaselineId: string;
}

/**
 * Pure helper that reconciles boot and baseline selection IDs against freshly loaded lists,
 * preserving valid user selections and picking sensible defaults otherwise.
 */
export function reconcileWaterfallSelections(
  prev: WaterfallSelectionState,
  boots: BootRecord[],
  baselines: ChangeBaseline[],
): WaterfallSelectionState {
  let { selectedBootId, beforeBootId, afterBootId, selectedBaselineId } = prev;

  if (boots.length > 0) {
    if (!selectedBootId || !boots.some((b) => b.boot_id === selectedBootId)) {
      selectedBootId = boots[0].boot_id;
    }
    if (!afterBootId || !boots.some((b) => b.boot_id === afterBootId)) {
      afterBootId = boots[0].boot_id;
    }
    if (!beforeBootId || !boots.some((b) => b.boot_id === beforeBootId)) {
      beforeBootId = boots[Math.min(boots.length - 1, 8)].boot_id;
    }
  }

  if (baselines.length > 0) {
    if (!selectedBaselineId || !baselines.some((bl) => bl.id === selectedBaselineId)) {
      selectedBaselineId = baselines[0].id;
    }
  }

  return { selectedBootId, beforeBootId, afterBootId, selectedBaselineId };
}

export interface UseWaterfallCompareOptions {
  client: BootTimeClient;
  boots: BootRecord[];
  baselines: ChangeBaseline[];
  refreshNonce: number;
  pushToast: PushToastFn;
}

/**
 * Owns Single-Boot Phase Waterfall inspection and A/B Compare (Baseline & Two-Boot) state and
 * asynchronous queries.
 */
export function useWaterfallCompare({
  client,
  boots,
  baselines,
  refreshNonce,
  pushToast,
}: UseWaterfallCompareOptions) {
  const [mode, setMode] = useState<WaterfallMode>('single');
  const [selections, setSelections] = useState<WaterfallSelectionState>({
    selectedBootId: '',
    beforeBootId: '',
    afterBootId: '',
    selectedBaselineId: '',
  });
  const [bootDetail, setBootDetail] = useState<BootDetailDto | null>(null);
  const [compareSubMode, setCompareSubMode] = useState<CompareSubMode>('baseline');
  const [compareWindow, setCompareWindow] = useState<number | undefined>(undefined);
  const [comparison, setComparison] = useState<BootComparison | null>(null);

  useEffect(() => {
    setSelections((prev) => {
      const next = reconcileWaterfallSelections(prev, boots, baselines);
      if (
        next.selectedBootId === prev.selectedBootId &&
        next.beforeBootId === prev.beforeBootId &&
        next.afterBootId === prev.afterBootId &&
        next.selectedBaselineId === prev.selectedBaselineId
      ) {
        return prev;
      }
      return next;
    });
  }, [boots, baselines]);

  const setSelectedBootId = useCallback((bootId: string) => {
    setSelections((prev) => ({ ...prev, selectedBootId: bootId }));
  }, []);

  const setBeforeBootId = useCallback((bootId: string) => {
    setSelections((prev) => ({ ...prev, beforeBootId: bootId }));
  }, []);

  const setAfterBootId = useCallback((bootId: string) => {
    setSelections((prev) => ({ ...prev, afterBootId: bootId }));
  }, []);

  const setSelectedBaselineId = useCallback((baselineId: string) => {
    setSelections((prev) => ({ ...prev, selectedBaselineId: baselineId }));
  }, []);

  const applyWaterfallNav = useCallback((entry: NavEntry) => {
    if (entry.waterfallMode) setMode(entry.waterfallMode);
    if (entry.compareSubMode) setCompareSubMode(entry.compareSubMode);
    if (entry.selectedBootId || entry.selectedBaselineId) {
      setSelections((prev) => ({
        ...prev,
        selectedBootId: entry.selectedBootId ?? prev.selectedBootId,
        selectedBaselineId: entry.selectedBaselineId ?? prev.selectedBaselineId,
      }));
    }
  }, []);

  // Load selected boot detail
  useEffect(() => {
    if (!selections.selectedBootId) return;
    let cancelled = false;
    client
      .getBootDetail({ bootId: selections.selectedBootId })
      .then((detail) => {
        if (!cancelled) setBootDetail(detail);
      })
      .catch((err) => {
        if (!cancelled) {
          pushToast('error', err instanceof Error ? err.message : String(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [client, selections.selectedBootId, pushToast, refreshNonce]);

  // Load comparison when inputs change
  useEffect(() => {
    if (boots.length === 0) return;
    let cancelled = false;

    const runCompare = async () => {
      try {
        if (compareSubMode === 'baseline') {
          if (!selections.selectedBaselineId) {
            setComparison(null);
            return;
          }
          const res = await client.compareBoots({
            baselineId: selections.selectedBaselineId,
            window: compareWindow,
          });
          if (!cancelled) setComparison(res);
        } else {
          if (!selections.beforeBootId || !selections.afterBootId) {
            setComparison(null);
            return;
          }
          const res = await client.compareBoots({
            beforeBootId: selections.beforeBootId,
            afterBootId: selections.afterBootId,
          });
          if (!cancelled) setComparison(res);
        }
      } catch (err) {
        if (!cancelled) {
          pushToast('error', err instanceof Error ? err.message : String(err));
        }
      }
    };

    void runCompare();
    return () => {
      cancelled = true;
    };
  }, [
    client,
    boots.length,
    compareSubMode,
    selections.selectedBaselineId,
    compareWindow,
    selections.beforeBootId,
    selections.afterBootId,
    pushToast,
    refreshNonce,
  ]);

  return {
    mode,
    setMode,
    single: {
      selectedBootId: selections.selectedBootId,
      onSelectBootId: setSelectedBootId,
      bootDetail,
    },
    compare: {
      subMode: compareSubMode,
      onSubModeChange: setCompareSubMode,
      beforeBootId: selections.beforeBootId,
      afterBootId: selections.afterBootId,
      onBeforeBootChange: setBeforeBootId,
      onAfterBootChange: setAfterBootId,
      selectedBaselineId: selections.selectedBaselineId,
      onSelectBaselineId: setSelectedBaselineId,
      window: compareWindow,
      onWindowChange: setCompareWindow,
      comparison,
    },
    applyWaterfallNav,
  };
}
