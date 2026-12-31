import { evictAllDurableObjects, reset } from "cloudflare:test";
import { afterEach, describe, expect, it } from "vitest";
import { connect, online, register } from "./client";

afterEach(reset);

async function anaAndJoan() {
  const ana = await register("ana");
  const joan = await register("joan");
  return { ana, joan };
}

const hello = { type: "message", seq: 1, from: "ana", to: "joan", text: "Hello" };

describe("a message", () => {
  it("reaches every connection of both people", async () => {
    const tokens = await anaAndJoan();
    const phone = await online(tokens.ana);
    const computer = await online(tokens.ana);
    const joan = await online(tokens.joan);

    phone.say("joan", "Hello", "a1");

    expect(await phone.next()).toMatchObject({ ...hello, reference: "a1" });
    expect(await computer.next()).toMatchObject({ ...hello, reference: "a1" });
    const received = await joan.next();
    expect(received).toMatchObject(hello);
    expect(received).not.toHaveProperty("reference");
  });

  it("is not seen by anyone else", async () => {
    const tokens = await anaAndJoan();
    const pau = await online(await register("pau"));
    const ana = await online(tokens.ana);
    ana.say("joan", "Hello", "a1");
    await ana.next();

    pau.say("pau", "Note to myself", "p1");

    expect(await pau.next()).toMatchObject({ text: "Note to myself" });
  });

  it("is not repeated when it is sent again", async () => {
    const tokens = await anaAndJoan();
    const ana = await online(tokens.ana);
    ana.say("joan", "Hello", "a1");
    await ana.next();

    ana.say("joan", "Hello", "a1");
    ana.say("joan", "Bye", "a2");

    expect(await ana.next()).toMatchObject({ seq: 1, text: "Hello" });
    expect(await ana.next()).toMatchObject({ text: "Bye" });
    const joan = await connect(tokens.joan);
    expect(await joan.next()).toMatchObject({ text: "Hello" });
    expect(await joan.next()).toMatchObject({ text: "Bye" });
    expect(await joan.next()).toEqual({ type: "ready" });
  });
});

describe("a lost connection", () => {
  it("waits for who is not connected, after the last one they have", async () => {
    const tokens = await anaAndJoan();
    const ana = await online(tokens.ana);
    ana.say("joan", "One", "a1");
    ana.say("joan", "Two", "a2");
    await ana.next();
    await ana.next();

    const joan = await connect(tokens.joan, 1);

    expect(await joan.next()).toMatchObject({ seq: 2, text: "Two" });
    expect(await joan.next()).toEqual({ type: "ready" });
  });

  it("is sent after the server has slept", async () => {
    const tokens = await anaAndJoan();
    const ana = await online(tokens.ana);
    const joan = await online(tokens.joan);

    await evictAllDurableObjects();
    ana.say("joan", "Hello", "a1");

    expect(await joan.next()).toMatchObject(hello);
  });
});

describe("what cannot be sent", () => {
  it.each([
    [{ to: "nobody" }, "unknown_user"],
    [{ text: "  " }, "invalid_text"],
    [{ text: "x".repeat(4097) }, "invalid_text"],
  ])("is answered with an error: %o", async (change, code) => {
    const ana = await online((await anaAndJoan()).ana);

    ana.send({ type: "send", to: "joan", text: "Hello", reference: "a1", ...change });

    expect(await ana.next()).toEqual({ type: "error", code, reference: "a1" });
  });

  it.each(["not json", '{"type":"shout"}', "null"])("is not understood: %s", async (frame) => {
    const ana = await online(await register("ana"));

    ana.send(frame);

    expect(await ana.next()).toEqual({ type: "error", code: "invalid_request" });
  });
});
