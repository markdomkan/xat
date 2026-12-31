import type { PasswordHash, Secrets } from "../application/ports";

/** The most that Workers allow. */
const ITERATIONS = 100_000;
const BYTES = 32;

const encoder = new TextEncoder();
const hex = (bytes: ArrayBuffer | Uint8Array) => new Uint8Array(bytes).toHex();
const random = () => crypto.getRandomValues(new Uint8Array(BYTES));
const digest = (text: string) => crypto.subtle.digest("SHA-256", encoder.encode(text));

async function derive(password: string, salt: Uint8Array): Promise<ArrayBuffer> {
  const key = await crypto.subtle.importKey("raw", encoder.encode(password), "PBKDF2", false, [
    "deriveBits",
  ]);
  const algorithm = { name: "PBKDF2", hash: "SHA-256", salt, iterations: ITERATIONS };
  return crypto.subtle.deriveBits(algorithm, key, BYTES * 8);
}

export const webCryptoSecrets: Secrets = {
  async hashPassword(password): Promise<PasswordHash> {
    const salt = random();
    return { salt: hex(salt), hash: hex(await derive(password, salt)) };
  },

  async matches(password, kept) {
    const given = await derive(password, Uint8Array.fromHex(kept.salt));
    return crypto.subtle.timingSafeEqual(given, Uint8Array.fromHex(kept.hash));
  },

  // Their digests have the same length, which the comparison needs.
  async isSame(given, expected) {
    return crypto.subtle.timingSafeEqual(await digest(given), await digest(expected));
  },

  newToken: () => hex(random()),
  fingerprint: async (token) => hex(await digest(token)),
};
