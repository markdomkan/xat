import { env, reset, runInDurableObject } from "cloudflare:test";
import { afterEach, describe, expect, it } from "vitest";
import { invite, online, PASSWORD, register, rejection, request } from "./client";

afterEach(reset);

describe("opening an account", () => {
  const open = async (change: object = {}) =>
    request("POST", "/accounts", {
      name: "ana",
      password: PASSWORD,
      invitation: await invite(),
      ...change,
    });

  it("lets the person log in", async () => {
    expect((await open()).status).toBe(201);
    const response = await request("POST", "/sessions", { name: "ana", password: PASSWORD });
    expect(response.status).toBe(200);
  });

  it.each([
    [{ invitation: "wrong" }, 403, "wrong_invitation"],
    [{ name: "Ana" }, 400, "invalid_name"],
    [{ password: "short" }, 400, "invalid_password"],
  ])("is rejected with %o", async (change, status, code) => {
    expect(await rejection(await open(change))).toEqual([status, { code }]);
  });

  it("spends the invitation, but not when it is rejected", async () => {
    await register("ana");
    const invitation = await invite();
    expect(await rejection(await open({ invitation }))).toEqual([409, { code: "name_taken" }]);
    expect((await open({ invitation, name: "joan" })).status).toBe(201);
    const again = await open({ invitation, name: "pau" });
    expect(await rejection(again)).toEqual([403, { code: "wrong_invitation" }]);
  });

  it("gives only one account when two people use the invitation at once", async () => {
    const invitation = await invite();
    const names = ["ana", "joan"];
    const answers = await Promise.all(names.map((name) => open({ invitation, name })));
    expect(answers.map(({ status }) => status).sort()).toEqual([201, 403]);
  });

  it("is rejected with an invitation that has expired", async () => {
    const invitation = await invite();
    const chat = env.CHAT.getByName("chat");
    await runInDurableObject(chat, (_, { storage }) =>
      storage.sql.exec("UPDATE invitations SET expires_at = 1").toArray(),
    );
    expect(await rejection(await open({ invitation }))).toEqual([
      403,
      { code: "wrong_invitation" },
    ]);
  });

  it("needs every field", async () => {
    const response = await request("POST", "/accounts", { name: "ana" });
    expect(await rejection(response)).toEqual([400, { code: "invalid_request" }]);
  });
});

describe("logging in", () => {
  it("gives a token that opens a connection", async () => {
    await register("ana");
    const response = await request("POST", "/sessions", { name: "ana", password: PASSWORD });
    const { token } = await response.json<{ token: string }>();
    await expect(online(token)).resolves.toBeDefined();
  });

  it.each([
    ["ana", "not the password"],
    ["nobody", PASSWORD],
  ])("is rejected for %s with %s", async (name, password) => {
    await register("ana");
    const response = await request("POST", "/sessions", { name, password });
    expect(await rejection(response)).toEqual([401, { code: "wrong_credentials" }]);
  });
});

describe("logging out", () => {
  it("closes the connections of that session and forgets the token", async () => {
    const token = await register("ana");
    const connection = await online(token);
    expect((await request("DELETE", "/sessions", undefined, token)).status).toBe(204);
    await expect(connection.closed).resolves.toBe(4001);
    const again = await request("DELETE", "/sessions", undefined, token);
    expect(await rejection(again)).toEqual([401, { code: "not_logged_in" }]);
  });
});

describe("the server", () => {
  it("knows nothing else", async () => {
    expect((await request("GET", "/messages")).status).toBe(404);
  });

  it("does not open a socket without logging in", async () => {
    expect((await request("GET", "/socket")).status).toBe(401);
  });
});
