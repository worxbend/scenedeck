/* ---- Copy buttons -------------------------------------------------------- */

import { toast } from "./toast.js";

export function initCopy() {
  document.querySelectorAll("[data-copy]").forEach((button) => {
    button.addEventListener("click", async () => {
      const text = button.getAttribute("data-copy");
      try {
        await navigator.clipboard.writeText(text);
      } catch (e) {
        // Clipboard access can be refused (insecure context, permissions).
        // Say so rather than showing a success state that did not happen.
        toast("Copy blocked — select the command instead");
        return;
      }
      button.setAttribute("data-copied", "true");
      toast("Copied to clipboard");
      setTimeout(() => button.removeAttribute("data-copied"), 1600);
    });
  });
}
