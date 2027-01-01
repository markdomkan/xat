import { attempt, onSubmit } from "./form.js";
import { language, text, translatePage } from "./texts.js";

translatePage();

const find = (selector) => document.querySelector(selector);
const link = find("#link");
const create = find("#create");
const copy = find("#copy");

/** Only while the page is open. */
let key = "";

function ask(method, path, body) {
  // A header only takes plain letters.
  const headers = { Authorization: `Bearer ${encodeURIComponent(key)}` };
  return fetch(path, { method, headers, body: body && JSON.stringify(body) });
}

const askUsers = () => ask("GET", "/users");

async function showUsers(response) {
  const { users } = await response.json();
  find("ul").replaceChildren(...users.map(row));
  find("#nobody").hidden = users.length > 0;
}

function row(name) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = text("remove");
  button.setAttribute("aria-label", `${text("remove")} ${name}`);
  button.addEventListener("click", () => {
    if (confirm(text("removeWarning").replace("{}", name))) {
      attempt(
        button,
        () => ask("DELETE", "/users", { name }),
        () => attempt(button, askUsers, showUsers),
      );
    }
  });
  const item = document.createElement("li");
  item.append(name, button);
  return item;
}

onSubmit(
  (written) => {
    key = written.key;
    return askUsers();
  },
  async (response) => {
    await showUsers(response);
    find("form").hidden = true;
    find("#invite").hidden = false;
    find("#users").hidden = false;
  },
);

async function showLink(response) {
  const { token, expiresAt } = await response.json();
  // What goes after the `#` never reaches the server, so it is in no log.
  link.value = `${location.origin}/join#${token}`;
  const day = new Date(expiresAt * 1000).toLocaleDateString(language, { dateStyle: "long" });
  find("#expiry").textContent = text("expires").replace("{}", day);
  copy.textContent = text("copy");
  find("#result").hidden = false;
}

create.addEventListener("click", () =>
  attempt(create, () => ask("POST", "/invitations"), showLink),
);

copy.addEventListener("click", async () => {
  await navigator.clipboard.writeText(link.value);
  copy.textContent = text("copied");
});
