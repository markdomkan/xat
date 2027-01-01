import { Rejection } from "../domain/rejection";
import type { Clock, Invitations, Messages, Secrets, Sessions, Users } from "./ports";

const INVITATION_LASTS = 7 * 24 * 60 * 60;

export interface Invitation {
  token: string;
  /** Unix seconds. */
  expiresAt: number;
}

interface Kept {
  users: Users;
  invitations: Invitations;
  sessions: Sessions;
  messages: Messages;
}

/** What only who has the key of the server can do: `check` it first. */
export class Administration {
  constructor(
    private readonly kept: Kept,
    private readonly secrets: Secrets,
    private readonly now: Clock,
    private readonly key: string,
  ) {}

  async check(key: string): Promise<void> {
    // A server without a key has no administrator.
    if (this.key === "" || !(await this.secrets.isSame(key, this.key))) {
      throw new Rejection("wrong_admin_key");
    }
  }

  async invite(): Promise<Invitation> {
    const token = this.secrets.newToken();
    const expiresAt = this.now() + INVITATION_LASTS;
    this.kept.invitations.add(await this.secrets.fingerprint(token), expiresAt);
    return { token, expiresAt };
  }

  users(): string[] {
    return this.kept.users.names();
  }

  /** With their messages: the name is free again, and they are not for who takes it. */
  remove(user: string): void {
    const { users, sessions, messages } = this.kept;
    if (!users.exists(user)) {
      throw new Rejection("unknown_user");
    }
    users.remove(user);
    sessions.removeAll(user);
    messages.removeAll(user);
  }
}
