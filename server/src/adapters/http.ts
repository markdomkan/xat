import type { Accounts, Session } from "../application/accounts";
import type { Administration } from "../application/administration";
import type { Attempts } from "../application/attempts";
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

/** What a request needs: the accounts, the administration, the limit of passwords, and the connections of the apps. */
export interface Server {
  accounts: Accounts;
  administration: Administration;
  attempts: Attempts;
  openSocket(session: Session, lastSeq: number): Response;
  /** Closes their connections. */
  closeSession(session: Session): void;
  closeUser(user: string): void;
}

type Route = (server: Server, request: Request) => Promise<Response>;

async function register({ accounts }: Server, request: Request) {
  const body = fields(await request.text(), ["name", "password", "invitation"]);
  await accounts.register(body, body.invitation);
  return new Response(null, { status: 201 });
}

async function invite(server: Server, request: Request) {
  const administration = await administer(server, request);
  return Response.json(await administration.invite(), { status: 201 });
}

async function listUsers(server: Server, request: Request) {
  const administration = await administer(server, request);
  return Response.json({ users: administration.users() });
}

async function removeUser(server: Server, request: Request) {
  const administration = await administer(server, request);
  const { name } = fields(await request.text(), ["name"]);
  administration.remove(name);
  server.closeUser(name);
  return new Response(null, { status: 204 });
}

async function logIn({ accounts, attempts }: Server, request: Request) {
  const body = fields(await request.text(), ["name", "password"]);
  const token = await attempts.limit(client(request), () => accounts.logIn(body));
  return Response.json({ token });
}

function bearer(request: Request): string {
  return request.headers.get("Authorization")?.replace(/^Bearer /, "") ?? "";
}

/** The administration, for who has its key. */
async function administer({ administration, attempts }: Server, request: Request) {
  await attempts.limit(client(request), () => administration.check(adminKey(request)));
  return administration;
}

/** A header only takes plain letters, so the key comes as in a URL. */
function adminKey(request: Request): string {
  try {
    return decodeURIComponent(bearer(request));
  } catch {
    return "";
  }
}

function session({ accounts }: Server, request: Request): Promise<Session> {
  return accounts.session(bearer(request));
}

async function logOut(server: Server, request: Request) {
  const current = await session(server, request);
  server.accounts.logOut(current);
  server.closeSession(current);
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
  "GET /users": listUsers,
  "DELETE /users": removeUser,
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
