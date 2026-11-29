CREATE INDEX legacy_documents_purgeable ON legacy_documents (imported_at_ms) WHERE imported_at_ms > 0;
