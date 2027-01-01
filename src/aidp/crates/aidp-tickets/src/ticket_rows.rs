//! Conversion between a [`Ticket`] and its `tickets` row, and the filtered queries over the table.

use crate::model::{Status, Ticket};
use crate::models::constants::messages::DETAIL_PURGED_REFUSAL;
use crate::models::constants::sql::{
    ARCHIVED_COLUMN, BUMP_TICKET_REVISION, IMPORT_TICKET, INSERT_TICKET, SELECT_CHILD_CANDIDATES,
    SELECT_TICKET, SELECT_TICKETS, SELECT_TICKET_HOT, TICKET_HOT_COLUMNS, UPSERT_TICKET_COLD,
};
use crate::models::list_filter::ListFilter;
use aidp_core::domain_error::DomainError;
use anyhow::Context;
use rusqlite::types::Value;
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

fn hot_values(ticket: &Ticket, archived: bool) -> anyhow::Result<Vec<Value>> {
    let (prefix, number) = split_key(&ticket.key);
    let github = ticket.github.as_ref();
    let optional_text = |text: &Option<String>| text.clone().map_or(Value::Null, Value::Text);
    let optional_number = |number: Option<i64>| number.map_or(Value::Null, Value::Integer);
    Ok(vec![
        prefix.map_or(Value::Null, Value::Text),
        optional_number(number),
        Value::Text(ticket.service.clone()),
        Value::Text(ticket.status.as_str().to_string()),
        Value::Text(ticket.source.as_str().to_string()),
        Value::Text(wire(&ticket.r#type)),
        Value::Integer(i64::from(ticket.priority_rank)),
        Value::Integer(i64::from(archived)),
        Value::Text(ticket.summary.clone()),
        Value::Text(serde_json::to_string(ticket).context("serializing the ticket")?),
        github.map_or(Value::Null, |meta| Value::Text(meta.repo.clone())),
        optional_number(github.map(|meta| meta.number as i64)),
        optional_text(&ticket.autopilot.blocked_reason),
        optional_text(&ticket.autopilot.run_id),
        optional_text(&ticket.autopilot.session_id),
        optional_number(
            ticket
                .autopilot
                .pr
                .as_ref()
                .and_then(|pr| pr.number)
                .map(|number| number as i64),
        ),
        Value::Integer(ticket.created.timestamp_millis()),
        Value::Integer(ticket.updated.timestamp_millis()),
    ])
}

fn extra_text(extra: &serde_yaml::Mapping) -> anyhow::Result<String> {
    if extra.is_empty() {
        Ok(String::new())
    } else {
        serde_yaml::to_string(extra).context("serializing the extra frontmatter keys")
    }
}

fn insert_row(
    connection: &Connection,
    statement: &str,
    ticket: &Ticket,
    body: &str,
    extra: &serde_yaml::Mapping,
    archived: bool,
) -> anyhow::Result<()> {
    let values = hot_values(ticket, archived)?;
    let bound = std::iter::once(Value::Text(ticket.key.clone())).chain(values);
    if connection.execute(statement, params_from_iter(bound))? > 0 {
        connection.execute(
            UPSERT_TICKET_COLD,
            rusqlite::params![connection.last_insert_rowid(), body, extra_text(extra)?],
        )?;
    }
    Ok(())
}

/// Inserts a ticket that is not stored yet; an existing row is left untouched.
pub(crate) fn write_if_absent(
    connection: &Connection,
    ticket: &Ticket,
    body: &str,
    extra: &serde_yaml::Mapping,
    archived: bool,
) -> anyhow::Result<()> {
    insert_row(connection, IMPORT_TICKET, ticket, body, extra, archived)
}

/// Inserts or updates one ticket. An existing row gets only the columns that differ (so only
/// their indexes are rewritten) and its body and extra keys only when they differ; an identical
/// save writes nothing. An archived ticket reopened by a save is live again.
pub(crate) fn write(
    connection: &Connection,
    ticket: &Ticket,
    body: &str,
    extra: &serde_yaml::Mapping,
    archived: bool,
) -> anyhow::Result<()> {
    let stored = connection
        .query_row(SELECT_TICKET_HOT, [&ticket.key], |row| {
            let columns = (1..=TICKET_HOT_COLUMNS.len())
                .map(|index| row.get::<_, Value>(index))
                .collect::<Result<Vec<_>, _>>()?;
            let purged = row.get::<_, i64>(TICKET_HOT_COLUMNS.len() + 1)? != 0;
            Ok((row.get::<_, i64>(0)?, columns, purged))
        })
        .optional()?;
    let Some((num, stored, purged)) = stored else {
        return insert_row(connection, INSERT_TICKET, ticket, body, extra, archived);
    };
    let finished = ticket.status.is_finished();
    if purged && (!finished || !body.is_empty() || !extra.is_empty()) {
        return Err(DomainError::Conflict(DETAIL_PURGED_REFUSAL.to_string()).into());
    }
    let mut values = hot_values(ticket, archived)?;
    values[ARCHIVED_COLUMN] = if finished {
        stored[ARCHIVED_COLUMN].clone()
    } else {
        Value::Integer(0)
    };
    let cold_changed = !purged
        && connection.execute(
            UPSERT_TICKET_COLD,
            rusqlite::params![num, body, extra_text(extra)?],
        )? > 0;
    let changed: Vec<usize> = (0..values.len())
        .filter(|&index| values[index] != stored[index])
        .collect();
    if changed.is_empty() {
        if cold_changed {
            connection.execute(BUMP_TICKET_REVISION, [num])?;
        }
        return Ok(());
    }
    let assignments = changed
        .iter()
        .enumerate()
        .map(|(position, &index)| format!("{} = ?{}", TICKET_HOT_COLUMNS[index], position + 2))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!("UPDATE tickets SET {assignments}, revision = revision + 1 WHERE num = ?1");
    let bound = std::iter::once(Value::Integer(num))
        .chain(changed.iter().map(|&index| values[index].clone()));
    connection
        .prepare_cached(&sql)?
        .execute(params_from_iter(bound))?;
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
        let finished = Status::ALL
            .into_iter()
            .filter(|status| status.is_finished())
            .map(Status::as_str)
            .collect::<Vec<_>>()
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
    read_tickets(connection, &sql, params_from_iter(values.iter()))
}

/// The tickets that may be sub-tasks of `key`, in dequeue order: a GitHub parent is matched on its
/// number alone, so the caller checks the whole key.
pub(crate) fn child_candidates(connection: &Connection, key: &str) -> anyhow::Result<Vec<Ticket>> {
    let (_, number) = split_key(key);
    read_tickets(
        connection,
        SELECT_CHILD_CANDIDATES,
        rusqlite::params![key, number],
    )
}

fn read_tickets(
    connection: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> anyhow::Result<Vec<Ticket>> {
    let mut statement = connection.prepare_cached(sql)?;
    let rows = statement.query_map(params, |row| row.get::<_, String>(0))?;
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
