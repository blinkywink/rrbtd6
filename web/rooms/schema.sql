-- RustTD6 room codes (src/worker.js). Apply once: see README.md.
CREATE TABLE IF NOT EXISTS rooms (
  code TEXT PRIMARY KEY,
  invite TEXT NOT NULL,
  secret_hash TEXT NOT NULL,
  expires INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS rooms_expires ON rooms (expires);
