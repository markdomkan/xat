# The server of our own chat

A very simple chat, to have a second channel in Xat: accounts, and text between two people. It runs on [Cloudflare Workers](https://developers.cloudflare.com/workers/), with one [Durable Object](https://developers.cloudflare.com/durable-objects/) that keeps everything in its SQLite database.

**Messages are not encrypted end to end**: whoever runs the server can read them. Do not send anything private.

## Run it

It needs [Bun](https://bun.sh) and [Node](https://nodejs.org) 22.19 or later. Nothing is installed outside this folder, and no Cloudflare account is needed.

```sh
bun install
cp .dev.vars.example .dev.vars
bun run dev      # http://localhost:8787
bun run check    # format, lint, types and tests
```

`.dev.vars` has the `INVITATION`, the word that is needed to open an account. It is not committed. Without it, nobody can open one. The local data is in `.wrangler/`.

## Protocol

Accounts:

| Request            | Body                                 | Answer                                                       |
| ------------------ | ------------------------------------ | ------------------------------------------------------------ |
| `POST /accounts`   | `{"name", "password", "invitation"}` | `201 {"token"}`                                              |
| `POST /sessions`   | `{"name", "password"}`               | `200 {"token"}`                                              |
| `DELETE /sessions` |                                      | `204`, and closes the sockets of that session with code 4001 |

A name has 3 to 32 lower case letters, numbers or `_`, and a password at least 8 characters. An error answers `{"code"}`, with a code of `src/domain/rejection.ts`.

Messages travel on a WebSocket: `GET /socket?after=<seq>`, with the header `Authorization: Bearer <token>`, like `DELETE /sessions`.

On connecting, the server sends every message to or from you with a `seq` higher than `after`, and then `{"type": "ready"}`. After that, it sends each message as it arrives.

The app sends:

```json
{ "type": "send", "to": "joan", "text": "Hello", "reference": "a1" }
```

and every socket of both people gets:

```json
{
  "type": "message",
  "seq": 1,
  "from": "ana",
  "to": "joan",
  "text": "Hello",
  "at": 1798706000,
  "reference": "a1"
}
```

Only the sender gets the `reference`, which the app chooses, different for each message. If the connection drops before the message comes back, send it again with the same one: it is not repeated. A message that cannot be sent answers `{"type": "error", "code", "reference"}`.

The text `ping` is answered with `pong` without waking the server.

## Not done yet

- It is not published. Before that it needs a Cloudflare account and the `INVITATION` as a [secret](https://developers.cloudflare.com/workers/configuration/secrets/).
- Nothing limits how many times a password can be tried.
