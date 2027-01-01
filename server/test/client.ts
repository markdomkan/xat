/** An app, for the tests: it talks to the server only by what travels between them. */

import { exports } from "cloudflare:workers";

export const PASSWORD = "a long password";
export const ADMIN_KEY = "test-admin-key";

export function request(
  method: string,
  path: string,
  body?: object,
  token?: string,
  address = "192.0.2.1",
) {
  const headers = {
    "CF-Connecting-IP": address,
    ...(token && { Authorization: `Bearer ${token}` }),
  };
  const init = { method, headers, ...(body && { body: JSON.stringify(body) }) };
  return exports.default.fetch(`https://xat.test${path}`, init);
}

export const rejection = async (response: Response) => [response.status, await response.json()];

export async function invite(): Promise<string> {
  const response = await request("POST", "/invitations", undefined, ADMIN_KEY);
  const { token } = await response.json<{ token: string }>();
  return token;
}

/** Opens an account and logs in. Returns the token of the session. */
export async function register(name: string): Promise<string> {
  const credentials = { name, password: PASSWORD };
  await request("POST", "/accounts", { ...credentials, invitation: await invite() });
  const response = await request("POST", "/sessions", credentials);
  const { token } = await response.json<{ token: string }>();
  return token;
}

export interface Connection {
  send(frame: unknown): void;
  say(to: string, text: string, reference: string): void;
  /** The next frame, parsed. */
  next(): Promise<Record<string, unknown>>;
  closed: Promise<number>;
}

export async function connect(token: string, after = 0): Promise<Connection> {
  const headers = { Authorization: `Bearer ${token}`, Upgrade: "websocket" };
  const url = `https://xat.test/socket?after=${after}`;
  const { webSocket } = await exports.default.fetch(url, { headers });
  if (!webSocket) {
    throw new Error("the server did not open a socket");
  }
  const received: string[] = [];
  const waiting: ((frame: string) => void)[] = [];
  webSocket.addEventListener("message", ({ data }) => {
    const frame = String(data);
    const take = waiting.shift();
    take ? take(frame) : received.push(frame);
  });
  const closed = new Promise<number>((resolve) => {
    webSocket.addEventListener("close", ({ code }) => resolve(code));
  });
  webSocket.accept();
  const send = (frame: unknown) =>
    webSocket.send(typeof frame === "string" ? frame : JSON.stringify(frame));
  return {
    send,
    say: (to, text, reference) => send({ type: "send", to, text, reference }),
    async next() {
      const frame = received.shift() ?? (await new Promise<string>((take) => waiting.push(take)));
      return JSON.parse(frame);
    },
    closed,
  };
}

/** A connection that already has what it had missed. */
export async function online(token: string): Promise<Connection> {
  const connection = await connect(token);
  while ((await connection.next()).type !== "ready") {}
  return connection;
}
