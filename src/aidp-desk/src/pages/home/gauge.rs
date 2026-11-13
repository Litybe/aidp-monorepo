//! Port of `lib/gauge.ts` (pure maths) plus a radial gauge drawn with the egui painter.
use crate::api::types::{DispatcherBudget, RateLimitSnapshot};
use crate::format;
use crate::ui::Tone;
use egui::{pos2, Pos2, Shape, Stroke, Ui, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Danger,
    Unknown,
}

impl Level {
    pub fn tone(self) -> Tone {
        match self {
            Level::Ok => Tone::Ok,
            Level::Warn => Tone::Warn,
            Level::Danger => Tone::Danger,
            Level::Unknown => Tone::Muted,
        }
    }
}

/// One window: utilization 0..1, reset in ms since epoch, dispatcher threshold 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaugeInput {
    pub utilization: Option<f64>,
    pub resets_at_ms: Option<f64>,
    pub limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaugeModel {
    pub percent: Option<u32>,
    pub level: Level,
    pub resets_at_ms: Option<f64>,
    pub expired: bool,
}

pub const DEFAULT_LIMIT_5H: f64 = 0.8;
pub const DEFAULT_LIMIT_7D: f64 = 0.9;
/// Below the limit by less than this, the gauge warns.
pub const WARN_MARGIN: f64 = 0.15;
/// A number below this is UNIX seconds, above it milliseconds.
const SECONDS_MS_PIVOT: f64 = 1e11;

/// Reset instant in ms from UNIX seconds or ms.
pub fn reset_ms_from_number(v: f64) -> Option<f64> {
    if !v.is_finite() || v <= 0.0 {
        return None;
    }
    Some(if v < SECONDS_MS_PIVOT { v * 1000.0 } else { v })
}

/// Reset instant in ms from an RFC 3339 string.
pub fn reset_ms_from_str(s: &str) -> Option<f64> {
    format::parse_rfc3339(s)
}

pub fn is_expired(resets_at_ms: Option<f64>, now_ms: f64) -> bool {
    resets_at_ms.is_some_and(|r| r <= now_ms)
}

pub fn compute_gauge(input: GaugeInput, expired: bool) -> GaugeModel {
    match input.utilization {
        Some(u) if u.is_finite() && !expired => {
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
                resets_at_ms: input.resets_at_ms,
                expired,
            }
        }
        _ => GaugeModel {
            percent: None,
            level: Level::Unknown,
            resets_at_ms: input.resets_at_ms,
            expired,
        },
    }
}

const MINUTE_MS: f64 = 60_000.0;
const HOUR_MS: f64 = 60.0 * MINUTE_MS;
const DAY_MS: f64 = 24.0 * HOUR_MS;

/// `3 j 4 h`, `2 h 05`, `14 min`, `< 1 min`.
pub fn format_countdown(ms: f64) -> String {
    if ms < MINUTE_MS {
        "< 1 min".into()
    } else if ms < HOUR_MS {
        format!("{} min", (ms / MINUTE_MS).floor())
    } else if ms < DAY_MS {
        format!(
            "{} h {:02}",
            (ms / HOUR_MS).floor(),
            ((ms % HOUR_MS) / MINUTE_MS).floor()
        )
    } else {
        format!(
            "{} j {} h",
            (ms / DAY_MS).floor(),
            ((ms % DAY_MS) / HOUR_MS).floor()
        )
    }
}

pub const RESET_UNKNOWN: &str = "reset inconnu";
pub const RESET_PASSED: &str = "fenêtre réinitialisée";

pub fn reset_label(resets_at_ms: Option<f64>, now_ms: f64) -> String {
    match resets_at_ms {
        None => RESET_UNKNOWN.into(),
        Some(r) if r <= now_ms => RESET_PASSED.into(),
        Some(r) => format!("reset {}", format_countdown(r - now_ms)),
    }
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

/// The two windows: the daemon's live snapshot first, else its last persisted one.
pub fn gauge_inputs(
    budget: Option<&DispatcherBudget>,
    history: Option<&RateLimitSnapshot>,
) -> GaugeInputs {
    let pick = |v: Option<f64>, default: f64| v.filter(|l| *l > 0.0).unwrap_or(default);
    let l5 = pick(budget.map(|b| b.verdict.limit5h), DEFAULT_LIMIT_5H);
    let l7 = pick(budget.map(|b| b.verdict.limit7d), DEFAULT_LIMIT_7D);
    let none = |limit| GaugeInput {
        utilization: None,
        resets_at_ms: None,
        limit,
    };
    if let Some(live) = budget.and_then(|b| b.live.as_ref()) {
        let w = |w: &Option<crate::api::types::LiveWindow>, limit| {
            w.as_ref().map_or(none(limit), |w| GaugeInput {
                utilization: Some(w.utilization),
                resets_at_ms: reset_ms_from_str(&w.resets_at),
                limit,
            })
        };
        return GaugeInputs {
            source: Source::Live,
            five_hour: w(&live.five_hour, l5),
            seven_day: w(&live.seven_day, l7),
        };
    }
    if let Some(h) = history {
        let w = |w: &Option<crate::api::types::RateLimitWindow>, limit| {
            w.as_ref().map_or(none(limit), |w| GaugeInput {
                utilization: Some(w.utilization),
                resets_at_ms: reset_ms_from_number(w.resets_at),
                limit,
            })
        };
        return GaugeInputs {
            source: Source::History,
            five_hour: w(&h.five_hour, l5),
            seven_day: w(&h.seven_day, l7),
        };
    }
    GaugeInputs {
        source: Source::None,
        five_hour: none(l5),
        seven_day: none(l7),
    }
}

/// Points of an arc, angles in radians (0 = right, clockwise on screen).
pub fn arc_points(c: Pos2, r: f32, from: f32, to: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

/// Gauge sweeps 270 degrees, opening at the bottom.
const START: f32 = std::f32::consts::PI * 0.75;
const SWEEP: f32 = std::f32::consts::PI * 1.5;

/// Radial gauge: track, value arc coloured by level, tick at the threshold, percent in the middle,
/// reset line next to it. Static: no animation.
pub fn draw(ui: &mut Ui, label: &str, g: &GaugeInput, source: Source, now_ms: f64) {
    let t = crate::theme::get();
    let reset = reset_label(g.resets_at_ms, now_ms);
    let m = compute_gauge(*g, is_expired(g.resets_at_ms, now_ms));
    let color = m.level.tone().color();
    ui.horizontal(|ui| {
        let size = 84.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        let (c, r) = (rect.center(), size / 2.0 - 6.0);
        let p = ui.painter();
        p.add(Shape::line(
            arc_points(c, r, START, START + SWEEP, 48),
            Stroke::new(7.0, t.raised),
        ));
        if let Some(pc) = m.percent.filter(|p| *p > 0) {
            p.add(Shape::line(
                arc_points(c, r, START, START + SWEEP * pc as f32 / 100.0, 48),
                Stroke::new(7.0, color),
            ));
        }
        let a = START + SWEEP * g.limit.clamp(0.0, 1.0) as f32;
        p.line_segment(
            [
                pos2(c.x + (r - 7.0) * a.cos(), c.y + (r - 7.0) * a.sin()),
                pos2(c.x + (r + 7.0) * a.cos(), c.y + (r + 7.0) * a.sin()),
            ],
            Stroke::new(1.5, t.ink),
        );
        let text = m.percent.map_or("—".to_string(), |p| format!("{p}%"));
        p.text(
            c,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(18.0),
            if m.level == Level::Unknown {
                t.ink_faint
            } else {
                color
            },
        );
        resp.on_hover_text(format!(
            "{label} : seuil {}% · {} · {}",
            (g.limit * 100.0).round(),
            g.resets_at_ms
                .map_or("reset inconnu".to_string(), |r| format!(
                    "reset le {}",
                    format::datetime(r)
                )),
            source.label()
        ));
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(format!("Fenêtre {label}")).strong());
            ui.label(egui::RichText::new(reset).small().color(t.ink_faint));
            ui.label(
                egui::RichText::new(format!("seuil {}%", (g.limit * 100.0).round()))
                    .small()
                    .color(t.ink_faint),
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::{LiveRateLimit, LiveWindow, RateLimitWindow};

    fn input(u: Option<f64>, limit: f64) -> GaugeInput {
        GaugeInput {
            utilization: u,
            resets_at_ms: Some(1.0),
            limit,
        }
    }

    #[test]
    fn levels_follow_the_limit() {
        let lvl = |u, l| compute_gauge(input(Some(u), l), false).level;
        assert_eq!(lvl(0.5, 0.8), Level::Ok);
        assert_eq!(lvl(0.66, 0.8), Level::Warn);
        assert_eq!(lvl(0.8, 0.8), Level::Danger);
        assert_eq!(lvl(0.99, 0.0), Level::Warn); // limit 0 -> 1
        assert_eq!(
            compute_gauge(input(Some(0.426), 0.8), false).percent,
            Some(43)
        );
        assert_eq!(
            compute_gauge(input(Some(1.7), 0.8), false).percent,
            Some(100)
        );
    }

    #[test]
    fn unknown_when_missing_or_expired() {
        let m = compute_gauge(input(None, 0.8), false);
        assert_eq!((m.percent, m.level), (None, Level::Unknown));
        let m = compute_gauge(input(Some(0.5), 0.8), true);
        assert_eq!(
            (m.percent, m.level, m.expired),
            (None, Level::Unknown, true)
        );
    }

    #[test]
    fn reset_instants() {
        assert_eq!(
            reset_ms_from_number(1_700_000_000.0),
            Some(1_700_000_000_000.0)
        );
        assert_eq!(
            reset_ms_from_number(1_700_000_000_000.0),
            Some(1_700_000_000_000.0)
        );
        assert_eq!(reset_ms_from_number(0.0), None);
        assert_eq!(reset_ms_from_str("nope"), None);
        assert!(reset_ms_from_str("2026-11-13T10:00:00Z").is_some());
    }

    #[test]
    fn countdown_and_labels() {
        assert_eq!(format_countdown(30_000.0), "< 1 min");
        assert_eq!(format_countdown(14.0 * MINUTE_MS), "14 min");
        assert_eq!(format_countdown(2.0 * HOUR_MS + 5.0 * MINUTE_MS), "2 h 05");
        assert_eq!(format_countdown(3.0 * DAY_MS + 4.0 * HOUR_MS), "3 j 4 h");
        assert_eq!(reset_label(None, 5.0), RESET_UNKNOWN);
        assert_eq!(reset_label(Some(5.0), 5.0), RESET_PASSED);
        assert_eq!(reset_label(Some(60_005.0), 5.0), "reset 1 min");
    }

    #[test]
    fn inputs_prefer_live_then_history_then_none() {
        let mut b = DispatcherBudget::default();
        let a = gauge_inputs(Some(&b), None);
        assert_eq!(a.source, Source::None);
        assert_eq!((a.five_hour.limit, a.seven_day.limit), (0.8, 0.9));
        let h = RateLimitSnapshot {
            five_hour: Some(RateLimitWindow {
                utilization: 0.3,
                resets_at: 1_700_000_000.0,
            }),
            ..Default::default()
        };
        let a = gauge_inputs(Some(&b), Some(&h));
        assert_eq!(a.source, Source::History);
        assert_eq!(a.five_hour.utilization, Some(0.3));
        assert_eq!(a.five_hour.resets_at_ms, Some(1_700_000_000_000.0));
        assert_eq!(a.seven_day.utilization, None);
        b.verdict.limit5h = 0.5;
        b.live = Some(LiveRateLimit {
            five_hour: Some(LiveWindow {
                utilization: 0.1,
                resets_at: "2026-11-13T10:00:00Z".into(),
            }),
            ..Default::default()
        });
        let a = gauge_inputs(Some(&b), Some(&h));
        assert_eq!(a.source, Source::Live);
        assert_eq!(
            (a.five_hour.utilization, a.five_hour.limit),
            (Some(0.1), 0.5)
        );
    }

    #[test]
    fn arc_ends() {
        let p = arc_points(pos2(0.0, 0.0), 10.0, 0.0, std::f32::consts::PI, 4);
        assert_eq!(p.len(), 5);
        assert!((p[0].x - 10.0).abs() < 1e-4 && (p[4].x + 10.0).abs() < 1e-4);
    }
}
