/** The form of a page: it asks the server, and shows why it refuses. */

import { text } from "./texts.js";

/** Calls `ask` with what was written, and `show` with the answer. */
export function onSubmit(ask, show) {
  const form = document.querySelector("form");
  const button = form.querySelector("button");
  const error = document.querySelector("#error");
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    button.disabled = true;
    error.hidden = true;
    try {
      const written = Object.fromEntries(new FormData(form));
      await show(await answerOf(ask(written)));
    } catch (refusal) {
      error.textContent = text(refusal.message);
      error.hidden = false;
    } finally {
      button.disabled = false;
    }
  });
}

/** Fails with the code of the server, which is also the key of its text. */
async function answerOf(asked) {
  const response = await asked.catch(() => {
    throw new Error("unavailable");
  });
  if (!response.ok) {
    const { code } = await response.json().catch(() => ({ code: "unavailable" }));
    throw new Error(code);
  }
  return response;
}
