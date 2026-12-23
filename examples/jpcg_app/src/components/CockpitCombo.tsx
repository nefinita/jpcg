import type { ComboDraft } from "../state/cockpit";
import type { TimelineResultDTO, FormData } from "../types";
import styles from "./SnapshotDiff.module.css";

/** 只渲染共享连招计算结果；请求调度与缓存统一由 App 持有。 */
export default function CockpitCombo({ form, draft, result, baseline, busy, error }: {
  form: FormData | null; draft: ComboDraft; result: TimelineResultDTO | null;
  baseline?: TimelineResultDTO; busy: boolean; error: string;
}) {
  const difference = result && baseline ? ((result.final_kill_prob ?? 0) - (baseline.final_kill_prob ?? 0)) * 100 : null;
  if (!draft.sequence.length) return <section className={styles.bar}>在排轴器编辑连招后，驾驶台将自动计算击杀率。</section>;
  return <section className={styles.bar} aria-label="连招结果">
    <div><strong>连招 · {draft.sequence.length} 步</strong>
      {!form && <p>先完成当前属性计算。</p>}
      {error && <p role="alert">{error}</p>}
      {form && !result && !error && <p role="status">{busy ? "正在计算连招…" : "等待计算连招…"}</p>}
      {result && <p>窗口总伤 {Math.round(result.total_damage).toLocaleString()}
        {result.kill_start != null && result.kill_end != null && `（${result.kill_start.toFixed(1)}–${result.kill_end.toFixed(1)}s）`}
        {" · "}击杀率 {((result.final_kill_prob ?? 0) * 100).toFixed(1)}%
        {difference !== null && ` · Δ ${difference >= 0 ? "+" : ""}${difference.toFixed(1)} 个百分点`}</p>}
    </div>
  </section>;
}
