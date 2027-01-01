/** An app, for the tests: it talks to the server only by what travels between them. */

import { ADMIN_KEY, address as server } from "./server";

export const PASSWORD = "a long password";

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
  return fetch(new URL(path, server), init);
}

export const rejection = async (response: Response) => [response.status, await response.json()];

export async function invite(): Promise<string> {
  const response = await request("POST", "/invitations", undefined, ADMIN_KEY);
  const { token } = (await response.json()) as { token: string };
  return token;
}

/** Opens an account and logs in. Returns the token of the session. */
export async function register(name: string): Promise<string> {
  const credentials = { name, password: PASSWORD };
  await request("POST", "/accounts", { ...credentials, invitation: await invite() });
  const response = await request("POST", "/sessions", credentials);
  const { token } = (await response.json()) as { token: string };
  return token;
}

export interface Connection {
  send(frame: unknown): void;
  say(to: string, text: string, reference: string): void;
  /** The next frame, parsed. */
  next(): Promise<Record<string, unknown>>;
  /** Waits until the server closes it. Returns the code. */
  closed(): Promise<number>;
}

export async function connect(token: string, after = 0): Promise<Connection> {
  const url = new URL(`/socket?after=${after}`, server);
  const socket = new WebSocket(url, { headers: { Authorization: `Bearer ${token}` } });
  const received: string[] = [];
  const waiting: ((frame: string) => void)[] = [];
  socket.addEventListener("message", ({ data }) => {
    const frame = String(data);
    const take = waiting.shift();
    if (take) {
      take(frame);
    } else {
      received.push(frame);
    }
  });
  const closeCode = new Promise<number>((resolve) => {
    socket.addEventListener("close", ({ code }) => resolve(code));
  });
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve);
    socket.addEventListener("error", reject);
  });
  const send = (frame: unknown) =>
    socket.send(typeof frame === "string" ? frame : JSON.stringify(frame));
  return {
    send,
    say: (to, text, reference) => send({ type: "send", to, text, reference }),
    async next() {
      const frame = received.shift() ?? (await new Promise<string>((take) => waiting.push(take)));
      return JSON.parse(frame) as Record<string, unknown>;
    },
    async closed() {
      while (socket.readyState === WebSocket.OPEN) {
        await Bun.sleep(1);
      }
      // The server on this computer says goodbye, but it does not hang up.
      socket.terminate();
      return closeCode;
    },
  };
}

/** A connection that already has what it had missed. */
export async function online(token: string): Promise<Connection> {
  const connection = await connect(token);
  let frame = await connection.next();
  while (frame.type !== "ready") {
    frame = await connection.next();
  }
  return connection;
}
