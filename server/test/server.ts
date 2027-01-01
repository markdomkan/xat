/** The server of the tests: the same code and runtime as in Cloudflare, on this computer. */

import { Miniflare } from "miniflare";
import wrangler from "../wrangler.jsonc";

export const ADMIN_KEY = "test-admin-key";

const { compatibility_date: compatibilityDate } = wrangler as { compatibility_date: string };
const WORKER = "xat";
const CLASS = "ChatServer";
const CHAT = { name: "chat" };

const { outputs } = await Bun.build({
  entrypoints: [`${import.meta.dir}/../src/index.ts`],
  external: ["cloudflare:workers"],
});
const code = await Promise.all(outputs.map((output) => output.text()));

const miniflare = new Miniflare({
  logRequests: false,
  unsafeInspectDurableObjects: true,
  workers: [
    {
      config: {
        name: WORKER,
        compatibilityDate,
        manifest: {
          mainModule: "index.js",
          modulesRoot: "/",
          modules: { "index.js": { type: "esm", contents: code.join("\n") } },
        },
        env: {
          ADMIN_KEY: { type: "text", value: ADMIN_KEY },
          CHAT: { type: "durable-object", worker: WORKER, exportName: CLASS },
        },
        exports: { [CLASS]: { type: "durable-object", storage: "sqlite" } },
      },
      // The tests say the address of each app.
      dev: { stripCfConnectingIp: false },
    },
  ],
});

export const address = await miniflare.ready;

/** What only time can change is changed in the database. */
export async function query<Row extends Record<string, string>>(sql: string): Promise<Row[]> {
  const database = await miniflare.unsafeGetDurableObjectStorage(WORKER, CLASS, CHAT);
  return database.exec<Row>(sql);
}

/** As Cloudflare does when nothing happens for a while: the connections stay open. */
export const sleep = () =>
  miniflare.unsafeEvictDurableObject(WORKER, CLASS, { ...CHAT, webSockets: "hibernate" });

/** Leaves it as new. */
export async function reset() {
  const tables = await query<{ name: string }>(
    "SELECT name FROM sqlite_master WHERE type = 'table'",
  );
  for (const { name } of tables) {
    await query(`DELETE FROM "${name}"`);
  }
  await miniflare.unsafeEvictDurableObject(WORKER, CLASS, { ...CHAT, webSockets: "close" });
}

export const stop = () => miniflare.dispose();
