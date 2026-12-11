//! Readable rows for a tool call: input and result as `label → value` lines, never raw JSON.
//! Same rules as Studio `pages/sessions/toolView.ts`.
use serde_json::Value;

const MAX_VALUE: usize = 1500;
const CODE_KEYS: [&str; 11] = [
    "command",
    "cmd",
    "output",
    "stdout",
    "stderr",
    "old_string",
    "new_string",
    "content",
    "patch",
    "diff",
    "script",
];
const ENVELOPE: [&str; 4] = ["kind", "locations", "content", "title"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Ok,
    Err,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub text: String,
    /// Shown in a mono block (command, output, diff).
    pub code: bool,
    pub tone: Option<Tone>,
}

fn label_of(key: &str) -> &str {
    match key {
        "goal" => "Objectif",
        "context" => "Contexte",
        "tasks" => "Tâche",
        "summary" => "Résumé",
        "status" => "Statut",
        "duration" => "Durée",
        "model" => "Modèle",
        "description" => "Description",
        "prompt" => "Prompt",
        "subagent_type" => "Agent",
        "command" => "Commande",
        "cwd" | "workdir" => "Dossier",
        "timeout" => "Délai",
        "background" => "Arrière-plan",
        "output" | "stdout" => "Sortie",
        "stderr" => "Erreurs",
        "error" => "Erreur",
        "exit_code" => "Code",
        "action" => "Action",
        "session_id" => "Session",
        "file_path" => "Fichier",
        "path" => "Chemin",
        "pattern" => "Motif",
        "query" => "Requête",
        "url" => "Adresse",
        "urls" => "Adresses",
        "old_string" => "Avant",
        "new_string" => "Après",
        "content" => "Contenu",
        "title" => "Titre",
        other => other,
    }
}

fn clip(s: &str) -> String {
    if s.chars().count() > MAX_VALUE {
        format!("{}…", s.chars().take(MAX_VALUE).collect::<String>())
    } else {
        s.to_string()
    }
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn flatten(value: &Value, path: &[String], out: &mut Vec<Row>) {
    let key = path.last().map_or("", String::as_str);
    let label = path
        .iter()
        .map(|p| label_of(p))
        .collect::<Vec<_>>()
        .join(" › ");
    match value {
        Value::Array(items) if items.iter().all(|i| !i.is_object() && !i.is_array()) => {
            if !items.is_empty() {
                let text = items.iter().map(scalar).collect::<Vec<_>>().join(", ");
                out.push(Row {
                    label,
                    text,
                    code: false,
                    tone: None,
                });
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                let mut p = path[..path.len().saturating_sub(1)].to_vec();
                p.push(format!("{} {}", label_of(key), i + 1));
                flatten(item, &p, out);
            }
        }
        Value::Object(map) => {
            for (name, inner) in map {
                let mut p = path.to_vec();
                p.push(name.clone());
                flatten(inner, &p, out);
            }
        }
        Value::Null => {}
        v => {
            let text = scalar(v);
            if text.is_empty() {
                return;
            }
            let tone = (key == "exit_code").then(|| {
                if text.trim() == "0" {
                    Tone::Ok
                } else {
                    Tone::Err
                }
            });
            out.push(Row {
                label,
                text: clip(&text),
                code: CODE_KEYS.contains(&key),
                tone,
            });
        }
    }
}

fn envelope_text(content: Option<&Value>) -> String {
    let Some(Value::Array(blocks)) = content else {
        return String::new();
    };
    blocks
        .iter()
        .filter_map(|b| b.pointer("/content/text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Rows of a call input: the command or prompt first, then the other arguments.
pub fn input_rows(input: &Value) -> Vec<Row> {
    let mut out = Vec::new();
    let Some(map) = input.as_object() else {
        flatten(input, &["Entrée".to_string()], &mut out);
        return out;
    };
    let text = envelope_text(map.get("content"));
    if !text.is_empty() && !map.contains_key("tasks") {
        if map.get("kind").and_then(Value::as_str) == Some("execute") {
            out.push(Row {
                label: "Commande".into(),
                text: clip(text.strip_prefix("$ ").unwrap_or(&text)),
                code: true,
                tone: None,
            });
        } else {
            out.push(Row {
                label: "Contenu".into(),
                text: clip(&text),
                code: false,
                tone: None,
            });
        }
    }
    let mut rest: serde_json::Map<String, Value> = map
        .iter()
        .filter(|(k, _)| !ENVELOPE.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if let Some(c @ Value::String(_)) = map.get("content") {
        rest.insert("content".into(), c.clone());
    }
    flatten(&Value::Object(rest), &[], &mut out);
    out
}

/// `- **key:** value` list of an ACP result, with its continuation lines.
fn key_list(text: &str) -> Option<Vec<Row>> {
    let marker = |line: &str| -> Option<(String, String)> {
        let rest = line.strip_prefix("- **")?;
        let (key, value) = rest.split_once(":**")?;
        Some((
            key.to_string(),
            value.strip_prefix(' ').unwrap_or(value).to_string(),
        ))
    };
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.iter().position(|l| marker(l).is_some())?;
    if !lines[..first]
        .iter()
        .all(|l| l.trim().is_empty() || l.trim().ends_with(" result"))
    {
        return None;
    }
    let mut rows = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    let flush = |cur: Option<(String, Vec<String>)>, rows: &mut Vec<Row>| {
        if let Some((k, v)) = cur {
            flatten(&Value::String(v.join("\n").trim().to_string()), &[k], rows);
        }
    };
    for line in &lines[first..] {
        if let Some((k, v)) = marker(line) {
            flush(current.take(), &mut rows);
            current = Some((k, vec![v]));
        } else if let Some((_, v)) = current.as_mut() {
            v.push((*line).to_string());
        }
    }
    flush(current, &mut rows);
    Some(rows)
}

/// Rows of a result: JSON unfolded, ACP key list split, any other text unchanged.
pub fn result_rows(text: &str) -> Vec<Row> {
    let t = text.trim();
    if t.starts_with('{') || t.starts_with('[') {
        if let Ok(v) = serde_json::from_str::<Value>(t) {
            let mut rows = Vec::new();
            flatten(&v, &[], &mut rows);
            if !rows.is_empty() {
                return rows;
            }
        }
    }
    if let Some(rows) = key_list(text) {
        return rows;
    }
    if text.is_empty() {
        return Vec::new();
    }
    vec![Row {
        label: String::new(),
        text: text.to_string(),
        code: false,
        tone: None,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(label: &str, text: &str, code: bool, tone: Option<Tone>) -> Row {
        Row {
            label: label.into(),
            text: text.into(),
            code,
            tone,
        }
    }

    #[test]
    fn delegate_task_input_is_one_line_per_task() {
        let input = json!({"content":[{"content":{"text":"Delegating 1 tasks","type":"text"},"type":"content"}],
            "kind":"execute","locations":[],"tasks":[{"goal":"Diag","context":"ctx"}],"title":"t"});
        assert_eq!(
            input_rows(&input),
            vec![
                row("Tâche 1 › Objectif", "Diag", false, None),
                row("Tâche 1 › Contexte", "ctx", false, None)
            ]
        );
    }

    #[test]
    fn terminal_command_is_code_without_prompt() {
        let input = json!({"content":[{"content":{"text":"$ git status","type":"text"},"type":"content"}],
            "kind":"execute","locations":[],"title":"t"});
        assert_eq!(
            input_rows(&input),
            vec![row("Commande", "git status", true, None)]
        );
    }

    #[test]
    fn bash_json_output_unfolds_with_exit_code() {
        let rows = result_rows(r#"{"output":"a\nb","exit_code":1,"error":null}"#);
        assert_eq!(
            rows,
            vec![
                row("Sortie", "a\nb", true, None),
                row("Code", "1", false, Some(Tone::Err))
            ]
        );
    }

    #[test]
    fn acp_key_list_is_split() {
        let rows = result_rows("terminal result\n- **output:** x\ny\n- **exit_code:** 0");
        assert_eq!(
            rows,
            vec![
                row("Sortie", "x\ny", true, None),
                row("Code", "0", false, Some(Tone::Ok))
            ]
        );
    }

    #[test]
    fn nested_json_unfolds_and_plain_text_is_unchanged() {
        assert_eq!(
            result_rows(r#"{"a":{"b":[1,2],"c":"d"}}"#),
            vec![
                row("a › b", "1, 2", false, None),
                row("a › c", "d", false, None)
            ]
        );
        assert_eq!(
            result_rows("just text"),
            vec![row("", "just text", false, None)]
        );
    }
}
