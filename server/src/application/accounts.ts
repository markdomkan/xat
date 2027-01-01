import { validName, validPassword } from "../domain/account";
import { Rejection } from "../domain/rejection";
import type { Clock, Invitations, Secrets, Sessions, Users } from "./ports";

export interface Credentials {
  name: string;
  password: string;
}

export interface Session {
  user: string;
  fingerprint: string;
}

export class Accounts {
  constructor(
    private readonly users: Users,
    private readonly invitations: Invitations,
    private readonly sessions: Sessions,
    private readonly secrets: Secrets,
    private readonly now: Clock,
  ) {}

  /** Opens the only account that the invitation gives right to. */
  async register({ name, password }: Credentials, invitation: string): Promise<void> {
    const fingerprint = await this.secrets.fingerprint(invitation);
    this.checkInvitation(fingerprint);
    validName(name);
    const kept = await this.secrets.hashPassword(validPassword(password));
    // Someone else may have used it meanwhile. From here on nothing waits.
    this.checkInvitation(fingerprint);
    if (!this.users.add(name, kept)) {
      throw new Rejection("name_taken");
    }
    this.invitations.remove(fingerprint);
  }

  async logIn({ name, password }: Credentials): Promise<string> {
    const kept = this.users.password(name);
    if (!kept || !(await this.secrets.matches(password, kept))) {
      throw new Rejection("wrong_credentials");
    }
    const token = this.secrets.newToken();
    const fingerprint = await this.secrets.fingerprint(token);
    // The account may have been removed meanwhile.
    if (!this.users.exists(name)) {
      throw new Rejection("wrong_credentials");
    }
    this.sessions.add(fingerprint, name);
    return token;
  }

  async session(token: string): Promise<Session> {
    const fingerprint = await this.secrets.fingerprint(token);
    const user = this.sessions.user(fingerprint);
    if (user === undefined) {
      throw new Rejection("not_logged_in");
    }
    return { user, fingerprint };
  }

  logOut({ fingerprint }: Session): void {
    this.sessions.remove(fingerprint);
  }

  private checkInvitation(fingerprint: string): void {
    if (!this.invitations.isOpen(fingerprint, this.now())) {
      throw new Rejection("wrong_invitation");
    }
  }
}
