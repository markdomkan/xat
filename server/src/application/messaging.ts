import { type Message, validReference, validText } from "../domain/message";
import { Rejection } from "../domain/rejection";
import type { Clock, Messages, Users } from "./ports";

export interface Outgoing {
  to: string;
  text: string;
  reference: string;
}

export class Messaging {
  constructor(
    private readonly users: Users,
    private readonly messages: Messages,
    private readonly now: Clock,
  ) {}

  /** Sending again with the same reference, after a lost connection, does not repeat the message. */
  send(from: string, { to, text, reference }: Outgoing): { message: Message; isNew: boolean } {
    if (!this.users.exists(to)) {
      throw new Rejection("unknown_user");
    }
    return this.messages.add({
      from,
      to,
      text: validText(text),
      reference: validReference(reference),
      at: this.now(),
    });
  }

  /** What the user missed since the last message they have. */
  missed(user: string, lastSeq: number): Iterable<Message> {
    return this.messages.after(user, lastSeq);
  }
}
