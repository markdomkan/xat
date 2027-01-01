import type { Draft, Message } from "../domain/message";

/** A password as it is kept: it cannot be read back. */
export interface PasswordHash {
  salt: string;
  hash: string;
}

export interface Users {
  /** False if the name is taken. */
  add(name: string, password: PasswordHash): boolean;
  exists(name: string): boolean;
  /** In alphabetical order. */
  names(): string[];
  remove(name: string): void;
  password(name: string): PasswordHash | undefined;
}

/** The ones that nobody has used yet, by the fingerprint of their token. */
export interface Invitations {
  /** `expiresAt` in Unix seconds. */
  add(fingerprint: string, expiresAt: number): void;
  isOpen(fingerprint: string, now: number): boolean;
  remove(fingerprint: string): void;
}

/** The wrong passwords, by who tried them. */
export interface FailedAttempts {
  /** It counts until `until`, in Unix seconds. Returns its id. */
  add(client: string, until: number): number;
  count(client: string): number;
  remove(id: number): void;
  /** Removes the ones that do not count any more. */
  forget(now: number): void;
}

/** Who is logged in, by the fingerprint of their token. */
export interface Sessions {
  add(fingerprint: string, user: string): void;
  user(fingerprint: string): string | undefined;
  remove(fingerprint: string): void;
  removeAll(user: string): void;
}

export interface Messages {
  /** `isNew` is false if the sender had already sent one with this reference. */
  add(draft: Draft): { message: Message; isNew: boolean };
  /** The messages to or from the user with a number higher than `seq`, the oldest first. */
  after(user: string, seq: number): Iterable<Message>;
  /** The messages to or from the user. */
  removeAll(user: string): void;
}

export interface Secrets {
  hashPassword(password: string): Promise<PasswordHash>;
  matches(password: string, kept: PasswordHash): Promise<boolean>;
  isSame(given: string, expected: string): Promise<boolean>;
  newToken(): string;
  fingerprint(token: string): Promise<string>;
}

export type Clock = () => number;
