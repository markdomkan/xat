import type { Accounts, Session } from "../application/accounts";
import type { Attempts } from "../application/attempts";
import type { Inviting } from "../application/inviting";
import { Rejection, type RejectionCode } from "../domain/rejection";
import { client } from "./client";
import { fields } from "./protocol";

const STATUS: Record<RejectionCode, number> = {
  invalid_request: 400,
  invalid_name: 400,
  invalid_password: 400,
  invalid_text: 400,
  not_logged_in: 401,
  wrong_credentials: 401,
  wrong_admin_key: 401,
  wrong_invitation: 403,
  unknown_user: 404,
  name_taken: 409,
  too_many_attempts: 429,
};

/** What a request needs: the accounts, the invitations, the limit of passwords, and the connections of the apps. */
export interface Server {
  accounts: Accounts;
  inviting: Inviting;
  attempts: Attempts;
  openSocket(session: Session, lastSeq: number): Response;
  closeSockets(session: Session): void;
}

type Route = (server: Server, request: Request) => Promise<Response>;

async function register({ accounts }: Server, request: Request) {
  const body = fields(await request.text(), ["name", "password", "invitation"]);
  await accounts.register(body, body.invitation);
  return new Response(null, { status: 201 });
}

async function invite({ inviting, attempts }: Server, request: Request) {
  const invitation = await attempts.limit(client(request), () => inviting.invite(bearer(request)));
  return Response.json(invitation, { status: 201 });
}

async function logIn({ accounts, attempts }: Server, request: Request) {
  const body = fields(await request.text(), ["name", "password"]);
  const token = await attempts.limit(client(request), () => accounts.logIn(body));
  return Response.json({ token });
}

function bearer(request: Request): string {
  return request.headers.get("Authorization")?.replace(/^Bearer /, "") ?? "";
}

function session({ accounts }: Server, request: Request): Promise<Session> {
  return accounts.session(bearer(request));
}

async function logOut(server: Server, request: Request) {
  const current = await session(server, request);
  server.accounts.logOut(current);
  server.closeSockets(current);
  return new Response(null, { status: 204 });
}

async function connect(server: Server, request: Request) {
  const current = await session(server, request);
  const lastSeq = Number(new URL(request.url).searchParams.get("after") ?? 0);
  const isUpgrade = request.headers.get("Upgrade")?.toLowerCase() === "websocket";
  if (!isUpgrade || !Number.isSafeInteger(lastSeq)) {
    throw new Rejection("invalid_request");
  }
  return server.openSocket(current, lastSeq);
}

const ROUTES: Record<string, Route> = {
  "POST /invitations": invite,
  "POST /accounts": register,
  "POST /sessions": logIn,
  "DELETE /sessions": logOut,
  "GET /socket": connect,
};

export async function respond(server: Server, request: Request): Promise<Response> {
  const route = ROUTES[`${request.method} ${new URL(request.url).pathname}`];
  if (!route) {
    return new Response(null, { status: 404 });
  }
  try {
    return await route(server, request);
  } catch (error) {
    if (error instanceof Rejection) {
      return Response.json({ code: error.code }, { status: STATUS[error.code] });
    }
    throw error;
  }
}
