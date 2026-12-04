/* ---- Mixer --------------------------------------------------------------- */
/* The faders are real sliders: pointer-draggable, and operable with the arrow
   keys, Home, End and Page Up/Down. Locking one takes it out of the tab order
   and stops it responding — which is exactly what the lock does in the app. */

import { CHANNELS } from "./fixtures.js";
import { paintMeter } from "./meter.js";
import { toast } from "../chrome/toast.js";
import { whileVisible } from "../activity.js";

export function initMixer() {
  const mixer = document.getElementById("mixer");
  if (!mixer) return;

  const strips = CHANNELS.map((channel) => {
    const el = document.createElement("div");
    el.className = "strip";

    const meter = document.createElement("div");
    meter.className = "meter strip__meter";
    const segments = Array.from({ length: 12 }, () => {
      const seg = document.createElement("span");
      seg.className = "meter__seg";
      meter.append(seg);
      return seg;
    });

    const fader = document.createElement("div");
    fader.className = "fader";
    fader.tabIndex = 0;
    fader.setAttribute("role", "slider");
    fader.setAttribute("aria-orientation", "vertical");
    fader.setAttribute("aria-label", `${channel.name} level`);
    fader.setAttribute("aria-valuemin", "0");
    fader.setAttribute("aria-valuemax", "100");
    fader.innerHTML = '<span class="fader__cap"></span>';

    const stage = document.createElement("div");
    stage.className = "strip__stage";
    stage.append(meter, fader);

    const readout = document.createElement("span");
    readout.className = "strip__readout";

    const mute = document.createElement("button");
    mute.type = "button";
    mute.className = "strip__btn";
    mute.textContent = "M";
    mute.setAttribute("aria-label", `Mute ${channel.name}`);

    const lock = document.createElement("button");
    lock.type = "button";
    lock.className = "strip__btn strip__lock";
    lock.textContent = "L";
    lock.setAttribute("aria-label", `Lock the ${channel.name} slider`);

    const controls = document.createElement("div");
    controls.className = "strip__controls";
    controls.append(mute, lock);

    const name = document.createElement("span");
    name.className = "strip__name";
    name.textContent = channel.name;

    el.append(name, stage, readout, controls);
    mixer.append(el);

    const state = { ...channel, peak: channel.level };

    const render = () => {
      fader.style.setProperty("--level", state.level.toFixed(3));
      fader.setAttribute("aria-valuenow", Math.round(state.level * 100));
      // OBS reports volume in dB; -inf at the bottom of the throw.
      const db = state.level <= 0.001 ? "-inf" : (Math.log10(state.level) * 20).toFixed(1);
      readout.textContent = state.muted ? "muted" : `${db} dB`;
      fader.setAttribute("aria-valuetext", state.muted ? "Muted" : `${db} decibels`);
      fader.dataset.locked = String(state.locked);
      fader.setAttribute("aria-disabled", String(state.locked));
      fader.tabIndex = state.locked ? -1 : 0;
      mute.setAttribute("aria-pressed", String(state.muted));
      lock.setAttribute("aria-pressed", String(state.locked));
    };

    const setLevel = (next) => {
      if (state.locked) return;
      state.level = Math.min(1, Math.max(0, next));
      render();
    };

    // Pointer drag. Capture keeps the gesture alive if the pointer leaves the
    // 34px-wide track, which it will.
    fader.addEventListener("pointerdown", (event) => {
      if (state.locked) return;
      fader.setPointerCapture(event.pointerId);
      const move = (e) => {
        const rect = fader.getBoundingClientRect();
        setLevel(1 - (e.clientY - rect.top) / rect.height);
      };
      move(event);
      fader.addEventListener("pointermove", move);

      const end = () => {
        fader.removeEventListener("pointermove", move);
        fader.removeEventListener("pointerup", end);
        fader.removeEventListener("pointercancel", end);
        if (fader.hasPointerCapture(event.pointerId)) fader.releasePointerCapture(event.pointerId);
      };
      fader.addEventListener("pointerup", end);
      fader.addEventListener("pointercancel", end);
    });

    fader.addEventListener("keydown", (event) => {
      const steps = {
        ArrowUp: 0.02,
        ArrowRight: 0.02,
        ArrowDown: -0.02,
        ArrowLeft: -0.02,
        PageUp: 0.1,
        PageDown: -0.1,
      };
      if (event.key in steps) {
        event.preventDefault();
        setLevel(state.level + steps[event.key]);
      } else if (event.key === "Home") {
        event.preventDefault();
        setLevel(0);
      } else if (event.key === "End") {
        event.preventDefault();
        setLevel(1);
      }
    });

    mute.addEventListener("click", () => {
      state.muted = !state.muted;
      render();
    });

    lock.addEventListener("click", () => {
      state.locked = !state.locked;
      render();
      toast(state.locked ? `${channel.name} slider locked` : `${channel.name} slider unlocked`);
    });

    render();
    return { state, segments };
  });

  // The meters. Attack fast, release slow — the asymmetry is what makes it
  // read as audio instead of as a sine wave.
  strips.forEach(({ state, segments }) => paintMeter(segments, state.muted ? 0 : state.level * 0.8));

  let t = 0;
  whileVisible(mixer, 100, () => {
    t += 0.1;
    strips.forEach(({ state, segments }, i) => {
      const envelope =
        0.5 + 0.28 * Math.sin(t * 1.7 + i * 0.41) + 0.14 * Math.sin(t * 4.3 + i * 1.13);
      const target = state.muted ? 0 : Math.max(0, envelope) * state.level;
      const rate = target > state.peak ? 0.55 : 0.12;
      state.peak += (target - state.peak) * rate;
      paintMeter(segments, state.peak);
    });
  });
}
