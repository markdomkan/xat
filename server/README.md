# The server of our own chat

A very simple chat, the other channel of Xat: accounts, and text between two people. It runs on [Cloudflare Workers](https://developers.cloudflare.com/workers/), with one [Durable Object](https://developers.cloudflare.com/durable-objects/) that keeps everything in its SQLite database.

**Messages are not encrypted end to end**: whoever runs the server can read them. Do not send anything private.

## Run it

It needs [Bun](https://bun.sh) 1.5 or later, and [Node](https://nodejs.org) 22.19 or later for Wrangler, the tool of Cloudflare. Nothing is installed outside this folder, and no Cloudflare account is needed.

```sh
bun install
cp .dev.vars.example .dev.vars
bun run dev      # http://localhost:8787
bun run check    # format, lint, types and tests
```

`.dev.vars` has the `ADMIN_KEY`, the password to invite people. It is not committed. The local data is in `.wrangler/`.

## Invite someone

1. Open `/admin`, enter with the `ADMIN_KEY` and create a link. It opens one account, and lasts 7 days.
2. The person opens the link, `/join#<invitation>`, and chooses a name and a password.
3. They log in to Xat with them.

`/admin` also has the list of users. Removing one deletes the account and all its messages from the server.

The pages are in `public/`, in English, Spanish and Catalan.

## Protocol

Accounts:

| Request             | Body                                 | Answer                                                       |
| ------------------- | ------------------------------------ | ------------------------------------------------------------ |
| `POST /invitations` |                                      | `201 {"token", "expiresAt"}`, in Unix seconds                |
| `GET /users`        |                                      | `200 {"users"}`, their names                                 |
| `DELETE /users`     | `{"name"}`                           | `204`, and closes their sockets with code 4001               |
| `POST /accounts`    | `{"name", "password", "invitation"}` | `201`                                                        |
| `POST /sessions`    | `{"name", "password"}`               | `200 {"token"}`                                              |
| `DELETE /sessions`  |                                      | `204`, and closes the sockets of that session with code 4001 |

A name has 3 to 32 lower case letters, numbers or `_`, and a password at least 8 characters. After 10 wrong passwords in 15 minutes from the same address, no other is looked at: that stops one person, not many computers at once, so the `ADMIN_KEY` has to be long and random. An error answers `{"code"}`, with a code of `src/domain/rejection.ts`.

Messages travel on a WebSocket: `GET /socket?after=<seq>`, with the header `Authorization: Bearer <token>`, like `DELETE /sessions`. `/invitations` and `/users` have the `ADMIN_KEY` there instead, encoded as in a URL.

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

## Publish it

It is at <https://xat.markdomkan.workers.dev>, the address that Xat uses. With access to that Cloudflare account:

```sh
bunx wrangler login
bunx wrangler deploy
bunx wrangler secret put ADMIN_KEY   # only to change it
```
