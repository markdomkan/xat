import { env, reset, runInDurableObject } from "cloudflare:test";
import { afterEach, describe, expect, it } from "vitest";
import { ADMIN_KEY, PASSWORD, register, request } from "./client";

const MAX = 10;
const HOME = "192.0.2.1";

afterEach(reset);

const logIn = async (password: string, address = HOME) => {
  const body = { name: "ana", password };
  return (await request("POST", "/sessions", body, undefined, address)).status;
};
const invite = async (key: string) =>
  (await request("POST", "/invitations", undefined, key, HOME)).status;
/** All at once, as someone in a hurry would. */
const fail = (times: number, address = HOME) =>
  Promise.all(Array.from({ length: times }, () => logIn("wrong", address)));

describe("too many wrong passwords", () => {
  it("make even the right one wait", async () => {
    await register("ana");
    const answers = await fail(MAX + 2);
    expect(answers.filter((status) => status === 401)).toHaveLength(MAX);
    expect(await logIn(PASSWORD)).toBe(429);
    expect(await invite(ADMIN_KEY)).toBe(429);
  });

  it("count for the key of the server too", async () => {
    for (let i = 0; i < MAX; i++) {
      expect(await invite("wrong")).toBe(401);
    }
    expect(await invite(ADMIN_KEY)).toBe(429);
  });

  it("do not stop anyone else", async () => {
    await register("ana");
    await fail(MAX);
    expect(await logIn(PASSWORD, "192.0.2.2")).toBe(200);
  });

  it("are the same for a whole IPv6 network", async () => {
    await register("ana");
    await fail(MAX, "2001:db8::1");
    expect(await logIn(PASSWORD, "2001:db8:0:0:5::2")).toBe(429);
    expect(await logIn(PASSWORD, "2001:db8:0:1::1")).toBe(200);
  });

  it("are not forgotten by being right", async () => {
    await register("ana");
    await fail(MAX - 1);
    expect(await logIn(PASSWORD)).toBe(200);
    expect(await logIn("wrong")).toBe(401);
    expect(await logIn(PASSWORD)).toBe(429);
  });

  it("are forgotten after a while", async () => {
    await register("ana");
    await fail(MAX);
    await runInDurableObject(env.CHAT.getByName("chat"), (_, { storage }) =>
      storage.sql.exec("UPDATE failed_attempts SET until = 1").toArray(),
    );
    expect(await logIn(PASSWORD)).toBe(200);
  });
});
