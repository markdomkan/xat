export { ChatServer } from "./adapters/chat-server";

/** One server for everybody: see `ChatServer`. */
const ONLY_SERVER = "chat";

export default {
  fetch(request, env) {
    return env.CHAT.getByName(ONLY_SERVER).fetch(request);
  },
} satisfies ExportedHandler<Env>;
