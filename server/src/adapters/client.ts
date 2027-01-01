const GROUPS = 8;
const GROUPS_OF_NETWORK = 4;

/** Who makes the request, by the address that Cloudflare saw. */
export function client(request: Request): string {
  const address = request.headers.get("CF-Connecting-IP") ?? "";
  return address.includes(":") ? network(address) : address;
}

/** With IPv6, each home has a whole network of addresses and can change them at will. */
function network(address: string): string {
  const [start = [], end = []] = address.split("::").map((part) => part.split(":"));
  const zeros = Array<string>(Math.max(0, GROUPS - start.length - end.length)).fill("0");
  return [...start, ...zeros, ...end].slice(0, GROUPS_OF_NETWORK).join(":");
}
