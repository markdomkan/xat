import type { Accounts, Session } from "../application/accounts";
import { Rejection, type RejectionCode } from "../domain/rejection";
import { fields } from "./protocol";

const STATUS: Record<RejectionCode, number> = {
  invalid_request: 400,
  invalid_name: 400,
  invalid_password: 400,
  invalid_text: 400,
  not_logged_in: 401,
  wrong_credentials: 401,
  wrong_invitation: 403,
  unknown_user: 404,
  name_taken: 409,
};

/** What a request needs: the accounts, and the connections of the apps. */
export interface Server {
  accounts: Accounts;
  openSocket(session: Session, lastSeq: number): Response;
  closeSockets(session: Session): void;
}

type Route = (server: Server, request: Request) => Promise<Response>;

async function register({ accounts }: Server, request: Request) {
  const body = fields(await request.text(), ["name", "password", "invitation"]);
  const token = await accounts.register(body, body.invitation);
  return Response.json({ token }, { status: 201 });
}

async function logIn({ accounts }: Server, request: Request) {
  const body = fields(await request.text(), ["name", "password"]);
  return Response.json({ token: await accounts.logIn(body) });
}

function session({ accounts }: Server, request: Request): Promise<Session> {
  const token = request.headers.get("Authorization")?.replace(/^Bearer /, "") ?? "";
  return accounts.session(token);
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
