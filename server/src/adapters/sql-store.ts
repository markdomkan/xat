import type {
  FailedAttempts,
  Invitations,
  Messages,
  PasswordHash,
  Sessions,
  Users,
} from "../application/ports";
import type { Draft, Message } from "../domain/message";

const SCHEMA = `
  CREATE TABLE IF NOT EXISTS users (name TEXT PRIMARY KEY, salt TEXT NOT NULL, hash TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS invitations (fingerprint TEXT PRIMARY KEY, expires_at INTEGER NOT NULL);
  CREATE TABLE IF NOT EXISTS failed_attempts (id INTEGER PRIMARY KEY, client TEXT NOT NULL, until INTEGER NOT NULL);
  CREATE TABLE IF NOT EXISTS sessions (fingerprint TEXT PRIMARY KEY, user TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS messages (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    sender TEXT NOT NULL,
    recipient TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL,
    reference TEXT NOT NULL,
    UNIQUE (sender, reference)
  );
  CREATE INDEX IF NOT EXISTS messages_of_recipient ON messages (recipient, seq);
  CREATE INDEX IF NOT EXISTS messages_of_sender ON messages (sender, seq);
`;

const COLUMNS = `seq, sender AS "from", recipient AS "to", text, at, reference`;

type Row = Message & Record<string, SqlStorageValue>;

export class SqlUsers implements Users {
  constructor(private readonly sql: SqlStorage) {}

  add(name: string, { salt, hash }: PasswordHash): boolean {
    const insert = "INSERT INTO users VALUES (?, ?, ?) ON CONFLICT DO NOTHING RETURNING name";
    return this.sql.exec(insert, name, salt, hash).toArray().length === 1;
  }

  exists(name: string): boolean {
    return this.password(name) !== undefined;
  }

  names(): string[] {
    const select = "SELECT name FROM users ORDER BY name";
    return Array.from(this.sql.exec<{ name: string }>(select), ({ name }) => name);
  }

  remove(name: string): void {
    this.sql.exec("DELETE FROM users WHERE name = ?", name);
  }

  password(name: string): PasswordHash | undefined {
    const select = "SELECT salt, hash FROM users WHERE name = ?";
    return this.sql.exec<{ salt: string; hash: string }>(select, name).toArray()[0];
  }
}

export class SqlInvitations implements Invitations {
  constructor(private readonly sql: SqlStorage) {}

  add(fingerprint: string, expiresAt: number): void {
    this.sql.exec("INSERT INTO invitations VALUES (?, ?)", fingerprint, expiresAt);
  }

  isOpen(fingerprint: string, now: number): boolean {
    const select = "SELECT 1 FROM invitations WHERE fingerprint = ? AND expires_at > ?";
    return this.sql.exec(select, fingerprint, now).toArray().length === 1;
  }

  remove(fingerprint: string): void {
    this.sql.exec("DELETE FROM invitations WHERE fingerprint = ?", fingerprint);
  }
}

export class SqlFailedAttempts implements FailedAttempts {
  constructor(private readonly sql: SqlStorage) {}

  add(client: string, until: number): number {
    const insert = "INSERT INTO failed_attempts (client, until) VALUES (?, ?) RETURNING id";
    return this.sql.exec<{ id: number }>(insert, client, until).one().id;
  }

  count(client: string): number {
    const select = "SELECT COUNT(*) AS total FROM failed_attempts WHERE client = ?";
    return this.sql.exec<{ total: number }>(select, client).one().total;
  }

  remove(id: number): void {
    this.sql.exec("DELETE FROM failed_attempts WHERE id = ?", id);
  }

  forget(now: number): void {
    this.sql.exec("DELETE FROM failed_attempts WHERE until <= ?", now);
  }
}

export class SqlSessions implements Sessions {
  constructor(private readonly sql: SqlStorage) {}

  add(fingerprint: string, user: string): void {
    this.sql.exec("INSERT INTO sessions VALUES (?, ?)", fingerprint, user);
  }

  user(fingerprint: string): string | undefined {
    const select = "SELECT user FROM sessions WHERE fingerprint = ?";
    return this.sql.exec<{ user: string }>(select, fingerprint).toArray()[0]?.user;
  }

  remove(fingerprint: string): void {
    this.sql.exec("DELETE FROM sessions WHERE fingerprint = ?", fingerprint);
  }

  removeAll(user: string): void {
    this.sql.exec("DELETE FROM sessions WHERE user = ?", user);
  }
}

export class SqlMessages implements Messages {
  constructor(private readonly sql: SqlStorage) {}

  add({ from, to, text, at, reference }: Draft): { message: Message; isNew: boolean } {
    const insert = `INSERT INTO messages (sender, recipient, text, at, reference)
      VALUES (?, ?, ?, ?, ?) ON CONFLICT DO NOTHING RETURNING ${COLUMNS}`;
    const added = this.sql.exec<Row>(insert, from, to, text, at, reference).toArray()[0];
    if (added) {
      return { message: added, isNew: true };
    }
    const select = `SELECT ${COLUMNS} FROM messages WHERE sender = ? AND reference = ?`;
    return { message: this.sql.exec<Row>(select, from, reference).one(), isNew: false };
  }

  after(user: string, seq: number): Iterable<Message> {
    const select = `SELECT ${COLUMNS} FROM messages
      WHERE seq > ?1 AND (sender = ?2 OR recipient = ?2) ORDER BY seq`;
    return this.sql.exec<Row>(select, seq, user);
  }

  removeAll(user: string): void {
    this.sql.exec("DELETE FROM messages WHERE sender = ?1 OR recipient = ?1", user);
  }
}

export function createSchema(sql: SqlStorage): void {
  sql.exec(SCHEMA);
}
