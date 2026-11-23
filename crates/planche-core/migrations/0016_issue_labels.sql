ALTER TABLE pending_mutation ADD COLUMN labels_step INTEGER NOT NULL DEFAULT 0;

CREATE TABLE issue_label_catalog (
    account_id TEXT NOT NULL,
    content_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    labels TEXT,
    PRIMARY KEY (account_id, content_id)
);

ALTER TABLE item_label ADD COLUMN label_id TEXT;
ALTER TABLE issue ADD COLUMN labels_verified_at TEXT;
