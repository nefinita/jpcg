use crate::{
    app::{AppState, Field, count_label},
    components::{self, card},
};
use gpui::{Context, div, prelude::*, px};
use jpcg_api::ComputeBackendDTO;
use jpcg_gear::{OptimizeProgress, TimelineMetric};
use std::{
    collections::VecDeque,
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};

// 适配器编号只对本次枚举有意义，不把 wgpu 序号写入跨启动会话。
#[derive(Default)]
pub struct ComputePicker {
    devices: Option<Result<Vec<ComputeBackendDTO>, String>>,
    selected: Option<ComputeBackendDTO>,
}

fn available_devices(list: Vec<ComputeBackendDTO>) -> Vec<ComputeBackendDTO> {
    list.into_iter()
        .filter(|d| d.available && d.kind == "wgpu")
        .collect()
}

pub fn detect_devices(cx: &mut Context<AppState>) {
    cx.spawn(async move |this, cx| {
        let devices = cx
            .background_spawn(async {
                std::panic::catch_unwind(jpcg_compute::list_backends)
                    .map(available_devices)
                    .map_err(|_| "GPU 检测失败".to_owned())
            })
            .await;
        let _ = this.update(cx, |this, cx| {
            this.compute.devices = Some(devices);
            cx.notify();
        });
    })
    .detach();
}

impl ComputePicker {
    pub(super) fn backend(&self, metric: TimelineMetric) -> (Option<String>, String) {
        match (&self.selected, metric) {
            (Some(device), TimelineMetric::KillProbability) => {
                (Some(device.id.clone()), format!("GPU · {}", device.label))
            }
            _ => (None, "CPU".into()),
        }
    }

    fn render(&self, app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
        let theme = app.theme();
        let mut row = div()
            .flex()
            .items_center()
            .gap_1()
            .flex_wrap()
            .child(div().text_xs().text_color(theme.muted).mr_1().child("评分"))
            .child(
                components::button("compute-cpu", "CPU", theme, self.selected.is_none(), false)
                    .px_2()
                    .text_xs()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compute.selected = None;
                        cx.notify();
                    })),
            );
        let hint = match &self.devices {
            None => Some("正在检测 GPU…"),
            Some(Err(message)) => Some(message.as_str()),
            Some(Ok(list)) if list.is_empty() => Some("未检测到 GPU"),
            Some(Ok(list)) => {
                for device in list {
                    let active = self.selected.as_ref().is_some_and(|d| d.id == device.id);
                    let prefix = if list.len() == 1 {
                        "GPU".into()
                    } else {
                        device.id.replace("wgpu:", "GPU ")
                    };
                    let label = format!("{prefix} · {}", device.label);
                    let device = device.clone();
                    row = row.child(
                        components::button(
                            format!("compute-{}", device.id),
                            label,
                            theme,
                            active,
                            false,
                        )
                        .px_2()
                        .text_xs()
                        .max_w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.compute.selected = Some(device.clone());
                            cx.notify();
                        })),
                    );
                }
                None
            }
        };
        row.when_some(hint, |row, text| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(theme.muted)
                    .child(text.to_owned()),
            )
        })
        .into_any_element()
    }
}

fn metric_name(metric: TimelineMetric) -> &'static str {
    match metric {
        TimelineMetric::TotalDamage => "总伤害",
        TimelineMetric::WindowDps => "区间 DPS",
        TimelineMetric::KillProbability => "击杀率",
    }
}

fn score(metric: TimelineMetric, value: f64) -> String {
    if metric == TimelineMetric::KillProbability {
        format!("{:.3}%", value * 100.)
    } else {
        format!("{value:.1}")
    }
}

pub fn optimize_view(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let t = app.theme();
    let kill = app.optimize_metric == TimelineMetric::KillProbability;
    let hp = &app.session.config.hostile;
    let issue = if app.session.actions.is_empty() {
        Some("请先添加排轴动作")
    } else if kill && hp.max_hp == 0 && hp.target_hp == 0 {
        Some("请填写目标血量")
    } else {
        None
    };
    card(t)
        .p_3()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("联合穷举"),
        )
        .child(
            div().flex().gap_1().children(
                [
                    TimelineMetric::TotalDamage,
                    TimelineMetric::WindowDps,
                    TimelineMetric::KillProbability,
                ]
                .map(|metric| {
                    components::button(
                        format!("metric-{metric:?}"),
                        metric_name(metric),
                        t,
                        app.optimize_metric == metric,
                        false,
                    )
                    .px_1()
                    .text_xs()
                    .flex_1()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.optimize_metric = metric;
                        cx.notify();
                    }))
                }),
            ),
        )
        .child(
            components::button(
                "arena4",
                if app.arena4 {
                    "✓ 名剑防具四件套"
                } else {
                    "不限套装"
                },
                t,
                app.arena4,
                false,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.arena4 = !this.arena4;
                cx.notify();
            })),
        )
        .child(
            div().grid().grid_cols(2).gap_2().children(
                [
                    "huixin_min",
                    "huixin_max",
                    "pofang_min",
                    "pofang_max",
                    "jiasu_min",
                    "jiasu_max",
                ]
                .map(|key| app.optimize_fields[key].clone()),
            ),
        )
        .when(kill, |el| {
            el.child(app.compute.render(app, cx))
                .child(app.field(if hp.max_hp > 0 {
                    Field::MaxHp
                } else {
                    Field::TargetHp
                }))
        })
        .child(
            components::button(
                "run-search",
                issue.unwrap_or("开始穷举"),
                t,
                issue.is_none(),
                issue.is_some(),
            )
            .when(issue.is_none(), |el| {
                el.on_click(cx.listener(|this, _, window, cx| {
                    window.blur(cx);
                    this.start_optimize(cx);
                }))
            }),
        )
        .when_some(
            app.optimize_result.as_ref(),
            |el, (metric, backend, result)| {
                let complete = result.complete && result.stop_reason == "exhausted";
                let label = if result.stop_reason == "cancelled" {
                    "已停止 · 保留原配装"
                } else if !complete {
                    "未遍历完整"
                } else if result.best.is_none() {
                    "未找到可用方案"
                } else {
                    "已遍历完整"
                };
                el.child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(t.border)
                        .text_xs()
                        .text_color(t.muted)
                        .child(
                            div()
                                .text_color(if complete { t.success } else { t.warning })
                                .child(format!("{label} · {backend}")),
                        )
                        .child(format!(
                            "上次{}  {} → {}",
                            metric_name(*metric),
                            score(*metric, result.baseline.score),
                            result
                                .best
                                .as_ref()
                                .map_or_else(|| "—".into(), |b| score(*metric, b.score))
                        ))
                        .child(format!(
                            "遍历 {}  ·  评分 {}",
                            result.progress.visited, result.progress.evaluated
                        )),
                )
            },
        )
        .into_any_element()
}

pub struct SearchTiming {
    start: Instant,
    samples: VecDeque<(Duration, u64)>,
}

impl Default for SearchTiming {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            samples: VecDeque::from([(Duration::ZERO, 0)]),
        }
    }
}

impl SearchTiming {
    pub fn sample(&mut self, visited: u64) {
        self.record(self.start.elapsed(), visited);
    }

    fn record(&mut self, elapsed: Duration, visited: u64) {
        self.samples.push_back((elapsed, visited));
        // CPU 逐个更新，GPU 分批回报。按实际采样间隔平滑两者的速度。
        while self
            .samples
            .front()
            .is_some_and(|(time, _)| elapsed.saturating_sub(*time) > Duration::from_secs(3))
        {
            self.samples.pop_front();
        }
    }

    fn speed(&self) -> f64 {
        if let (Some(&(start, before)), Some(&(end, after))) =
            (self.samples.front(), self.samples.back())
        {
            let seconds = (end - start).as_secs_f64();
            if seconds > 0.0 {
                return after.saturating_sub(before) as f64 / seconds;
            }
        }
        0.0
    }
}

fn clock_label(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn remaining_label(total: u64, visited: u64, speed: f64, cancelling: bool) -> String {
    if cancelling || total == 0 {
        "—".into()
    } else if visited >= total {
        clock_label(0)
    } else if speed > 0.0 {
        clock_label(((total - visited) as f64 / speed).ceil() as u64)
    } else {
        "—".into()
    }
}

fn percent_label(visited: u64, total: u64) -> String {
    if total == 0 {
        return "—".into();
    }
    let points = u128::from(visited.min(total)) * 10_000 / u128::from(total);
    if points == 0 && visited > 0 {
        return "<0.01%".into();
    }
    format!("{}.{:02}%", points / 100, points % 100)
}

fn fraction(visited: u64, total: u64) -> Option<f64> {
    (total > 0).then(|| visited.min(total) as f64 / total as f64)
}

pub fn locked_view(app: &AppState, p: &OptimizeProgress, cx: &mut Context<AppState>) -> gpui::Div {
    let t = app.theme();
    let total = p.total.load(Relaxed);
    let visited = p.visited.load(Relaxed);
    let evaluated = p.evaluated.load(Relaxed);
    let cancelling = p.cancel.load(Relaxed);
    let speed = app.search_timing.speed();
    let speed_label = if speed > 0.0 && speed < 10.0 {
        format!("{speed:.1} 组合/秒")
    } else {
        format!("{} 组合/秒", count_label(speed.round() as u64))
    };
    let stat = |label: &'static str, value: String| {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(t.muted).child(label))
            .child(div().font_weight(gpui::FontWeight::MEDIUM).child(value))
    };
    let ratio = fraction(visited, total);
    let phase = if cancelling {
        "正在停止"
    } else if total == 0 {
        "正在准备候选"
    } else if visited >= total {
        "正在汇总结果"
    } else {
        "正在穷举配装"
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(t.canvas)
        .text_color(t.text)
        .child(
            div()
                .h(px(48.))
                .flex()
                .items_center()
                .px_5()
                .bg(t.sidebar)
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .text_color(t.accent)
                        .child(format!("{}  /  联合穷举", crate::APP_NAME))
                        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                            window.start_window_move()
                        }),
                )
                .child(
                    components::button("minimize-job", "最小化", t, false, false)
                        .on_click(|_, window, _| window.minimize_window()),
                ),
        )
        .child(
            div().flex_1().flex().items_center().justify_center().child(
                card(t)
                    .w(px(510.))
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .shadow_lg()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(phase),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .text_color(t.accent)
                                    .child(percent_label(visited, total)),
                            ),
                    )
                    .child(components::progress(ratio.unwrap_or_default() as f32, t))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_sm()
                            .child(format!(
                                "已遍历  {} / {}",
                                count_label(visited),
                                if total == 0 {
                                    "—".into()
                                } else {
                                    count_label(total)
                                }
                            ))
                            .child(format!("已评分  {}", count_label(evaluated))),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(stat(
                                "已用时间",
                                clock_label(app.search_timing.start.elapsed().as_secs()),
                            ))
                            .child(stat(
                                "预计剩余",
                                remaining_label(total, visited, speed, cancelling),
                            ))
                            .child(stat("当前速度", speed_label)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(t.muted).child(format!(
                                "{} · {} 评分",
                                metric_name(app.optimize_metric),
                                app.compute.backend(app.optimize_metric).1
                            )))
                            .child(
                                components::button(
                                    "stop-search",
                                    if cancelling {
                                        "等待停止"
                                    } else {
                                        "停止穷举"
                                    },
                                    t,
                                    false,
                                    cancelling,
                                )
                                .when(!cancelling, |el| {
                                    el.on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(progress) = &this.optimize_progress {
                                            progress.cancel();
                                            cx.notify();
                                        }
                                    }))
                                }),
                            ),
                    ),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remaining_uses_recent_traversal_rate() {
        let mut timing = SearchTiming::default();
        assert_eq!(timing.speed(), 0.0);
        timing.record(Duration::from_secs(1), 1000);
        timing.record(Duration::from_secs(4), 1030);
        assert_eq!(timing.speed(), 10.0);
        assert_eq!(
            remaining_label(1101, 1030, timing.speed(), false),
            "00:00:08"
        );
        timing.record(Duration::from_secs(5), 1030);
        assert_eq!(timing.speed(), 0.0);
        assert_eq!(remaining_label(1101, 1030, timing.speed(), false), "—");
    }

    #[test]
    fn timing_handles_preparation_cancellation_and_completion() {
        assert_eq!(remaining_label(0, 0, 0.0, false), "—");
        assert_eq!(remaining_label(100, 90, 5.0, true), "—");
        assert_eq!(remaining_label(100, 100, 0.0, false), "00:00:00");
        assert_eq!(clock_label(90061), "25:01:01");
    }

    #[test]
    fn selected_adapter_is_only_sent_for_kill_probability() {
        use TimelineMetric::*;
        let mut picker = ComputePicker::default();
        assert_eq!(picker.backend(KillProbability), (None, "CPU".into()));
        let device = |id: &str, kind: &str, available| ComputeBackendDTO {
            id: id.into(),
            kind: kind.into(),
            available,
            label: "Metal".into(),
            detail: String::new(),
        };
        let devices = available_devices(vec![
            device("cpu", "cpu", true),
            device("wgpu:0", "wgpu", false),
            device("wgpu:2", "wgpu", true),
        ]);
        assert_eq!(devices.len(), 1);
        picker.selected = devices.first().cloned();
        for metric in [TotalDamage, WindowDps] {
            assert_eq!(picker.backend(metric), (None, "CPU".into()));
        }
        assert_eq!(
            picker.backend(KillProbability),
            (Some("wgpu:2".into()), "GPU · Metal".into())
        );
    }

    #[test]
    fn progress_distinguishes_setup_and_large_search_spaces() {
        assert_eq!(percent_label(55927, 7166361600), "<0.01%");
        assert_eq!(percent_label(u64::MAX - 1, u64::MAX), "99.99%");
        assert_eq!(percent_label(1, 1), "100.00%");
        assert_eq!(count_label(7166361600), "7,166,361,600");
        assert_eq!(fraction(0, 0), None);
        assert_eq!(fraction(1, 4), Some(0.25));
        assert_eq!(fraction(u64::MAX, 1), Some(1.));
        assert!(fraction(u64::MAX / 2, u64::MAX).is_some_and(|v| v > 0.49 && v < 0.51));
    }
}
