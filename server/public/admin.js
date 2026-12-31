import { onSubmit } from "./form.js";
import { language, text, translatePage } from "./texts.js";

translatePage();

const link = document.querySelector("#link");
const copy = document.querySelector("#copy");

onSubmit(
  ({ key }) =>
    fetch("/invitations", { method: "POST", headers: { Authorization: `Bearer ${key}` } }),
  async (response) => {
    const { token, expiresAt } = await response.json();
    // What goes after the `#` never reaches the server, so it is in no log.
    link.value = `${location.origin}/join#${token}`;
    const day = new Date(expiresAt * 1000).toLocaleDateString(language, { dateStyle: "long" });
    document.querySelector("#expiry").textContent = text("expires").replace("{}", day);
    copy.textContent = text("copy");
    document.querySelector("#result").hidden = false;
  },
);

copy.addEventListener("click", async () => {
  await navigator.clipboard.writeText(link.value);
  copy.textContent = text("copied");
});
