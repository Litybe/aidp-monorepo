//! "Plafonds et planification": port of `BudgetSettingsForm.tsx`. The form sends only the keys it edits
//! (`PUT /settings/budget`, partial body); the daemon checks them and a 400 names the faulty paths.
use crate::api::client::ApiError;
use crate::cx::Cx;
use crate::theme;
use egui::{Align, RichText, TextEdit, Ui};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

pub const CEILING_KEYS: [&str; 6] = ["code", "art", "map", "audio", "doc", "default"];
const NOT_A_NUMBER: &str = "nombre attendu";
pub const SAVE_ID: &str = "budget:save";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Night {
    pub enabled: bool,
    pub start: String,
    pub end: String,
    pub heavy_after_reset: bool,
    pub heavy_window_minutes: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Pixellab {
    pub min_reserve: f64,
    pub per_ticket: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BudgetSection {
    pub per_ticket: BTreeMap<String, f64>,
    pub pixellab: Pixellab,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DispatcherSection {
    pub slots: f64,
    pub test_slots: Option<f64>,
    pub bug_slots: Option<f64>,
    pub stop_at_7d_percent: Option<f64>,
    pub night: Night,
}

/// `GET /api/settings/budget`: the keys of `config.yaml` (state directory), unchanged (snake_case).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BudgetSettings {
    pub budget: BudgetSection,
    pub dispatcher: DispatcherSection,
}

/// JS-like `String(n)`: `3`, `1.5`.
pub fn num_str(n: f64) -> String {
    n.to_string()
}

/// `3 000 000` tokens -> `3` (millions) in the form.
pub fn to_millions(tokens: Option<f64>) -> String {
    tokens.map_or(String::new(), |t| num_str(t / 1_000_000.0))
}

/// `1,5` -> 1 500 000; None for an empty or unreadable text.
pub fn from_millions(text: &str) -> Option<i64> {
    let v = read_number(text)?;
    v.is_finite().then(|| (v * 1_000_000.0).round() as i64)
}

/// `12,5` or `12.5`; None for an empty text, `Some(NaN)` for a text that is not a number.
fn read_number(text: &str) -> Option<f64> {
    let t = text.trim();
    (!t.is_empty()).then(|| t.replace(',', ".").parse::<f64>().unwrap_or(f64::NAN))
}

/// Whole numbers go out as JSON integers (the daemon refuses `5.0` for a count).
fn jnum(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Value::from(v as i64)
    } else {
        Value::from(v)
    }
}

/// `"path: message"` entries (see `client::validation_errors`) -> `(path, message)`; None for a general message.
pub fn split_path(entry: &str) -> Option<(&str, &str)> {
    let (p, m) = entry.split_once(": ")?;
    let ok = !p.is_empty()
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.[]/$-".contains(c));
    ok.then_some((p, m))
}

/// Daemon errors for one field, whether the path reads `night.start` or `dispatcher.night.start`.
pub fn field_errors(err: Option<&ApiError>, field: &str) -> Vec<String> {
    let Some(ApiError::Http { errors, .. }) = err else {
        return vec![];
    };
    let suffix = format!(".{field}");
    errors
        .iter()
        .filter_map(|e| split_path(e))
        .filter(|(p, _)| *p == field || p.ends_with(&suffix))
        .map(|(_, m)| m.to_string())
        .collect()
}

/// Messages that name no field (shown beside the save button).
pub fn general_errors(err: &ApiError) -> Vec<String> {
    let mut out = vec![err.to_string_short()];
    if let ApiError::Http { errors, .. } = err {
        out.extend(errors.iter().filter(|e| split_path(e).is_none()).cloned());
    }
    out
}

trait Short {
    fn to_string_short(&self) -> String;
}
impl Short for ApiError {
    /// The message without the joined error list (the list is shown field by field).
    fn to_string_short(&self) -> String {
        match self {
            ApiError::Http { message, .. } => message.clone(),
            other => other.to_string(),
        }
    }
}

pub struct Form {
    ceilings: BTreeMap<String, String>,
    min_reserve: String,
    generations: String,
    slots: String,
    test_slots: Option<String>,
    bug_slots: Option<String>,
    night: Night,
    window_minutes: String,
    stop: String,
    local: HashMap<String, String>,
}

impl Form {
    pub fn from_settings(s: &BudgetSettings) -> Form {
        Form {
            ceilings: CEILING_KEYS
                .iter()
                .map(|k| {
                    (
                        k.to_string(),
                        to_millions(s.budget.per_ticket.get(*k).copied()),
                    )
                })
                .collect(),
            min_reserve: num_str(s.budget.pixellab.min_reserve),
            generations: num_str(s.budget.pixellab.per_ticket),
            slots: num_str(s.dispatcher.slots),
            test_slots: s.dispatcher.test_slots.map(num_str),
            bug_slots: s.dispatcher.bug_slots.map(num_str),
            night: s.dispatcher.night.clone(),
            window_minutes: num_str(s.dispatcher.night.heavy_window_minutes),
            stop: s
                .dispatcher
                .stop_at_7d_percent
                .map_or(String::new(), num_str),
            local: HashMap::new(),
        }
    }

    /// Validates the texts; the partial body for the daemon, or None (local errors are set).
    pub fn build(&mut self) -> Option<Value> {
        let mut problems: HashMap<String, String> = HashMap::new();
        fn number(problems: &mut HashMap<String, String>, path: &str, text: &str) -> Option<f64> {
            let v = read_number(text);
            if v.is_some_and(|v| !v.is_finite()) {
                problems.insert(path.into(), NOT_A_NUMBER.into());
            }
            v.filter(|v| v.is_finite())
        }
        let mut per_ticket = Map::new();
        for key in CEILING_KEYS {
            let text = &self.ceilings[key];
            let v = from_millions(text);
            if !text.trim().is_empty() && v.is_none() {
                problems.insert(format!("budget.per_ticket.{key}"), NOT_A_NUMBER.into());
            }
            if let Some(v) = v {
                per_ticket.insert(key.into(), Value::from(v));
            }
        }
        let mut pix = Map::new();
        if let Some(v) = number(
            &mut problems,
            "budget.pixellab.min_reserve",
            &self.min_reserve,
        ) {
            pix.insert("min_reserve".into(), jnum(v));
        }
        if let Some(v) = number(
            &mut problems,
            "budget.pixellab.per_ticket",
            &self.generations,
        ) {
            pix.insert("per_ticket".into(), jnum(v));
        }
        let mut disp = Map::new();
        if let Some(v) = number(&mut problems, "dispatcher.slots", &self.slots) {
            disp.insert("slots".into(), jnum(v));
        }
        if let Some(t) = &self.test_slots {
            if let Some(v) = number(&mut problems, "dispatcher.test_slots", t) {
                disp.insert("test_slots".into(), jnum(v));
            }
        }
        if let Some(t) = &self.bug_slots {
            if let Some(v) = number(&mut problems, "dispatcher.bug_slots", t) {
                disp.insert("bug_slots".into(), jnum(v));
            }
        }
        let stop = number(&mut problems, "dispatcher.stop_at_7d_percent", &self.stop);
        disp.insert("stop_at_7d_percent".into(), stop.map_or(Value::Null, jnum));
        let window = number(
            &mut problems,
            "dispatcher.night.heavy_window_minutes",
            &self.window_minutes,
        );
        let n = &self.night;
        disp.insert(
            "night".into(),
            json!({
                "enabled": n.enabled, "start": n.start, "end": n.end,
                "heavy_after_reset": n.heavy_after_reset,
                "heavy_window_minutes": jnum(window.unwrap_or(n.heavy_window_minutes)),
            }),
        );
        self.local = problems;
        self.local.is_empty().then(|| {
            json!({ "budget": { "per_ticket": per_ticket, "pixellab": pix }, "dispatcher": disp })
        })
    }

    fn errors(&self, err: Option<&ApiError>, path: &str) -> Vec<String> {
        let mut v = field_errors(err, path);
        v.extend(self.local.get(path).cloned());
        v
    }
}

fn errs(ui: &mut Ui, messages: &[String]) {
    if !messages.is_empty() {
        ui.label(
            RichText::new(messages.join(" ; "))
                .small()
                .color(theme::get().failure),
        );
    }
}

fn field(ui: &mut Ui, text: &mut String, hint: Option<&str>) {
    let mut e = TextEdit::singleline(text)
        .desired_width(96.0)
        .horizontal_align(Align::RIGHT);
    if let Some(h) = hint {
        e = e.hint_text(h).interactive(false);
    }
    ui.add(e);
}

/// Draws the form; `err` is the last refusal of the daemon, `saved` the flags of the last success.
pub fn show(
    ui: &mut Ui,
    cx: &mut Cx,
    form: &mut Form,
    err: Option<&ApiError>,
    saved: Option<(bool, bool)>,
) -> bool {
    let t = theme::get();
    let mut submit = false;
    ui.label(
        RichText::new("Plafond par issue (millions de tokens, 0 = sans plafond)")
            .small()
            .color(t.ink_muted),
    );
    for key in CEILING_KEYS {
        let path = format!("budget.per_ticket.{key}");
        let e = form.errors(err, &path);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(key).color(t.ink_soft));
            field(ui, form.ceilings.get_mut(key).expect("key"), None);
            errs(ui, &e);
        });
    }
    ui.add_space(theme::GAP);
    ui.label(RichText::new("Crédits Pixellab").small().color(t.ink_muted));
    let e = form.errors(err, "budget.pixellab.min_reserve");
    ui.horizontal_wrapped(|ui| {
        ui.label("Réserve minimale");
        field(ui, &mut form.min_reserve, None);
        errs(ui, &e);
    });
    let e = form.errors(err, "budget.pixellab.per_ticket");
    ui.horizontal_wrapped(|ui| {
        ui.label("Générations par issue");
        field(ui, &mut form.generations, None);
        errs(ui, &e);
    });
    ui.add_space(theme::GAP);
    let e = form.errors(err, "dispatcher.slots");
    ui.horizontal_wrapped(|ui| {
        ui.label("Places de dev");
        field(ui, &mut form.slots, None);
        errs(ui, &e);
    });
    for (label, path, value) in [
        (
            "Places de test",
            "dispatcher.test_slots",
            &mut form.test_slots,
        ),
        ("Places de bug", "dispatcher.bug_slots", &mut form.bug_slots),
    ] {
        let e = {
            let mut v = field_errors(err, path);
            v.extend(form.local.get(path).cloned());
            v
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(label);
            match value {
                Some(s) => field(ui, s, None),
                None => field(ui, &mut String::new(), Some("non communiqué")),
            }
            errs(ui, &e);
        });
    }
    ui.add_space(theme::GAP);
    ui.label(RichText::new("Mode nuit").small().color(t.ink_muted));
    let e = form.errors(err, "dispatcher.night.enabled");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut form.night.enabled,
            "Mode nuit (runs lourds dans la fenêtre de nuit)",
        );
        errs(ui, &e);
    });
    let mut e = form.errors(err, "dispatcher.night.start");
    e.extend(form.errors(err, "dispatcher.night.end"));
    ui.horizontal_wrapped(|ui| {
        ui.label("De");
        ui.add(
            TextEdit::singleline(&mut form.night.start)
                .desired_width(64.0)
                .hint_text("22:00"),
        );
        ui.label("à");
        ui.add(
            TextEdit::singleline(&mut form.night.end)
                .desired_width(64.0)
                .hint_text("07:00"),
        );
        errs(ui, &e);
    });
    let e = form.errors(err, "dispatcher.night.heavy_after_reset");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut form.night.heavy_after_reset,
            "Runs lourds seulement juste après un reset de la fenêtre 5 h",
        );
        errs(ui, &e);
    });
    let e = form.errors(err, "dispatcher.night.heavy_window_minutes");
    ui.horizontal_wrapped(|ui| {
        ui.label("Minutes qui comptent comme « juste après »");
        field(ui, &mut form.window_minutes, None);
        errs(ui, &e);
    });
    ui.add_space(theme::GAP);
    let e = form.errors(err, "dispatcher.stop_at_7d_percent");
    ui.horizontal_wrapped(|ui| {
        ui.label("Arrêt à");
        field(ui, &mut form.stop, None);
        ui.label("% de la fenêtre 7 j (vide = pas d’arrêt)");
        errs(ui, &e);
    });
    ui.add_space(theme::GAP);
    ui.horizontal_wrapped(|ui| {
        let pending = cx.action_state(SAVE_ID) == crate::actions::ActionState::Pending;
        if ui
            .add_enabled(!pending, egui::Button::new("Enregistrer"))
            .clicked()
        {
            submit = true;
        }
        if let Some(e) = err {
            ui.label(
                RichText::new(general_errors(e).join(" ; "))
                    .small()
                    .color(t.failure),
            );
        } else if let Some((reload, changed)) = saved {
            let (text, color) = if reload {
                ("Enregistré : redémarrage du daemon requis.", t.running)
            } else if changed {
                ("Enregistré.", t.success)
            } else {
                ("Déjà à jour, rien n’a été réécrit.", t.success)
            };
            ui.label(RichText::new(text).small().color(color));
        }
    });
    submit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> BudgetSettings {
        serde_json::from_value(json!({
            "budget": {
                "per_ticket": {"code":3_000_000,"art":1_500_000,"map":2_000_000,"doc":500_000,"default":2_000_000},
                "pixellab": {"min_reserve":0,"per_ticket":10}
            },
            "dispatcher": {"slots":5,"stop_at_7d_percent":90,
                "night":{"enabled":false,"start":"22:00","end":"07:00","heavy_after_reset":true,"heavy_window_minutes":30}}
        }))
        .unwrap()
    }

    fn http(errors: &[&str]) -> ApiError {
        ApiError::Http {
            status: 400,
            code: None,
            message: "invalid settings".into(),
            errors: errors.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn tokens_and_millions() {
        assert_eq!(to_millions(Some(3_000_000.0)), "3");
        assert_eq!(to_millions(None), "");
        assert_eq!(from_millions("1,5"), Some(1_500_000));
        assert_eq!(from_millions(""), None);
    }

    #[test]
    fn body_has_the_daemon_shape() {
        let mut f = Form::from_settings(&settings());
        f.night.enabled = true;
        f.ceilings.insert("art".into(), "1.5".into());
        assert_eq!(
            f.build().unwrap(),
            json!({
                "budget": {
                    "per_ticket": {"code":3_000_000,"art":1_500_000,"map":2_000_000,"doc":500_000,"default":2_000_000},
                    "pixellab": {"min_reserve":0,"per_ticket":10}
                },
                "dispatcher": {"slots":5,"stop_at_7d_percent":90,
                    "night":{"enabled":true,"start":"22:00","end":"07:00","heavy_after_reset":true,"heavy_window_minutes":30}}
            })
        );
    }

    #[test]
    fn empty_stop_clears_with_null() {
        let mut f = Form::from_settings(&settings());
        f.stop.clear();
        assert_eq!(
            f.build().unwrap()["dispatcher"]["stop_at_7d_percent"],
            Value::Null
        );
    }

    #[test]
    fn not_a_number_blocks_the_call() {
        let mut f = Form::from_settings(&settings());
        f.slots = "abc".into();
        f.ceilings.insert("code".into(), "x".into());
        assert!(f.build().is_none());
        assert_eq!(f.local["dispatcher.slots"], NOT_A_NUMBER);
        assert_eq!(f.local["budget.per_ticket.code"], NOT_A_NUMBER);
    }

    #[test]
    fn test_and_bug_slots_only_when_known() {
        let mut f = Form::from_settings(&settings());
        let body = f.build().unwrap().to_string();
        assert!(!body.contains("test_slots") && !body.contains("bug_slots"));
        let mut s = settings();
        s.dispatcher.test_slots = Some(1.0);
        s.dispatcher.bug_slots = Some(1.0);
        let mut f = Form::from_settings(&s);
        f.test_slots = Some("2".into());
        let b = f.build().unwrap();
        assert_eq!(b["dispatcher"]["test_slots"], 2);
        assert_eq!(b["dispatcher"]["bug_slots"], 1);
    }

    #[test]
    fn daemon_errors_by_field() {
        let e = http(&[
            "budget.per_ticket.art: trop grand",
            "dispatcher.night.start: heure invalide",
            "corps vide",
        ]);
        assert_eq!(
            field_errors(Some(&e), "budget.per_ticket.art"),
            vec!["trop grand"]
        );
        assert_eq!(
            field_errors(Some(&e), "night.start"),
            vec!["heure invalide"]
        );
        assert!(field_errors(Some(&e), "dispatcher.slots").is_empty());
        assert_eq!(general_errors(&e), vec!["invalid settings", "corps vide"]);
        assert_eq!(split_path("a b: c"), None);
    }
}
