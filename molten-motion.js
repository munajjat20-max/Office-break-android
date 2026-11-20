/*
 * Molten Silica Dynamic Animation & Motion System (MS-MOTION-001)
 * Office Break v2.6.6 Molten — Offline, Zero-Dependency, Demand-Driven Scheduler
 */
(function (global) {
  "use strict";

  const INTERACTIVE_SELECTOR = [
    ".ob-create-btn",
    ".ob-action-icon-btn",
    ".ob-template-tab",
    ".ob-tpl-card",
    ".ob-doc-row",
    ".ob-nav-item",
    ".ob-doc-tab-pill",
    ".ob-btn-primary",
    ".ob-btn-secondary",
    ".ob-theme-seg-btn"
  ].join(",");

  const STRONG_CONTROL_SELECTOR = ".ob-create-btn, .ob-action-icon-btn, .ob-template-tab, .ob-doc-tab-pill, .ob-nav-item, .ob-btn-primary, .ob-btn-secondary, .ob-theme-seg-btn";

  function isReducedMotionActive() {
    if (typeof document !== "undefined" && document.body && document.body.classList.contains("ms-reduce-effects")) {
      return true;
    }
    if (typeof window !== "undefined" && window.matchMedia) {
      try {
        if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return true;
      } catch (_) {}
    }
    return false;
  }

  // Delta-time spring-damper integrator (M2 / M3)
  function stepSpring(spring, target, dtSec) {
    const dt = Math.min(Math.max(dtSec, 0.001), 0.032); // Clamp dt to prevent jumps after interruptions
    const disp = spring.x - target;
    const acc = (-spring.stiffness * disp - spring.damping * spring.v) / spring.mass;
    spring.v += acc * dt;
    spring.x += spring.v * dt;
    const settled = Math.abs(spring.x - target) < 0.0008 && Math.abs(spring.v) < 0.002;
    if (settled) {
      spring.x = target;
      spring.v = 0;
    }
    return settled;
  }

  function createMoltenMotionEngine(opts) {
    opts = opts || {};
    const raf = opts.requestAnimationFrame || (typeof requestAnimationFrame === "function" ? requestAnimationFrame.bind(global) : function (cb) { return setTimeout(function () { cb(Date.now()); }, 16); });
    const caf = opts.cancelAnimationFrame || (typeof cancelAnimationFrame === "function" ? cancelAnimationFrame.bind(global) : clearTimeout);
    const nowFn = opts.now || (typeof performance !== "undefined" && performance.now ? performance.now.bind(performance) : Date.now);

    const surfaces = new Map();
    const active = new Set();
    let rafId = null;
    let lastTs = 0;
    let paused = false;
    let quality = "high"; // high | balanced | reduced
    let slowFrameStreak = 0;
    let lastTriggerRect = null;

    function getSurfaceState(el) {
      let st = surfaces.get(el);
      if (!st) {
        const strong = el.matches ? el.matches(STRONG_CONTROL_SELECTOR) : true;
        st = {
          el: el,
          mode: "idle", // idle | pressed | dragged | settling
          strong: strong,
          pressSpring: { x: 0, v: 0, stiffness: strong ? 340 : 280, damping: strong ? 24 : 26, mass: 1 },
          targetPress: 0,
          px: 0.5,
          py: 0.5,
          velX: 0,
          velY: 0,
          lastClientX: 0,
          lastClientY: 0,
          lastMoveTs: 0,
          pointerId: null
        };
        surfaces.set(el, st);
      }
      return st;
    }

    function applySurfaceVisuals(st) {
      const el = st.el;
      if (!el || !el.style) return;
      const p = st.pressSpring.x;
      if (isReducedMotionActive()) {
        el.style.transform = "";
        el.style.willChange = "";
        el.style.removeProperty("--ms-press");
        el.style.removeProperty("--ms-px");
        el.style.removeProperty("--ms-py");
        el.style.removeProperty("--ms-vx");
        el.style.removeProperty("--ms-vy");
        return;
      }

      const scaleDelta = st.strong ? 0.026 : 0.011;
      const scale = 1 - p * scaleDelta;
      const tx = st.strong ? (st.px - 0.5) * p * 2.2 : 0;
      const ty = st.strong ? (st.py - 0.5) * p * 1.6 : 0;

      if (p > 0.001 || st.mode === "pressed" || st.mode === "dragged") {
        el.style.willChange = "transform";
        el.style.transform = "translate3d(" + tx.toFixed(2) + "px," + ty.toFixed(2) + "px,0) scale(" + scale.toFixed(4) + ")";
        el.style.setProperty("--ms-press", p.toFixed(3));
        el.style.setProperty("--ms-px", (st.px * 100).toFixed(1) + "%");
        el.style.setProperty("--ms-py", (st.py * 100).toFixed(1) + "%");
        el.style.setProperty("--ms-vx", st.velX.toFixed(2));
        el.style.setProperty("--ms-vy", st.velY.toFixed(2));
      } else {
        el.style.transform = "";
        el.style.willChange = "";
        el.style.setProperty("--ms-press", "0");
      }
    }

    function ensureRunning() {
      if (paused || rafId !== null || active.size === 0) return;
      lastTs = nowFn();
      rafId = raf(tick);
    }

    function stopLoop() {
      if (rafId !== null) {
        caf(rafId);
        rafId = null;
      }
    }

    function tick(ts) {
      rafId = null;
      if (paused) return;
      const rawDtMs = Math.max(0, ts - lastTs);
      lastTs = ts;
      const dtSec = Math.min(rawDtMs / 1000, 0.032);

      // Phase E: Adaptive quality monitor
      if (rawDtMs > 24 && rawDtMs < 200) {
        slowFrameStreak += 1;
        if (slowFrameStreak >= 8 && quality === "high") quality = "balanced";
        else if (slowFrameStreak >= 18 && quality === "balanced") quality = "reduced";
      } else if (rawDtMs > 0 && rawDtMs < 18) {
        slowFrameStreak = Math.max(0, slowFrameStreak - 1);
      }

      const toRemove = [];
      active.forEach(function (st) {
        // Decay filtered velocity smoothly
        st.velX *= 0.84;
        st.velY *= 0.84;
        const settled = stepSpring(st.pressSpring, st.targetPress, dtSec);
        applySurfaceVisuals(st);
        if (settled && st.targetPress === 0 && st.mode !== "pressed" && st.mode !== "dragged") {
          st.mode = "idle";
          toRemove.push(st);
        }
      });

      for (let i = 0; i < toRemove.length; i++) {
        active.delete(toRemove[i]);
      }

      if (active.size > 0 && !paused) {
        rafId = raf(tick);
      }
    }

    function updateLocalCoords(st, clientX, clientY, ts) {
      const rect = st.el.getBoundingClientRect ? st.el.getBoundingClientRect() : { left: 0, top: 0, width: 100, height: 40 };
      const w = Math.max(1, rect.width);
      const h = Math.max(1, rect.height);
      st.px = Math.max(0, Math.min(1, (clientX - rect.left) / w));
      st.py = Math.max(0, Math.min(1, (clientY - rect.top) / h));
      if (st.lastMoveTs > 0 && ts > st.lastMoveTs) {
        const dt = Math.max(0.004, Math.min(0.05, (ts - st.lastMoveTs) / 1000));
        const instVx = (clientX - st.lastClientX) / (w * dt);
        const instVy = (clientY - st.lastClientY) / (h * dt);
        st.velX = st.velX * 0.65 + Math.max(-4, Math.min(4, instVx)) * 0.35;
        st.velY = st.velY * 0.65 + Math.max(-4, Math.min(4, instVy)) * 0.35;
      }
      st.lastClientX = clientX;
      st.lastClientY = clientY;
      st.lastMoveTs = ts;
    }

    function onPointerDown(el, ev) {
      if (el && el.getBoundingClientRect) {
        lastTriggerRect = el.getBoundingClientRect();
      }
      if (isReducedMotionActive()) return;
      const st = getSurfaceState(el);
      st.mode = "pressed";
      st.pointerId = ev && ev.pointerId != null ? ev.pointerId : null;
      st.targetPress = 1;
      if (ev && typeof ev.clientX === "number") {
        updateLocalCoords(st, ev.clientX, ev.clientY, nowFn());
      }
      if (el.classList) el.classList.add("ms-pressed");
      active.add(st);
      applySurfaceVisuals(st);
      ensureRunning();
    }

    function onPointerMove(el, ev) {
      const st = surfaces.get(el);
      if (!st || (st.mode !== "pressed" && st.mode !== "dragged")) return;
      if (st.pointerId !== null && ev && ev.pointerId != null && ev.pointerId !== st.pointerId) return;
      st.mode = "dragged";
      if (ev && typeof ev.clientX === "number") {
        updateLocalCoords(st, ev.clientX, ev.clientY, nowFn());
      }
      applySurfaceVisuals(st);
      ensureRunning();
    }

    function onPointerRelease(el) {
      const st = surfaces.get(el);
      if (!st) return;
      st.mode = "settling";
      st.pointerId = null;
      st.targetPress = 0;
      if (el.classList) el.classList.remove("ms-pressed");
      if (isReducedMotionActive()) {
        st.pressSpring.x = 0;
        st.pressSpring.v = 0;
        st.mode = "idle";
        applySurfaceVisuals(st);
        active.delete(st);
        return;
      }
      active.add(st);
      ensureRunning();
    }

    // M5: FLIP Glass Morphing between active pills/tabs
    function morphSelectionFLIP(prevEl, nextEl) {
      if (!prevEl || !nextEl || prevEl === nextEl || isReducedMotionActive()) return;
      if (!prevEl.getBoundingClientRect || !nextEl.getBoundingClientRect) return;
      const r1 = prevEl.getBoundingClientRect();
      const r2 = nextEl.getBoundingClientRect();
      if (!r1.width || !r2.width) return;
      const dx = r1.left - r2.left;
      const dy = r1.top - r2.top;
      const sx = r1.width / r2.width;
      const sy = r1.height / r2.height;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1 && Math.abs(sx - 1) < 0.02) return;
      if (typeof nextEl.animate === "function") {
        nextEl.style.willChange = "transform";
        const anim = nextEl.animate([
          { transform: "translate3d(" + dx.toFixed(1) + "px," + dy.toFixed(1) + "px,0) scale(" + sx.toFixed(3) + "," + sy.toFixed(3) + ")" },
          { transform: "translate3d(0,0,0) scale(1,1)" }
        ], { duration: 220, easing: "cubic-bezier(0.22, 1, 0.36, 1)" });
        anim.onfinish = function () { nextEl.style.willChange = ""; };
        anim.oncancel = function () { nextEl.style.willChange = ""; };
      }
    }

    // M6: Modal / Menu Expansion from Originating Trigger
    function animateModalFromTrigger(modalBoxEl, triggerRect) {
      if (!modalBoxEl || isReducedMotionActive()) return;
      const tr = triggerRect || lastTriggerRect;
      if (!tr || !modalBoxEl.getBoundingClientRect || typeof modalBoxEl.animate !== "function") return;
      const mr = modalBoxEl.getBoundingClientRect();
      if (!mr.width || !mr.height) return;
      const dx = (tr.left + tr.width * 0.5) - (mr.left + mr.width * 0.5);
      const dy = (tr.top + tr.height * 0.5) - (mr.top + mr.height * 0.5);
      const sx = Math.max(0.35, Math.min(0.92, tr.width / mr.width));
      const sy = Math.max(0.35, Math.min(0.92, tr.height / mr.height));
      modalBoxEl.style.willChange = "transform, opacity";
      const anim = modalBoxEl.animate([
        { transform: "translate3d(" + (dx * 0.45).toFixed(1) + "px," + (dy * 0.45).toFixed(1) + "px,0) scale(" + sx.toFixed(3) + "," + sy.toFixed(3) + ")", opacity: 0.45 },
        { transform: "translate3d(0,0,0) scale(1,1)", opacity: 1 }
      ], { duration: 240, easing: "cubic-bezier(0.22, 1, 0.36, 1)" });
      anim.onfinish = function () { modalBoxEl.style.willChange = ""; };
      anim.oncancel = function () { modalBoxEl.style.willChange = ""; };
    }

    function setPaused(nextPaused) {
      paused = !!nextPaused;
      if (paused) {
        stopLoop();
      } else if (active.size > 0) {
        lastTs = nowFn();
        ensureRunning();
      }
    }

    function destroy() {
      stopLoop();
      active.forEach(function (st) {
        st.pressSpring.x = 0;
        st.pressSpring.v = 0;
        st.mode = "idle";
        applySurfaceVisuals(st);
      });
      active.clear();
      surfaces.clear();
    }

    return {
      onPointerDown: onPointerDown,
      onPointerMove: onPointerMove,
      onPointerRelease: onPointerRelease,
      morphSelectionFLIP: morphSelectionFLIP,
      animateModalFromTrigger: animateModalFromTrigger,
      setPaused: setPaused,
      destroy: destroy,
      getActiveCount: function () { return active.size; },
      isRunning: function () { return rafId !== null; },
      getQuality: function () { return quality; },
      getSurfaceState: getSurfaceState,
      stepSpring: stepSpring
    };
  }

  // Auto-mount in browser DOM (index.html Hub)
  if (typeof document !== "undefined" && typeof window !== "undefined") {
    const engine = createMoltenMotionEngine();
    window.MoltenMotionEngine = engine;

    let trackedEl = null;
    document.addEventListener("pointerdown", function (e) {
      const target = e.target && e.target.closest ? e.target.closest(INTERACTIVE_SELECTOR) : null;
      if (target) {
        trackedEl = target;
        engine.onPointerDown(target, e);
      }
    }, { passive: true });

    document.addEventListener("pointermove", function (e) {
      if (trackedEl) engine.onPointerMove(trackedEl, e);
    }, { passive: true });

    function releaseTracked() {
      if (trackedEl) {
        const el = trackedEl;
        trackedEl = null;
        engine.onPointerRelease(el);
      }
    }
    document.addEventListener("pointerup", releaseTracked, { passive: true });
    document.addEventListener("pointercancel", releaseTracked, { passive: true });
    window.addEventListener("lostpointercapture", releaseTracked, { passive: true });
    window.addEventListener("blur", releaseTracked);

    // M5: FLIP morph on navigation / template tab / doc tab clicks
    document.addEventListener("click", function (e) {
      const btn = e.target && e.target.closest ? e.target.closest(".ob-nav-item, .ob-template-tab, .ob-doc-tab-pill") : null;
      if (!btn || !btn.parentElement) return;
      const cls = btn.classList.contains("ob-nav-item") ? ".ob-nav-item.active"
        : btn.classList.contains("ob-template-tab") ? ".ob-template-tab.active"
        : ".ob-doc-tab-pill.active";
      const prev = btn.parentElement.querySelector(cls);
      if (prev && prev !== btn) {
        requestAnimationFrame(function () { engine.morphSelectionFLIP(prev, btn); });
      }
    }, { capture: true, passive: true });

    // M6: Observe modal backdrops becoming visible and expand from trigger
    const observer = new MutationObserver(function (mutations) {
      for (let i = 0; i < mutations.length; i++) {
        const m = mutations[i];
        const el = m.target;
        if (!el || !el.classList) continue;
        if ((el.classList.contains("ob-modal-backdrop") || el.id === "ob-tag-popover-backdrop") && !el.classList.contains("hidden")) {
          const box = el.querySelector(".ob-modal, .ob-tag-popover") || el.firstElementChild;
          if (box) engine.animateModalFromTrigger(box);
        }
      }
    });
    if (document.body) {
      observer.observe(document.body, { attributes: true, subtree: true, attributeFilter: ["class"] });
    } else {
      document.addEventListener("DOMContentLoaded", function () {
        observer.observe(document.body, { attributes: true, subtree: true, attributeFilter: ["class"] });
      });
    }

    document.addEventListener("visibilitychange", function () {
      const hidden = document.visibilityState === "hidden";
      engine.setPaused(hidden);
      if (document.body) document.body.classList.toggle("ms-page-hidden", hidden);
    });
  }

  if (typeof module !== "undefined" && module.exports) {
    module.exports = { createMoltenMotionEngine: createMoltenMotionEngine, stepSpring: stepSpring };
  }
})(typeof window !== "undefined" ? window : globalThis);
