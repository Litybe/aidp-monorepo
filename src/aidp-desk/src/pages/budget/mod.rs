//! Page « Budget »: port of `pages/budget/**` (+ `BarChart`, `Gauge`). Gauges 5 h / 7 j, four bar charts
//! (painter, no animation), top costly issues, Pixellab balance, cost anomalies, ceilings form.
mod form;

use crate::api::client::ApiError;
use crate::api::keys;
use crate::api::types::{DispatcherBudget, RateLimitSnapshot};
use crate::cx::Cx;
use crate::store::{Query, State};
use crate::ui::gauge::{self, gauge_inputs, gauge_large};
use crate::{format, theme, ui};
use egui::{vec2, RichText, Sense, Ui};
use form::{BudgetSettings, Form};
use serde::Deserialize;
use serde_json::Value;

/// Window of the usage charts.
pub const USAGE_DAYS: u32 = 30;
const DAY_MS: f64 = 86_400_000.0;

/// `YYYY-MM-DD` of `days` days ago (UTC); the daemon expands a bare date to midnight UTC.
pub fn since_date(days: u32, now_ms: f64) -> String {
    // `format::datetime` gives `dd/mm/yyyy hh:mm` (UTC).
    let s = format::datetime(now_ms - f64::from(days) * DAY_MS);
    let date = s.split(' ').next().unwrap_or("");
    let mut p = date.split('/');
    match (p.next(), p.next(), p.next()) {
        (Some(d), Some(m), Some(y)) => format!("{y}-{m}-{d}"),
        _ => String::new(),
    }
}

/// One bucket of `GET /api/usage?groupBy=`; `key` depends on the grouping.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Bucket {
    pub key: String,
    pub label: Option<String>,
    pub total_tokens: f64,
    pub sessions: u32,
    pub runs: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub buckets: Vec<Bucket>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub label: String,
    pub value: f64,
}

/// Bars from buckets: the label is the bucket's own, or its key.
pub fn bucket_bars(buckets: &[Bucket], limit: usize) -> Vec<Bar> {
    buckets
        .iter()
        .take(limit)
        .map(|b| Bar {
            label: b.label.clone().unwrap_or_else(|| b.key.clone()),
            value: b.total_tokens,
        })
        .collect()
}

/// Per-day bars keep the daemon order (ascending dates), cut to the last `limit` days.
pub fn day_bars(buckets: &[Bucket], limit: usize) -> Vec<Bar> {
    bucket_bars(&buckets[buckets.len().saturating_sub(limit)..], limit)
}

/// The most expensive buckets first, whatever the order the daemon used.
pub fn top_buckets(buckets: &[Bucket], limit: usize) -> Vec<Bucket> {
    let mut v = buckets.to_vec();
    v.sort_by(|a, b| {
        b.total_tokens
            .total_cmp(&a.total_tokens)
            .then_with(|| a.key.cmp(&b.key))
    });
    v.truncate(limit);
    v
}

/// Bar widths in percent of the largest value (0 when every value is 0).
pub fn bar_widths(items: &[Bar]) -> Vec<f64> {
    let max = items.iter().fold(0.0_f64, |m, i| m.max(i.value));
    items
        .iter()
        .map(|i| {
            if max > 0.0 {
                (i.value.max(0.0) / max * 1000.0).round() / 10.0
            } else {
                0.0
            }
        })
        .collect()
}

/// fr-FR compact: `950`, `1,2 k`, `3 M`, `1,5 Md`.
pub fn format_tokens(v: f64) -> String {
    let (n, unit) = if v >= 1e9 {
        (v / 1e9, " Md")
    } else if v >= 1e6 {
        (v / 1e6, " M")
    } else if v >= 1e3 {
        (v / 1e3, " k")
    } else {
        (v, "")
    };
    format!("{}{unit}", format::number(n, 1))
}

/// `GH-214` -> `#214`.
pub fn ticket_label(key: &str) -> String {
    match key.strip_prefix("GH-") {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("#{n}"),
        _ => key.to_string(),
    }
}

pub fn verdict_label(v: &str) -> &str {
    match v {
        "allow" => "lancements autorisés",
        "conservative" => "prudent",
        "wait" => "en attente de fenêtre",
        "paused" => "en pause",
        "" => "pas encore de tick",
        other => other,
    }
}

/// `GET /api/pixellab/balance`.
pub fn describe_balance(b: &Value) -> String {
    match b {
        Value::Number(n) => format!("{} générations restantes", n.as_f64().unwrap_or(0.0)),
        Value::String(s) => s.clone(),
        Value::Object(m) => m
            .iter()
            .filter_map(|(k, v)| match v {
                Value::Number(n) => Some(format!("{k} : {n}")),
                Value::String(s) => Some(format!("{k} : {s}")),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" · "),
        _ => "inconnu".into(),
    }
}

/// Lines of `GET /api/cost/anomalies`: a list of `{ticketKey, message}`, or the daemon's report
/// (`points` with `flagged`).
pub fn anomaly_lines(body: &Value) -> Vec<String> {
    let items = match body {
        Value::Array(a) => a.as_slice(),
        Value::Object(o) => o
            .get("items")
            .and_then(Value::as_array)
            .map_or(&[][..], |v| v),
        _ => &[],
    };
    let mut out: Vec<String> = items
        .iter()
        .filter_map(|i| {
            let msg = i.get("message")?.as_str()?;
            Some(match i.get("ticketKey").and_then(Value::as_str) {
                Some(k) if !k.is_empty() => format!("{} : {msg}", ticket_label(k)),
                _ => msg.to_string(),
            })
        })
        .collect();
    if let Some(points) = body.get("points").and_then(Value::as_array) {
        out.extend(points.iter().filter_map(|p| {
            if p.get("flagged")?.as_bool()? {
                let tokens = p.get("totalTokens").and_then(Value::as_f64).unwrap_or(0.0);
                let z = p.get("modifiedZ").and_then(Value::as_f64).unwrap_or(0.0);
                let key = p.get("key").and_then(Value::as_str).unwrap_or("?");
                Some(format!(
                    "{} : {} tokens (écart {})",
                    ticket_label(key),
                    format_tokens(tokens),
                    format::number(z, 1)
                ))
            } else {
                None
            }
        }));
    }
    out
}

/// Loading / error / data view; a route the daemon does not serve yet (404, and 400 when `soft400`)
/// reads « bientôt disponible ». True on "Réessayer".
fn soft_ui<T>(ui: &mut Ui, q: &Query<T>, soft400: bool, add: impl FnOnce(&mut Ui, &T)) -> bool {
    if let (State::Error, Some(e)) = (q.state, &q.error) {
        if q.data.is_none() && (e.is_not_found() || (soft400 && e.status() == Some(400))) {
            ui::muted(ui, "bientôt disponible");
            return false;
        }
    }
    ui::query_ui(ui, q, add)
}

fn section_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .family(crate::theme::bold_family())
            .size(15.0),
    );
    ui.add_space(4.0);
}

/// Horizontal bars with the painter: label, track + fill, value. Nothing redrawn but on new data.
pub fn bar_chart(ui: &mut Ui, items: &[Bar]) {
    if items.is_empty() {
        ui.label(
            RichText::new("aucune donnée")
                .small()
                .color(theme::get().ink_faint),
        );
        return;
    }
    let t = theme::get();
    let widths = bar_widths(items);
    for (item, w) in items.iter().zip(widths) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        let p = ui.painter();
        let label_w = (rect.width() * 0.34).min(144.0);
        let value_w = 64.0;
        let font = egui::TextStyle::Small.resolve(ui.style());
        let label_rect = egui::Rect::from_min_size(rect.min, vec2(label_w, rect.height()));
        p.with_clip_rect(label_rect).text(
            label_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            &item.label,
            font.clone(),
            t.ink_soft,
        );
        let track = egui::Rect::from_min_max(
            egui::pos2(rect.left() + label_w + 8.0, rect.center().y - 4.0),
            egui::pos2(rect.right() - value_w - 8.0, rect.center().y + 4.0),
        );
        if track.width() > 0.0 {
            p.rect_filled(track, 2.0, t.raised);
            p.rect_filled(
                egui::Rect::from_min_size(
                    track.min,
                    vec2(track.width() * w as f32 / 100.0, track.height()),
                ),
                2.0,
                t.accent,
            );
        }
        p.text(
            rect.right_center(),
            egui::Align2::RIGHT_CENTER,
            format_tokens(item.value),
            font,
            t.ink,
        );
        resp.on_hover_text(format!("{} : {}", item.label, format_tokens(item.value)));
    }
}

#[derive(Default)]
pub struct BudgetPage {
    from: String,
    form: Option<Form>,
    err: Option<ApiError>,
    saved: Option<(bool, bool)>,
}

#[derive(Clone, Copy)]
enum Kind {
    Days,
    Plain,
}

impl BudgetPage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.from.is_empty() {
            self.from = since_date(USAGE_DAYS, format::now_ms());
        }
        ui::page_title(ui, "Budget");
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.gauges(ui, cx);
                crate::pages::home::quotas_card(ui, cx);
                ui.add_space(theme::GAP);
                self.chart(ui, cx, "Tokens par jour", "day", Kind::Days);
                ui.add_space(theme::GAP);
                if ui.available_width() < theme::BP_STACK {
                    self.chart(ui, cx, "Par route", "route", Kind::Plain);
                    self.chart(ui, cx, "Par stage", "stage", Kind::Plain);
                    self.chart(ui, cx, "Par modèle", "model", Kind::Plain);
                } else {
                    ui.columns(3, |cols| {
                        self.chart(&mut cols[0], cx, "Par route", "route", Kind::Plain);
                        self.chart(&mut cols[1], cx, "Par stage", "stage", Kind::Plain);
                        self.chart(&mut cols[2], cx, "Par modèle", "model", Kind::Plain);
                    });
                }
                ui.add_space(theme::GAP);
                self.top_issues(ui, cx);
                ui.add_space(theme::GAP);
                if ui.available_width() < theme::BP_STACK {
                    self.pixellab(ui, cx);
                    ui.add_space(theme::GAP);
                    self.anomalies(ui, cx);
                } else {
                    ui.columns(2, |cols| {
                        self.pixellab(&mut cols[0], cx);
                        self.anomalies(&mut cols[1], cx);
                    });
                }
                ui.add_space(theme::GAP);
                self.settings(ui, cx);
            });
    }

    fn gauges(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let q = cx.get::<DispatcherBudget>(keys::DISPATCHER_BUDGET, "/dispatcher/budget");
        let needs_history = q.data.as_ref().is_some_and(|b| b.live.is_none());
        let history = needs_history.then(|| {
            cx.get::<Vec<RateLimitSnapshot>>("usage/rate-limit", "/usage/rate-limit?limit=1")
        });
        let last = history
            .as_ref()
            .and_then(|h| h.data.as_ref()?.first().cloned());
        let retry = ui::card(ui, |ui| {
            section_title(ui, "Fenêtres 5 h et 7 j");
            ui::query_ui(ui, &q, |ui, b| {
                let inputs = gauge_inputs(Some(b), last.as_ref());
                let now = format::now_ms();
                if ui.available_width() < theme::BP_NARROW {
                    gauge_large(ui, "5h", inputs.source, &inputs.five_hour, now);
                    gauge_large(ui, "7j", inputs.source, &inputs.seven_day, now);
                } else {
                    ui.columns(2, |c| {
                        gauge_large(&mut c[0], "5h", inputs.source, &inputs.five_hour, now);
                        gauge_large(&mut c[1], "7j", inputs.source, &inputs.seven_day, now);
                    });
                }
                if inputs.source == gauge::Source::None {
                    ui::muted(ui, "aucun relevé");
                }
                ui.separator();
                let v = &b.verdict;
                egui::Grid::new("verdict").num_columns(2).show(ui, |ui| {
                    let t = theme::get();
                    let row = |ui: &mut Ui, k: &str, val: String| {
                        ui.label(RichText::new(k).color(t.ink_muted));
                        ui.add(egui::Label::new(val).wrap());
                        ui.end_row();
                    };
                    row(
                        ui,
                        "Verdict du dispatcher",
                        verdict_label(&v.verdict).into(),
                    );
                    row(
                        ui,
                        "Raison",
                        if v.why.is_empty() {
                            "—".into()
                        } else {
                            v.why.clone()
                        },
                    );
                    row(
                        ui,
                        "Seuils 5h / 7j",
                        format!(
                            "{}% / {}%",
                            (v.limit5h * 100.0).round(),
                            (v.limit7d * 100.0).round()
                        ),
                    );
                    row(ui, "Lancements max", v.max_launches.to_string());
                });
            })
        });
        if retry {
            cx.store.retry(keys::DISPATCHER_BUDGET);
        }
    }

    fn chart(&mut self, ui: &mut Ui, cx: &mut Cx, title: &str, group: &str, kind: Kind) {
        let key = format!("{}/{group}/{}", keys::USAGE, self.from);
        let q = cx.get::<Usage>(&key, &format!("/usage?groupBy={group}&from={}", self.from));
        let retry = ui::card(ui, |ui| {
            section_title(ui, title);
            soft_ui(ui, &q, true, |ui, u| {
                let bars = match kind {
                    Kind::Days => day_bars(&u.buckets, 14),
                    Kind::Plain => bucket_bars(&u.buckets, 12),
                };
                bar_chart(ui, &bars);
            })
        });
        if retry {
            cx.store.retry(&key);
        }
    }

    fn top_issues(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let key = format!("{}/ticket/{}", keys::USAGE, self.from);
        let q = cx.get::<Usage>(&key, &format!("/usage?groupBy=ticket&from={}", self.from));
        let mut open: Option<String> = None;
        let retry = ui::card(ui, |ui| {
            section_title(ui, "Issues les plus chères");
            soft_ui(ui, &q, true, |ui, u| {
                let top = top_buckets(&u.buckets, 8);
                if top.is_empty() {
                    ui::muted(ui, "aucune donnée");
                    return;
                }
                egui::Grid::new("top-issues")
                    .num_columns(3)
                    .striped(true)
                    .min_col_width(80.0)
                    .show(ui, |ui| {
                        for h in ["Issue", "Tokens", "Sessions"] {
                            ui.label(RichText::new(h).small().color(theme::get().ink_muted));
                        }
                        ui.end_row();
                        for b in &top {
                            let r = if b.key == "unknown" {
                                ui.label("inconnue")
                            } else {
                                let r = ui.link(ticket_label(&b.key));
                                if r.clicked() {
                                    open = Some(b.key.clone());
                                }
                                r
                            };
                            if !b.runs.is_empty() {
                                r.on_hover_text(format!("Runs : {}", b.runs.join(", ")));
                            }
                            ui.label(format_tokens(b.total_tokens));
                            ui.label(b.sessions.to_string());
                            ui.end_row();
                        }
                    });
            })
        });
        if retry {
            cx.store.retry(&key);
        }
        if let Some(k) = open {
            cx.open_issue(&k);
        }
    }

    fn pixellab(&mut self, ui: &mut Ui, cx: &mut Cx) {
        #[derive(Default, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        struct Balance {
            balance: Value,
            recorded_at: Option<String>,
            min_reserve: Option<f64>,
        }
        let q = cx.get::<Balance>("pixellab", "/pixellab/balance");
        let retry = ui::card(ui, |ui| {
            section_title(ui, "Crédits Pixellab");
            soft_ui(ui, &q, false, |ui, b| {
                let mut s = describe_balance(&b.balance);
                if let Some(r) = b.min_reserve {
                    s += &format!(" · réserve minimale {r}");
                }
                if let Some(r) = b.recorded_at.as_deref().filter(|r| !r.is_empty()) {
                    s += &format!(" · relevé {r}");
                }
                ui.label(s);
            })
        });
        if retry {
            cx.store.retry("pixellab");
        }
    }

    fn anomalies(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let key = format!("{}/anomalies", keys::BUDGET);
        let q = cx.get::<Value>(&key, "/cost/anomalies");
        let retry = ui::card(ui, |ui| {
            section_title(ui, "Anomalies de coût");
            soft_ui(ui, &q, false, |ui, body| {
                let lines = anomaly_lines(body);
                if lines.is_empty() {
                    ui::muted(ui, "Aucune anomalie.");
                }
                for l in lines {
                    ui.label(RichText::new(l).small().color(theme::get().running));
                }
            })
        });
        if retry {
            cx.store.retry(&key);
        }
    }

    fn settings(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let key = keys::settings("budget");
        let q = cx.get::<BudgetSettings>(&key, "/settings/budget");
        // Last refusal / success of the save, kept until the next one.
        if let crate::actions::ActionState::Failed(e) = cx.action_state(form::SAVE_ID) {
            self.err = Some(e);
        }
        if let Some(r) = cx.actions.take_result(form::SAVE_ID) {
            let flag = |k: &str| r.get(k).and_then(Value::as_bool).unwrap_or(false);
            self.saved = Some((flag("reloadRequired"), flag("changed")));
            self.err = None;
            cx.invalidate(&key);
        }
        let mut body: Option<Value> = None;
        let retry = ui::card(ui, |ui| {
            section_title(ui, "Plafonds et planification");
            soft_ui(ui, &q, false, |ui, s| {
                let f = self.form.get_or_insert_with(|| Form::from_settings(s));
                if form::show(ui, cx, f, self.err.as_ref(), self.saved) {
                    body = f.build();
                }
            })
        });
        if retry {
            cx.store.retry(&key);
        }
        if let Some(b) = body {
            self.err = None;
            self.saved = None;
            cx.put(form::SAVE_ID, "/settings/budget", Some(b), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bucket(key: &str, total: f64) -> Bucket {
        Bucket {
            key: key.into(),
            total_tokens: total,
            sessions: 2,
            ..Default::default()
        }
    }

    #[test]
    fn bars_and_top() {
        let b = [
            bucket("GH-1", 10.0),
            bucket("GH-2", 50.0),
            bucket("GH-3", 30.0),
        ];
        let keys = |v: Vec<Bucket>| v.into_iter().map(|b| b.key).collect::<Vec<_>>();
        assert_eq!(keys(top_buckets(&b, 2)), ["GH-2", "GH-3"]);
        assert_eq!(
            bucket_bars(&b, 2),
            vec![
                Bar {
                    label: "GH-1".into(),
                    value: 10.0
                },
                Bar {
                    label: "GH-2".into(),
                    value: 50.0
                }
            ]
        );
        let labels: Vec<_> = day_bars(&b, 2).into_iter().map(|b| b.label).collect();
        assert_eq!(labels, ["GH-2", "GH-3"]);
        assert_eq!(
            since_date(30, 1_793_000_000_000.0),
            since_date(30, 1_793_000_000_000.0)
        );
        assert_eq!(
            since_date(30, format::parse_rfc3339("2026-11-06T12:00:00Z").unwrap()),
            "2026-10-07"
        );
    }

    #[test]
    fn widths_and_format() {
        let items = [
            Bar {
                label: "a".into(),
                value: 50.0,
            },
            Bar {
                label: "b".into(),
                value: 100.0,
            },
            Bar {
                label: "c".into(),
                value: 1.0,
            },
        ];
        assert_eq!(bar_widths(&items), vec![50.0, 100.0, 1.0]);
        assert_eq!(bar_widths(&items[..0]), Vec::<f64>::new());
        let zero = [Bar {
            label: "z".into(),
            value: 0.0,
        }];
        assert_eq!(bar_widths(&zero), vec![0.0]);
        assert_eq!(format_tokens(950.0), "950");
        assert_eq!(format_tokens(1200.0), "1,2 k");
        assert_eq!(format_tokens(3_000_000.0), "3 M");
        assert_eq!(ticket_label("GH-214"), "#214");
        assert_eq!(ticket_label("K-1"), "K-1");
    }

    #[test]
    fn balance_and_anomalies() {
        assert_eq!(
            describe_balance(&json!(1436.6)),
            "1436.6 générations restantes"
        );
        assert_eq!(describe_balance(&Value::Null), "inconnu");
        assert_eq!(describe_balance(&json!({"usd": 3, "x": [1]})), "usd : 3");
        assert_eq!(
            anomaly_lines(&json!([{"ticketKey":"GH-7","message":"x10"},{"message":"seul"}])),
            ["#7 : x10", "seul"]
        );
        let report = json!({"status":"ok","points":[
            {"key":"GH-9","totalTokens":9000,"modifiedZ":5.3,"flagged":true},
            {"key":"GH-1","totalTokens":10,"modifiedZ":0.1,"flagged":false}]});
        assert_eq!(anomaly_lines(&report), ["#9 : 9 k tokens (écart 5,3)"]);
        assert!(anomaly_lines(&json!({"points":[]})).is_empty());
    }

    #[test]
    fn usage_parses() {
        let u: Usage = serde_json::from_value(json!({"groupBy":"ticket","totals":{},"buckets":[
            {"key":"GH-214","totalTokens":9000,"sessions":3,"runs":["r1"]}]}))
        .unwrap();
        assert_eq!(u.buckets[0].runs, ["r1"]);
    }
}
