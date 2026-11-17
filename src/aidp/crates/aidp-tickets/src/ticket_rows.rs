//! Conversion between a [`Ticket`] and its `tickets` row, and the filtered queries over the table.

use crate::model::{Status, Ticket};
use crate::models::constants::sql::{SELECT_TICKET, SELECT_TICKETS};
use crate::store::ListFilter;
use anyhow::Context;
use rusqlite::{params_from_iter, Connection, OptionalExtension};
use serde::Serialize;

/// The wire form of a closed-set value (`"in-progress"`, `"Bug"`).
pub(crate) fn wire<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        _ => String::new(),
    }
}

fn split_key(key: &str) -> (Option<String>, Option<i64>) {
    key.rsplit_once('-')
        .and_then(|(prefix, number)| {
            number
                .parse::<i64>()
                .ok()
                .map(|number| (prefix.to_string(), number))
        })
        .map_or((None, None), |(prefix, number)| {
            (Some(prefix), Some(number))
        })
}

/// Writes (inserts or replaces) one ticket row with the given statement.
pub(crate) fn write(
    connection: &Connection,
    statement: &str,
    ticket: &Ticket,
    body: &str,
    extra: &serde_yaml::Mapping,
    archived: bool,
) -> anyhow::Result<()> {
    let (prefix, number) = split_key(&ticket.key);
    let extra_text = if extra.is_empty() {
        String::new()
    } else {
        serde_yaml::to_string(extra).context("serializing the extra frontmatter keys")?
    };
    let data = serde_json::to_string(ticket).context("serializing the ticket")?;
    let github = ticket.github.as_ref();
    connection.execute(
        statement,
        rusqlite::params![
            ticket.key,
            prefix,
            number,
            ticket.service,
            ticket.status.as_str(),
            ticket.source.as_str(),
            wire(&ticket.r#type),
            ticket.priority_rank,
            archived,
            ticket.summary,
            body,
            extra_text,
            data,
            github.map(|meta| meta.repo.clone()),
            github.map(|meta| meta.number as i64),
            ticket.autopilot.blocked_reason,
            ticket.autopilot.run_id,
            ticket.autopilot.session_id,
            ticket
                .autopilot
                .pr
                .as_ref()
                .and_then(|pr| pr.number)
                .map(|number| number as i64),
            ticket.created.timestamp_millis(),
            ticket.updated.timestamp_millis(),
        ],
    )?;
    Ok(())
}

/// One ticket, its body and its unknown frontmatter keys.
pub(crate) fn fetch(
    connection: &Connection,
    key: &str,
) -> anyhow::Result<Option<(Ticket, String, serde_yaml::Mapping)>> {
    let row = connection
        .query_row(SELECT_TICKET, [key], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .optional()?;
    let Some((data, body, extra_text)) = row else {
        return Ok(None);
    };
    let ticket: Ticket =
        serde_json::from_str(&data).with_context(|| format!("reading ticket {key}"))?;
    let extra = if extra_text.is_empty() {
        serde_yaml::Mapping::new()
    } else {
        serde_yaml::from_str(&extra_text).with_context(|| format!("reading the keys of {key}"))?
    };
    Ok(Some((ticket, body, extra)))
}

/// Tickets matching `filter` (and, when `live`, neither `done` nor `cancelled`), in dequeue order.
pub(crate) fn query(
    connection: &Connection,
    filter: &ListFilter,
    live: bool,
) -> anyhow::Result<Vec<Ticket>> {
    let mut conditions: Vec<String> = Vec::new();
    let mut values: Vec<String> = Vec::new();
    if !filter.status.is_empty() {
        let marks = filter
            .status
            .iter()
            .map(|status| {
                values.push(status.as_str().to_string());
                format!("?{}", values.len())
            })
            .collect::<Vec<_>>()
            .join(", ");
        conditions.push(format!("status IN ({marks})"));
    }
    if live {
        let finished = [Status::Done, Status::Cancelled]
            .map(Status::as_str)
            .join("', '");
        conditions.push(format!("status NOT IN ('{finished}')"));
    }
    if let Some(service) = &filter.service {
        values.push(service.clone());
        conditions.push(format!("service = ?{}", values.len()));
    }
    if let Some(source) = filter.source {
        values.push(source.as_str().to_string());
        conditions.push(format!("source = ?{}", values.len()));
    }
    if !filter.archived {
        conditions.push("archived = 0".to_string());
    }
    if let Some(since) = filter.updated_since_ms {
        conditions.push(format!("updated_at_ms > {since}"));
    }
    let mut sql = SELECT_TICKETS.to_string();
    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }
    let mut statement = connection.prepare_cached(&sql)?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| {
        row.get::<_, String>(0)
    })?;
    let mut tickets = Vec::new();
    for data in rows {
        let data = data?;
        match serde_json::from_str::<Ticket>(&data) {
            Ok(ticket) => tickets.push(ticket),
            Err(error) => tracing::warn!("skipping an unreadable ticket row: {error}"),
        }
    }
    tickets.sort_by_key(crate::order::sort_key);
    Ok(tickets)
}
