/** What travels between an app and the server. docs: README.md */

import type { Outgoing } from "../application/messaging";
import type { Message } from "../domain/message";
import { Rejection, type RejectionCode } from "../domain/rejection";

export function fields<Name extends string>(
  json: string,
  names: readonly Name[],
): Record<Name, string> {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    throw new Rejection("invalid_request");
  }
  const object = typeof value === "object" && value !== null ? value : {};
  const entries = names.map((name) => {
    const field: unknown = Reflect.get(object, name);
    if (typeof field !== "string") {
      throw new Rejection("invalid_request");
    }
    return [name, field] as const;
  });
  return Object.fromEntries(entries) as Record<Name, string>;
}

export function outgoing(frame: string | ArrayBuffer): Outgoing {
  if (typeof frame !== "string") {
    throw new Rejection("invalid_request");
  }
  const { type, to, text, reference } = fields(frame, ["type", "to", "text", "reference"]);
  if (type !== "send") {
    throw new Rejection("invalid_request");
  }
  return { to, text, reference };
}

/** Only its sender gets the reference. */
export function messageFrame({ reference, ...message }: Message, reader: string): string {
  const own = message.from === reader ? { reference } : {};
  return JSON.stringify({ type: "message", ...message, ...own });
}

/** With the reference of the message that was not sent, if the frame had one. */
export function errorFrame(code: RejectionCode, reference: string | undefined): string {
  return JSON.stringify({ type: "error", code, reference });
}

export const READY_FRAME = JSON.stringify({ type: "ready" });
