import { reset } from "cloudflare:test";
import { afterEach, describe, expect, it } from "vitest";
import { online, PASSWORD, register, request } from "./client";

afterEach(reset);

const account = { name: "ana", password: PASSWORD, invitation: "test-invitation" };
const rejection = async (response: Response) => [response.status, await response.json()];

describe("opening an account", () => {
  it("logs in", async () => {
    expect((await request("POST", "/accounts", account)).status).toBe(201);
  });

  it.each([
    [{ invitation: "wrong" }, 403, "wrong_invitation"],
    [{ name: "Ana" }, 400, "invalid_name"],
    [{ password: "short" }, 400, "invalid_password"],
  ])("is rejected with %o", async (change, status, code) => {
    const response = await request("POST", "/accounts", { ...account, ...change });
    expect(await rejection(response)).toEqual([status, { code }]);
  });

  it("is rejected with a name that is taken", async () => {
    await register("ana");
    const response = await request("POST", "/accounts", account);
    expect(await rejection(response)).toEqual([409, { code: "name_taken" }]);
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
    expect((await request("GET", "/users")).status).toBe(404);
  });

  it("does not open a socket without logging in", async () => {
    expect((await request("GET", "/socket")).status).toBe(401);
  });
});
