import { Rejection } from "../domain/rejection";
import type { Clock, Invitations, Secrets } from "./ports";

const LASTS = 7 * 24 * 60 * 60;

export interface Invitation {
  token: string;
  /** Unix seconds. */
  expiresAt: number;
}

/** Only who has the key of the server can invite. */
export class Inviting {
  constructor(
    private readonly invitations: Invitations,
    private readonly secrets: Secrets,
    private readonly now: Clock,
    private readonly adminKey: string,
  ) {}

  async invite(key: string): Promise<Invitation> {
    // A server without a key has no administrator.
    if (this.adminKey === "" || !(await this.secrets.isSame(key, this.adminKey))) {
      throw new Rejection("wrong_admin_key");
    }
    const token = this.secrets.newToken();
    const expiresAt = this.now() + LASTS;
    this.invitations.add(await this.secrets.fingerprint(token), expiresAt);
    return { token, expiresAt };
  }
}
