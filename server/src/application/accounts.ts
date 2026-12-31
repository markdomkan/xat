import { validName, validPassword } from "../domain/account";
import { Rejection } from "../domain/rejection";
import type { Secrets, Sessions, Users } from "./ports";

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
    private readonly sessions: Sessions,
    private readonly secrets: Secrets,
    private readonly invitation: string,
  ) {}

  /** Opens an account and logs in. Returns the token. */
  async register({ name, password }: Credentials, invitation: string): Promise<string> {
    const isInvited =
      this.invitation !== "" && (await this.secrets.isSame(invitation, this.invitation));
    if (!isInvited) {
      throw new Rejection("wrong_invitation");
    }
    validName(name);
    const kept = await this.secrets.hashPassword(validPassword(password));
    if (!this.users.add(name, kept)) {
      throw new Rejection("name_taken");
    }
    return this.startSession(name);
  }

  async logIn({ name, password }: Credentials): Promise<string> {
    const kept = this.users.password(name);
    if (!kept || !(await this.secrets.matches(password, kept))) {
      throw new Rejection("wrong_credentials");
    }
    return this.startSession(name);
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

  private async startSession(user: string): Promise<string> {
    const token = this.secrets.newToken();
    this.sessions.add(await this.secrets.fingerprint(token), user);
    return token;
  }
}
