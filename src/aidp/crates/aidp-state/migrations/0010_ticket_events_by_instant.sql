CREATE INDEX ticket_events_key_at ON ticket_events (ticket_key, at_ms, id);
CREATE INDEX ticket_events_at_id ON ticket_events (at_ms, id);
DROP INDEX ticket_events_at;
