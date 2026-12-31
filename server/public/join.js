import { onSubmit } from "./form.js";
import { translatePage } from "./texts.js";

translatePage();

onSubmit(
  ({ name, password }) =>
    fetch("/accounts", {
      method: "POST",
      body: JSON.stringify({
        name: name.trim().toLowerCase(),
        password,
        invitation: location.hash.slice(1),
      }),
    }),
  () => {
    document.querySelector("#ask").hidden = true;
    document.querySelector("#done").hidden = false;
  },
);
