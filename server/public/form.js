/** What a page asks of the server, and why the server refuses. */

import { text } from "./texts.js";

/** Calls `ask` with what was written in the form of the page, and `show` with the answer. */
export function onSubmit(ask, show) {
  const form = document.querySelector("form");
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const written = Object.fromEntries(new FormData(form));
    attempt(form.querySelector("button"), () => ask(written), show);
  });
}

/** Calls `show` with the answer to `ask`, or says what went wrong. Meanwhile, the button waits. */
export async function attempt(button, ask, show) {
  const error = document.querySelector("#error");
  button.disabled = true;
  error.hidden = true;
  try {
    await show(await answerOf(ask()));
  } catch (refusal) {
    error.textContent = text(refusal.message);
    error.hidden = false;
  } finally {
    button.disabled = false;
  }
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
