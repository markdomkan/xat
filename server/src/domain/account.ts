import { Rejection } from "./rejection";

/** Lower case only, so two people cannot have names that look the same. */
const NAME = /^[a-z0-9_]{3,32}$/;
const MIN_PASSWORD = 8;
/** A longer one only makes the server work more. */
const MAX_PASSWORD = 128;

export function validName(name: string): string {
  if (!NAME.test(name)) {
    throw new Rejection("invalid_name");
  }
  return name;
}

export function validPassword(password: string): string {
  if (password.length < MIN_PASSWORD || password.length > MAX_PASSWORD) {
    throw new Rejection("invalid_password");
  }
  return password;
}
