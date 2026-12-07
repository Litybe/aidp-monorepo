//! Window gauge (port of `lib/gauge.ts` + `components/Gauge.tsx`, "large" variant): static bar,
//! colour by threshold, reset countdown. Repaints once per countdown minute, never continuously.
use super::Tone;
use crate::api::types::{
    DispatcherBudget, LiveWindow, ProviderQuota, ProviderQuotas, RateLimitSnapshot, RateLimitWindow,
};
use crate::{format, theme};
use egui::{pos2, vec2, Rect, RichText, Sense, Ui};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Danger,
    Unknown,
}

/// One window, units normalized: utilization 0..1, reset in UNIX ms.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GaugeInput {
    pub utilization: Option<f64>,
    pub resets_at_ms: Option<f64>,
    /// Dispatcher threshold of this window (0..1).
    pub limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaugeModel {
    /// 0..100; None when unknown or when the window has already reset.
    pub percent: Option<u32>,
    pub level: Level,
    pub expired: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Live,
    History,
    None,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Live => "mesure en direct",
            Source::History => "dernier relevé enregistré",
            Source::None => "aucun relevé",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaugeInputs {
    pub source: Source,
    pub five_hour: GaugeInput,
    pub seven_day: GaugeInput,
}

pub const DEFAULT_LIMIT_5H: f64 = 0.8;
pub const DEFAULT_LIMIT_7D: f64 = 0.9;
/// Below the limit by less than this, the gauge warns.
pub const WARN_MARGIN: f64 = 0.15;
/// A number below this is UNIX seconds, above it milliseconds.
const SECONDS_MS_PIVOT: f64 = 1e11;
pub const RESET_UNKNOWN: &str = "reset inconnu";
pub const RESET_PASSED: &str = "fenêtre réinitialisée";

const MINUTE_MS: f64 = 60_000.0;
const HOUR_MS: f64 = 60.0 * MINUTE_MS;
const DAY_MS: f64 = 24.0 * HOUR_MS;

/// Reset instant (ms) from UNIX seconds or UNIX ms; None when unusable.
pub fn reset_from_number(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(if v < SECONDS_MS_PIVOT { v * 1000.0 } else { v })
}

/// Reset instant (ms) from an RFC 3339 string.
pub fn reset_from_str(s: &str) -> Option<f64> {
    format::parse_rfc3339(s)
}

pub fn is_expired(resets_at_ms: Option<f64>, now_ms: f64) -> bool {
    resets_at_ms.is_some_and(|r| r <= now_ms)
}

pub fn compute_gauge(input: &GaugeInput, expired: bool) -> GaugeModel {
    let Some(u) = input.utilization.filter(|u| u.is_finite() && !expired) else {
        return GaugeModel {
            percent: None,
            level: Level::Unknown,
            expired,
        };
    };
    let limit = if input.limit > 0.0 { input.limit } else { 1.0 };
    let level = if u >= limit {
        Level::Danger
    } else if u >= limit - WARN_MARGIN {
        Level::Warn
    } else {
        Level::Ok
    };
    GaugeModel {
        percent: Some((u.clamp(0.0, 1.0) * 100.0).round() as u32),
        level,
        expired,
    }
}

/// `3 j 4 h`, `2 h 05`, `14 min`, `< 1 min`.
pub fn format_countdown(remaining_ms: f64) -> String {
    if remaining_ms < MINUTE_MS {
        "< 1 min".into()
    } else if remaining_ms < HOUR_MS {
        format!("{} min", (remaining_ms / MINUTE_MS).floor())
    } else if remaining_ms < DAY_MS {
        let h = (remaining_ms / HOUR_MS).floor();
        let m = ((remaining_ms % HOUR_MS) / MINUTE_MS).floor();
        format!("{h} h {m:02}")
    } else {
        let d = (remaining_ms / DAY_MS).floor();
        let h = ((remaining_ms % DAY_MS) / HOUR_MS).floor();
        format!("{d} j {h} h")
    }
}

pub fn reset_label(resets_at_ms: Option<f64>, now_ms: f64) -> String {
    match resets_at_ms {
        None => RESET_UNKNOWN.into(),
        Some(r) if r <= now_ms => RESET_PASSED.into(),
        Some(r) => format!("reset {}", format_countdown(r - now_ms)),
    }
}

fn from_window(w: Option<&RateLimitWindow>, limit: f64) -> GaugeInput {
    GaugeInput {
        utilization: w.map(|w| w.utilization),
        resets_at_ms: w.and_then(|w| reset_from_number(w.resets_at)),
        limit,
    }
}

fn from_live(w: Option<&LiveWindow>, limit: f64) -> GaugeInput {
    GaugeInput {
        utilization: w.map(|w| w.utilization),
        resets_at_ms: w.and_then(|w| reset_from_str(&w.resets_at)),
        limit,
    }
}

/// The two windows: the daemon's live snapshot first, else its last persisted one.
pub fn gauge_inputs(
    budget: Option<&DispatcherBudget>,
    history: Option<&RateLimitSnapshot>,
) -> GaugeInputs {
    let pick = |v: Option<f64>, d: f64| v.filter(|v| *v > 0.0).unwrap_or(d);
    let l5 = pick(budget.map(|b| b.verdict.limit5h), DEFAULT_LIMIT_5H);
    let l7 = pick(budget.map(|b| b.verdict.limit7d), DEFAULT_LIMIT_7D);
    if let Some(live) = budget.and_then(|b| b.live.as_ref()) {
        return GaugeInputs {
            source: Source::Live,
            five_hour: from_live(live.five_hour.as_ref(), l5),
            seven_day: from_live(live.seven_day.as_ref(), l7),
        };
    }
    if let Some(h) = history {
        return GaugeInputs {
            source: Source::History,
            five_hour: from_window(h.five_hour.as_ref(), l5),
            seven_day: from_window(h.seven_day.as_ref(), l7),
        };
    }
    GaugeInputs {
        source: Source::None,
        five_hour: from_window(None, l5),
        seven_day: from_window(None, l7),
    }
}

fn tone(level: Level) -> Tone {
    match level {
        Level::Ok => Tone::Ok,
        Level::Warn => Tone::Warn,
        Level::Danger => Tone::Danger,
        Level::Unknown => Tone::Muted,
    }
}

/// Wide gauge: label + percent, bar with the threshold mark, reset countdown under it.
pub fn gauge_large(ui: &mut Ui, label: &str, source: Source, input: &GaugeInput, now_ms: f64) {
    let t = theme::get();
    let expired = is_expired(input.resets_at_ms, now_ms);
    let m = compute_gauge(input, expired);
    let pct = m.percent.map_or("—".to_string(), |p| format!("{p}%"));
    let reset = reset_label(input.resets_at_ms, now_ms);
    let limit_pct = (input.limit * 100.0).round();
    let color = tone(m.level).color();
    let resp = ui
        .vertical(|ui| {
            ui.set_min_width(220.0_f32.min(ui.available_width()));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Fenêtre {label}"))
                        .small()
                        .color(t.ink_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let c = if m.level == Level::Ok { t.ink } else { color };
                    ui.label(
                        RichText::new(pct.clone())
                            .size(18.0)
                            .family(crate::theme::bold_family())
                            .color(c),
                    );
                });
            });
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 4.0, t.raised);
            if let Some(pc) = m.percent {
                let w = rect.width() * pc as f32 / 100.0;
                p.rect_filled(
                    Rect::from_min_size(rect.min, vec2(w, rect.height())),
                    4.0,
                    color,
                );
            }
            let x = rect.left() + rect.width() * (limit_pct as f32 / 100.0);
            p.line_segment(
                [pos2(x, rect.top()), pos2(x, rect.bottom())],
                egui::Stroke::new(1.0, t.ink.gamma_multiply(0.4)),
            );
            ui.label(
                RichText::new(format!("{reset} · seuil {limit_pct}%"))
                    .small()
                    .color(t.ink_faint),
            );
        })
        .response;
    let reset_txt = input.resets_at_ms.map_or("reset inconnu".to_string(), |r| {
        format!("reset le {}", format::datetime(r))
    });
    resp.on_hover_text(format!(
        "{label} : {pct} (seuil {limit_pct}%) · {reset_txt} · {}",
        source.label()
    ));
    if let Some(r) = input.resets_at_ms.filter(|r| *r > now_ms) {
        // One-shot: next minute boundary of the countdown.
        let wait = ((r - now_ms) % MINUTE_MS) as u64 + 50;
        ui.ctx().request_repaint_after(Duration::from_millis(wait));
    }
}

/// Status bar gauge: label, thin bar, percent. Reads the same inputs as `gauge_large`.
#[allow(dead_code)]
pub const MINI_W: f32 = 200.0;
/// Utilization from which a status bar window shows its warning chip.
pub const QUOTA_WARN: f64 = 0.8;

/// The two windows, the tightest (highest utilization, unknown last) first.
pub fn tightest_first(inputs: &GaugeInputs) -> [(&'static str, GaugeInput); 2] {
    let pair = [("5h", inputs.five_hour), ("7j", inputs.seven_day)];
    let key = |i: &GaugeInput| i.utilization.unwrap_or(-1.0);
    if key(&pair[1].1) > key(&pair[0].1) {
        [pair[1], pair[0]]
    } else {
        pair
    }
}

pub fn gauge_mini(ui: &mut Ui, label: &str, input: &GaugeInput, source: Source, now_ms: f64) {
    let t = theme::get();
    let expired = is_expired(input.resets_at_ms, now_ms);
    let m = compute_gauge(input, expired);
    let color = tone(m.level).color();
    let pct = m
        .percent
        .map_or("\u{2014}".to_string(), |p| format!("{p}%"));
    let resp = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(label).small().color(t.ink_faint));
            let (rect, _) = ui.allocate_exact_size(vec2(56.0, 4.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 2.0, t.raised);
            if let Some(pc) = m.percent {
                let w = rect.width() * pc as f32 / 100.0;
                p.rect_filled(
                    Rect::from_min_size(rect.min, vec2(w, rect.height())),
                    2.0,
                    color,
                );
            }
            ui.label(
                RichText::new(&pct)
                    .monospace()
                    .size(theme::SIZE_SMALL)
                    .color(t.ink_muted),
            );
            if input.resets_at_ms.is_some() && !expired && ui.available_width() > 60.0 {
                ui.label(
                    RichText::new(reset_label(input.resets_at_ms, now_ms))
                        .small()
                        .color(t.ink_faint),
                );
            }
            if !expired && input.utilization.is_some_and(|u| u >= QUOTA_WARN) {
                super::pill(ui, "quota", Tone::Warn);
            }
        })
        .response;
    let reset_txt = input.resets_at_ms.map_or("reset inconnu".to_string(), |r| {
        format!("reset le {}", format::datetime(r))
    });
    resp.on_hover_text(format!(
        "{label} : {pct} (seuil {}%) \u{b7} {reset_txt} \u{b7} {}",
        (input.limit * 100.0).round(),
        source.label()
    ));
    if let Some(r) = input.resets_at_ms.filter(|r| *r > now_ms) {
        let wait = ((r - now_ms) % MINUTE_MS) as u64 + 50;
        ui.ctx().request_repaint_after(Duration::from_millis(wait));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderMini {
    pub label: String,
    pub percent: Option<u32>,
    pub level: Level,
    pub text: String,
    pub tooltip: String,
}

/// Window kinds the status bar shows per subscription: label suffix, matcher on the window name.
const SUBSCRIPTION_WINDOWS: [(&str, &str); 2] = [("5 h", "5h"), ("7 j", "weekly")];
const ANTIGRAVITY: &str = "antigravity";

fn is_antigravity(p: &ProviderQuota) -> bool {
    p.runner == ANTIGRAVITY
        || p.groups
            .iter()
            .any(|g| g.name.to_lowercase().contains(ANTIGRAVITY))
}

/// One mini gauge per Antigravity window kind (5 h, 7 j), merged over every provider and profile that
/// reads the subscription, on the tightest window.
pub fn summarize_provider_quotas(quotas: &ProviderQuotas, now_ms: f64) -> Vec<ProviderMini> {
    let windows: Vec<_> = quotas
        .providers
        .iter()
        .filter(|p| is_antigravity(p))
        .flat_map(|p| &p.groups)
        .flat_map(|g| &g.windows)
        .filter(|w| w.remaining_fraction.is_finite())
        .collect();
    let mut out = Vec::with_capacity(SUBSCRIPTION_WINDOWS.len());
    for (suffix, needle) in SUBSCRIPTION_WINDOWS {
        let mut matching: Vec<_> = windows
            .iter()
            .filter(|w| w.window.to_lowercase().contains(needle))
            .collect();
        matching.sort_by(|a, b| a.remaining_fraction.total_cmp(&b.remaining_fraction));
        let Some(tightest) = matching.first() else {
            continue;
        };
        let used = (1.0 - tightest.remaining_fraction).clamp(0.0, 1.0);
        let pct = (used * 100.0).round() as u32;
        let level = if used >= 0.85 {
            Level::Danger
        } else if used >= 0.65 {
            Level::Warn
        } else {
            Level::Ok
        };
        let reset = reset_label(
            tightest.reset_at.as_deref().and_then(reset_from_str),
            now_ms,
        );
        out.push(ProviderMini {
            label: format!("Antigravity {suffix}"),
            percent: Some(pct),
            level,
            text: format!("{pct}%"),
            tooltip: format!(
                "{} ({}) : {pct}% · {reset}",
                tightest.label, tightest.window
            ),
        });
    }
    out
}

pub fn provider_mini(ui: &mut Ui, item: &ProviderMini) {
    let t = theme::get();
    let color = tone(item.level).color();
    let resp = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(RichText::new(&item.label).small().color(t.ink_faint));
            if let Some(pc) = item.percent {
                let (rect, _) = ui.allocate_exact_size(vec2(36.0, 4.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 2.0, t.raised);
                let w = rect.width() * pc as f32 / 100.0;
                p.rect_filled(
                    Rect::from_min_size(rect.min, vec2(w, rect.height())),
                    2.0,
                    color,
                );
            }
            ui.label(
                RichText::new(&item.text)
                    .monospace()
                    .size(theme::SIZE_SMALL)
                    .color(t.ink_muted),
            );
        })
        .response;
    resp.on_hover_text(&item.tooltip);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::LiveRateLimit;

    const NOW: f64 = 1_793_000_000_000.0;

    fn budget(live: bool, l5: f64, l7: f64) -> DispatcherBudget {
        let mut b = DispatcherBudget::default();
        b.verdict.limit5h = l5;
        b.verdict.limit7d = l7;
        if live {
            b.live = Some(LiveRateLimit {
                five_hour: Some(LiveWindow {
                    utilization: 0.62,
                    resets_at: "2026-11-06T14:14:00.000Z".into(),
                }),
                ..Default::default()
            });
        }
        b
    }

    #[test]
    fn reset_reading() {
        assert_eq!(
            reset_from_number(1_757_500_000.0),
            Some(1_757_500_000_000.0)
        );
        assert_eq!(
            reset_from_number(1_757_500_000_000.0),
            Some(1_757_500_000_000.0)
        );
        assert_eq!(
            reset_from_str("2026-11-06T14:14:00.000Z"),
            format::parse_rfc3339("2026-11-06T14:14:00Z")
        );
        assert_eq!(reset_from_number(0.0), None);
        assert_eq!(reset_from_str("not a date"), None);
    }

    #[test]
    fn gauge_levels() {
        let g = |u: Option<f64>, limit| GaugeInput {
            utilization: u,
            resets_at_ms: None,
            limit,
        };
        let m = compute_gauge(&g(Some(0.624), 0.8), false);
        assert_eq!((m.percent, m.level), (Some(62), Level::Ok));
        assert_eq!(compute_gauge(&g(Some(0.7), 0.8), false).level, Level::Warn);
        assert_eq!(
            compute_gauge(&g(Some(0.8), 0.8), false).level,
            Level::Danger
        );
        let over = compute_gauge(&g(Some(1.3), 0.8), false);
        assert_eq!((over.percent, over.level), (Some(100), Level::Danger));
        assert_eq!(compute_gauge(&g(None, 0.8), false).level, Level::Unknown);
        let e = compute_gauge(&g(Some(0.95), 0.8), true);
        assert_eq!(
            (e.percent, e.level, e.expired),
            (None, Level::Unknown, true)
        );
    }

    #[test]
    fn countdown() {
        assert_eq!(format_countdown(30_000.0), "< 1 min");
        assert_eq!(format_countdown(14.0 * MINUTE_MS + 59_000.0), "14 min");
        assert_eq!(format_countdown(2.0 * HOUR_MS + 5.0 * MINUTE_MS), "2 h 05");
        assert_eq!(
            format_countdown(3.0 * DAY_MS + 4.0 * HOUR_MS + 10.0 * MINUTE_MS),
            "3 j 4 h"
        );
        assert_eq!(
            reset_label(Some(NOW + 2.0 * HOUR_MS + 14.0 * MINUTE_MS), NOW),
            "reset 2 h 14"
        );
        assert_eq!(reset_label(Some(NOW), NOW), RESET_PASSED);
        assert_eq!(reset_label(None, NOW), RESET_UNKNOWN);
        assert!(is_expired(Some(NOW - 1.0), NOW) && !is_expired(None, NOW));
        let r = NOW + 2.0 * HOUR_MS + 14.0 * MINUTE_MS + 30_000.0;
        assert_eq!(
            reset_label(Some(r), NOW),
            reset_label(Some(r), NOW + 20_000.0)
        );
    }

    #[test]
    fn tightest_window_comes_first() {
        let i = |u: Option<f64>| GaugeInput {
            utilization: u,
            ..Default::default()
        };
        let mut inputs = GaugeInputs {
            source: Source::Live,
            five_hour: i(Some(0.1)),
            seven_day: i(Some(0.72)),
        };
        assert_eq!(tightest_first(&inputs)[0].0, "7j");
        inputs.seven_day = i(None);
        assert_eq!(tightest_first(&inputs)[0].0, "5h");
    }

    #[test]
    fn inputs_live_history_none() {
        let i = gauge_inputs(Some(&budget(true, 0.8, 0.9)), None);
        assert_eq!(i.source, Source::Live);
        assert_eq!(i.five_hour.utilization, Some(0.62));
        assert_eq!(
            i.five_hour.resets_at_ms,
            format::parse_rfc3339("2026-11-06T14:14:00Z")
        );
        assert_eq!(i.seven_day.limit, 0.9);
        let h = RateLimitSnapshot {
            five_hour: Some(RateLimitWindow {
                utilization: 0.42,
                resets_at: 1_762_430_000.0,
            }),
            ..Default::default()
        };
        let i = gauge_inputs(Some(&budget(false, 0.0, 0.0)), Some(&h));
        assert_eq!(i.source, Source::History);
        assert_eq!(i.five_hour.resets_at_ms, Some(1_762_430_000_000.0));
        assert_eq!(i.five_hour.limit, DEFAULT_LIMIT_5H);
        assert_eq!(i.seven_day.utilization, None);
        assert_eq!(gauge_inputs(None, None).source, Source::None);
    }

    #[test]
    fn provider_quotas_summary() {
        use crate::api::types::{QuotaGroup, QuotaWindow};
        let window = |window: &str, remaining_fraction: f64| QuotaWindow {
            window: window.into(),
            remaining_fraction,
            ..Default::default()
        };
        let agy =
            |provider: &str, runner: &str, group: &str, windows: Vec<QuotaWindow>| ProviderQuota {
                provider: provider.into(),
                runner: runner.into(),
                groups: vec![QuotaGroup {
                    name: group.into(),
                    windows,
                }],
                ..Default::default()
            };
        let q = ProviderQuotas {
            providers: vec![
                agy(
                    "agy",
                    "antigravity",
                    "Gemini Models",
                    vec![window("weekly", 0.47), window("5h", 0.25)],
                ),
                agy(
                    "hermes-art-agy",
                    "hermes",
                    "Antigravity subscription",
                    vec![window("Gemini (Weekly)", 0.44), window("Gemini (5h)", 0.5)],
                ),
                agy(
                    "hermes-claude",
                    "hermes",
                    "Claude",
                    vec![window("Current week", 0.0)],
                ),
                ProviderQuota {
                    provider: "free".into(),
                    runner: "claude".into(),
                    ..Default::default()
                },
                ProviderQuota {
                    provider: "broken".into(),
                    runner: "gemini".into(),
                    error: Some("no key".into()),
                    ..Default::default()
                },
            ],
        };
        let s = summarize_provider_quotas(&q, NOW);
        assert_eq!(s.len(), 2);
        assert_eq!(
            (s[0].label.as_str(), s[0].percent, s[0].level),
            ("Antigravity 5 h", Some(75), Level::Warn)
        );
        assert_eq!(
            (s[1].label.as_str(), s[1].percent, s[1].level),
            ("Antigravity 7 j", Some(56), Level::Ok)
        );
        assert!(summarize_provider_quotas(&ProviderQuotas::default(), NOW).is_empty());
    }
}
