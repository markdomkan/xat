import { reset } from "cloudflare:test";
import { afterEach, describe, expect, it } from "vitest";
import { ADMIN_KEY, connect, online, PASSWORD, register, rejection, request } from "./client";

const WEEK = 7 * 24 * 60 * 60;

afterEach(reset);

const administer = (method: string, path: string, body?: object) =>
  request(method, path, body, ADMIN_KEY);
const users = async () => (await administer("GET", "/users")).json();
const remove = (name: string) => administer("DELETE", "/users", { name });

describe("the administration", () => {
  it.each([
    ["POST", "/invitations"],
    ["GET", "/users"],
    ["DELETE", "/users"],
  ])("needs its key for %s %s", async (method, path) => {
    await register("ana");
    const session = await register("joan");
    for (const key of ["", "wrong", "%", session]) {
      const response = await request(method, path, method === "GET" ? undefined : {}, key);
      expect(await rejection(response)).toEqual([401, { code: "wrong_admin_key" }]);
    }
    expect(await users()).toEqual({ users: ["ana", "joan"] });
  });

  it("takes the key as in a URL", async () => {
    const key = ADMIN_KEY.replaceAll("-", "%2D");
    expect((await request("GET", "/users", undefined, key)).status).toBe(200);
  });

  it("invites for a week", async () => {
    const response = await administer("POST", "/invitations");
    const { expiresAt } = await response.json<{ expiresAt: number }>();
    expect(response.status).toBe(201);
    expect(expiresAt - Date.now() / 1000).toBeCloseTo(WEEK, -2);
  });
});

describe("removing a user", () => {
  it("ends their sessions", async () => {
    const token = await register("ana");
    const connection = await online(token);
    expect((await remove("ana")).status).toBe(204);
    await expect(connection.closed).resolves.toBe(4001);
    expect((await request("DELETE", "/sessions", undefined, token)).status).toBe(401);
    const logIn = await request("POST", "/sessions", { name: "ana", password: PASSWORD });
    expect(logIn.status).toBe(401);
    expect(await users()).toEqual({ users: [] });
  });

  it("leaves nothing to who takes the name later", async () => {
    const ana = await online(await register("ana"));
    const joan = await register("joan");
    const pau = await online(await register("pau"));
    ana.say("joan", "a secret", "1");
    await ana.next();
    pau.say("joan", "hello", "1");
    await pau.next();
    await remove("ana");

    const another = await connect(await register("ana"));
    expect(await another.next()).toEqual({ type: "ready" });
    const missed = await connect(joan);
    expect(await missed.next()).toMatchObject({ from: "pau", text: "hello" });
    expect(await missed.next()).toEqual({ type: "ready" });
  });

  it("does nothing if there is nobody with that name", async () => {
    expect(await rejection(await remove("nobody"))).toEqual([404, { code: "unknown_user" }]);
  });
});
