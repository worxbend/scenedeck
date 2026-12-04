/* ---- Toast --------------------------------------------------------------- */

let toastTimer = 0;

export function toast(message) {
  const el = document.getElementById("toast");
  el.textContent = message;
  el.setAttribute("data-shown", "");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.removeAttribute("data-shown"), 2000);
}
