/** The open connections of the apps. They stay open while the server sleeps. */

import type { Session } from "../application/accounts";
import type { Message } from "../domain/message";
import { messageFrame } from "./protocol";

/** The connection was closed because its session ended. */
const LOGGED_OUT = 4001;

const userTag = (user: string) => `user:${user}`;
const sessionTag = (fingerprint: string) => `session:${fingerprint}`;

export class Sockets {
  constructor(private readonly ctx: DurableObjectState) {
    // An app checks that it is still connected without waking the server.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  open({ user, fingerprint }: Session): { client: WebSocket; server: WebSocket } {
    const { 0: client, 1: server } = new WebSocketPair();
    this.ctx.acceptWebSocket(server, [userTag(user), sessionTag(fingerprint)]);
    server.serializeAttachment(user);
    return { client, server };
  }

  user(socket: WebSocket): string {
    return socket.deserializeAttachment() as string;
  }

  /** To every device of both people. */
  deliver(message: Message): void {
    for (const user of new Set([message.from, message.to])) {
      for (const socket of this.ctx.getWebSockets(userTag(user))) {
        socket.send(messageFrame(message, user));
      }
    }
  }

  closeSession(fingerprint: string): void {
    this.close(sessionTag(fingerprint));
  }

  closeUser(user: string): void {
    this.close(userTag(user));
  }

  private close(tag: string): void {
    for (const socket of this.ctx.getWebSockets(tag)) {
      socket.close(LOGGED_OUT, "logged out");
    }
  }
}
