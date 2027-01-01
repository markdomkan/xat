export type RejectionCode =
  | "invalid_request"
  | "invalid_name"
  | "invalid_password"
  | "invalid_text"
  | "wrong_invitation"
  | "wrong_admin_key"
  | "wrong_credentials"
  | "too_many_attempts"
  | "name_taken"
  | "not_logged_in"
  | "unknown_user";

/** Something a user asked for that cannot be done. The code tells the app which text to show. */
export class Rejection extends Error {
  constructor(readonly code: RejectionCode) {
    super(code);
  }
}
