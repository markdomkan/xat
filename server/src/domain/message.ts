import { Rejection } from "./rejection";

const MAX_TEXT = 4096;
const MAX_REFERENCE = 64;

/** A text from one person to another. */
export interface Message {
  /** Its place among all the messages: a later one has a higher number. */
  seq: number;
  from: string;
  to: string;
  text: string;
  /** Unix seconds. */
  at: number;
  /** What the sender called it before it had a number, to recognise it when it comes back. */
  reference: string;
}

export type Draft = Omit<Message, "seq">;

export function validText(text: string): string {
  if (text.trim() === "" || text.length > MAX_TEXT) {
    throw new Rejection("invalid_text");
  }
  return text;
}

export function validReference(reference: string): string {
  if (reference === "" || reference.length > MAX_REFERENCE) {
    throw new Rejection("invalid_request");
  }
  return reference;
}
