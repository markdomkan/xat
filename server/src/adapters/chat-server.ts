/** The only server: it keeps everything, so the messages have one order. */

import { DurableObject } from "cloudflare:workers";
import { Accounts, type Session } from "../application/accounts";
import { Administration } from "../application/administration";
import { Attempts } from "../application/attempts";
import { Messaging, type Outgoing } from "../application/messaging";
import { Rejection } from "../domain/rejection";
import { webCryptoSecrets } from "./crypto";
import { respond, type Server } from "./http";
import { errorFrame, messageFrame, outgoing, READY_FRAME } from "./protocol";
import { Sockets } from "./sockets";
import {
  createSchema,
  SqlFailedAttempts,
  SqlInvitations,
  SqlMessages,
  SqlSessions,
  SqlUsers,
} from "./sql-store";

const unixTime = () => Math.floor(Date.now() / 1000);

export class ChatServer extends DurableObject<Env> implements Server {
  readonly accounts: Accounts;
  readonly administration: Administration;
  readonly attempts: Attempts;
  private readonly messaging: Messaging;
  private readonly sockets: Sockets;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    const { sql } = ctx.storage;
    createSchema(sql);
    const users = new SqlUsers(sql);
    const invitations = new SqlInvitations(sql);
    const sessions = new SqlSessions(sql);
    const messages = new SqlMessages(sql);
    this.accounts = new Accounts(users, invitations, sessions, webCryptoSecrets, unixTime);
    const kept = { users, invitations, sessions, messages };
    this.administration = new Administration(kept, webCryptoSecrets, unixTime, env.ADMIN_KEY);
    this.attempts = new Attempts(new SqlFailedAttempts(sql), unixTime);
    this.messaging = new Messaging(users, messages, unixTime);
    this.sockets = new Sockets(ctx);
  }

  override fetch(request: Request): Promise<Response> {
    return respond(this, request);
  }

  /** Nothing else runs between these lines, so no message is lost or sent twice. */
  openSocket(session: Session, lastSeq: number): Response {
    const { client, server } = this.sockets.open(session);
    for (const message of this.messaging.missed(session.user, lastSeq)) {
      server.send(messageFrame(message, session.user));
    }
    server.send(READY_FRAME);
    return new Response(null, { status: 101, webSocket: client });
  }

  closeSession({ fingerprint }: Session): void {
    this.sockets.closeSession(fingerprint);
  }

  closeUser(user: string): void {
    this.sockets.closeUser(user);
  }

  override webSocketMessage(socket: WebSocket, frame: string | ArrayBuffer): void {
    // A connection that is being closed, as after logging out, sends nothing else.
    if (socket.readyState !== WebSocket.OPEN) {
      return;
    }
    const user = this.sockets.user(socket);
    let reference: string | undefined;
    try {
      const request = outgoing(frame);
      reference = request.reference;
      this.send(socket, user, request);
    } catch (error) {
      if (!(error instanceof Rejection)) {
        throw error;
      }
      socket.send(errorFrame(error.code, reference));
    }
  }

  private send(socket: WebSocket, user: string, request: Outgoing): void {
    const { message, isNew } = this.messaging.send(user, request);
    if (isNew) {
      this.sockets.deliver(message);
    } else {
      // Sent before, but the app did not get the answer.
      socket.send(messageFrame(message, user));
    }
  }
}
