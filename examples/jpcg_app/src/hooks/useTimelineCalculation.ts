import { useCallback, useEffect, useRef, useState } from "react";
import type { FormData, TimelineResultDTO } from "../types";
import type { ComboDraft } from "../state/cockpit";
import * as api from "../api/commands";
import { buildTimelineRequest } from "../utils/timelineRequest";

interface TimelineCalculationOptions {
  form: FormData | null;
  draft: ComboDraft;
  inputKey: string;
  saved?: { inputKey: string; result: TimelineResultDTO };
  active: boolean;
  onResult: (inputKey: string, result: TimelineResultDTO) => void;
}

/** 主界面与排轴器共用唯一的自动模拟调度；页面只读取同一份按输入缓存的结果。 */
export function useTimelineCalculation({ form, draft, inputKey, saved, active, onResult }: TimelineCalculationOptions) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [retryRevision, setRetryRevision] = useState(0);
  const requestRevision = useRef(0);
  const result = saved?.inputKey === inputKey ? saved.result : null;
  const savedInputKey = saved?.inputKey;

  useEffect(() => {
    const revision = ++requestRevision.current;
    setError("");
    if (!active || !form || !draft.sequence.length || savedInputKey === inputKey) {
      setBusy(false);
      return;
    }
    setBusy(true);
    const timer = window.setTimeout(async () => {
      try {
        const bundle = await api.loadCombatBundle(form.xinfa_config.profession);
        if (revision !== requestRevision.current) return;
        const next = await api.calculateTimeline(buildTimelineRequest(
          form, bundle, draft.sequence, draft.miji ?? [], draft.qixue ?? [], 50000, 12345,
        ));
        if (revision === requestRevision.current) onResult(inputKey, next);
      } catch (err) {
        if (revision === requestRevision.current) setError(String(err));
      } finally {
        if (revision === requestRevision.current) setBusy(false);
      }
    }, 125);
    return () => {
      window.clearTimeout(timer);
      ++requestRevision.current;
    };
  }, [active, form, draft, inputKey, savedInputKey, retryRevision, onResult]);

  const retry = useCallback(() => setRetryRevision((value) => value + 1), []);
  return { result, busy, error, retry };
}
