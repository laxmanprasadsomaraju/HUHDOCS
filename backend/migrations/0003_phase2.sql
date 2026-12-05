-- Phase 2: reserved collaboration-state columns (the collaboration server is NOT part of this build) and KPI performance indexes.

-- Real-time collaboration: Yjs document state (binary update) persisted alongside the ProseMirror JSON.
ALTER TABLE documents ADD COLUMN IF NOT EXISTS ydoc BYTEA;
ALTER TABLE documents ADD COLUMN IF NOT EXISTS ydoc_revision INT;

-- KPI catalogue / report date scopes.
CREATE INDEX IF NOT EXISTS documents_org_created_idx ON documents(org_id, created_at);
CREATE INDEX IF NOT EXISTS documents_org_sent_idx ON documents(org_id, sent_at) WHERE sent_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS documents_org_completed_idx ON documents(org_id, completed_at) WHERE completed_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS activity_org_kind_doc_idx ON activity_events(org_id, kind, occurred_at, document_id);
