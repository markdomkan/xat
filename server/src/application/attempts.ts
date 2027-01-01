import { Rejection } from "../domain/rejection";
import type { Clock, FailedAttempts } from "./ports";

const MAX = 10;
const COUNTS_FOR = 15 * 60;

/** How many times someone can be wrong about a password before having to wait. */
export class Attempts {
  constructor(
    private readonly failed: FailedAttempts,
    private readonly now: Clock,
  ) {}

  /** `client` is who tries: being right once does not forget what they got wrong before. */
  async limit<T>(client: string, attempt: () => Promise<T>): Promise<T> {
    const now = this.now();
    this.failed.forget(now);
    if (this.failed.count(client) >= MAX) {
      throw new Rejection("too_many_attempts");
    }
    // It counts from the start, or many at once would all get through.
    const id = this.failed.add(client, now + COUNTS_FOR);
    const result = await attempt();
    this.failed.remove(id);
    return result;
  }
}
