#!/usr/bin/env node
"use strict";

const assert = require("assert");
const fs = require("fs");
const path = require("path");
const { createMoltenMotionEngine, stepSpring } = require("../molten-motion.js");

const results = [];
function run(name, fn) {
  fn();
  results.push({ test: name, status: "PASS" });
}

function makeMockEl() {
  const props = {};
  return {
    style: {
      transform: "",
      willChange: "",
      setProperty(k, v) { props[k] = v; },
      removeProperty(k) { delete props[k]; },
      _props: props
    },
    classList: {
      set: new Set(),
      add(c) { this.set.add(c); },
      remove(c) { this.set.delete(c); },
      contains(c) { return this.set.has(c); }
    },
    matches() { return true; },
    getBoundingClientRect() { return { left: 10, top: 20, width: 120, height: 44 }; }
  };
}

run("1_spring_stability_with_large_dt_clamp", () => {
  const sp = { x: 1, v: 0, stiffness: 320, damping: 24, mass: 1 };
  // Simulate huge 5-second tab-switch interruption
  stepSpring(sp, 0, 5.0);
  assert(Number.isFinite(sp.x) && Math.abs(sp.x) < 2, "Spring exploded on large dt");
  let settled = false;
  for (let i = 0; i < 120; i++) {
    settled = stepSpring(sp, 0, 0.016);
    if (settled) break;
  }
  assert(settled && sp.x === 0 && sp.v === 0, "Spring did not settle cleanly to 0");
});

run("2_scheduler_starts_on_press_and_auto_stops_on_settle", () => {
  let scheduledCb = null;
  let ts = 0;
  const eng = createMoltenMotionEngine({
    now: () => ts,
    requestAnimationFrame: (cb) => { scheduledCb = cb; return 1; },
    cancelAnimationFrame: () => { scheduledCb = null; }
  });
  const el = makeMockEl();
  assert.strictEqual(eng.isRunning(), false, "Scheduler must be idle before interaction");
  eng.onPointerDown(el, { pointerId: 1, clientX: 50, clientY: 35 });
  assert.strictEqual(eng.isRunning(), true, "Scheduler should start on pointerdown");
  assert.strictEqual(eng.getActiveCount(), 1);

  eng.onPointerRelease(el);
  for (let i = 0; i < 150 && scheduledCb; i++) {
    ts += 16.67;
    const cb = scheduledCb;
    scheduledCb = null;
    cb(ts);
  }
  assert.strictEqual(eng.getActiveCount(), 0, "Active set must empty when spring settles");
  assert.strictEqual(eng.isRunning(), false, "Scheduler must stop scheduling frames when settled");
});

run("3_pointer_tracking_and_cancellation_recovery", () => {
  let ts = 0;
  const eng = createMoltenMotionEngine({
    now: () => ts,
    requestAnimationFrame: () => 1,
    cancelAnimationFrame: () => {}
  });
  const el = makeMockEl();
  eng.onPointerDown(el, { pointerId: 7, clientX: 20, clientY: 30 });
  ts += 16;
  eng.onPointerMove(el, { pointerId: 7, clientX: 110, clientY: 50 });
  const st = eng.getSurfaceState(el);
  assert.strictEqual(st.mode, "dragged");
  assert(st.px > 0.7, "Local pointer X did not track finger");
  eng.onPointerRelease(el);
  assert.strictEqual(st.mode, "settling");
  assert.strictEqual(st.pointerId, null);
});

run("4_visibility_pause_and_resume", () => {
  let rafCount = 0;
  let cancelled = false;
  const eng = createMoltenMotionEngine({
    now: () => 100,
    requestAnimationFrame: () => { rafCount++; return 42; },
    cancelAnimationFrame: () => { cancelled = true; }
  });
  const el = makeMockEl();
  eng.onPointerDown(el, { pointerId: 1, clientX: 40, clientY: 40 });
  eng.setPaused(true);
  assert.strictEqual(cancelled, true, "Must cancel rAF on hidden");
  assert.strictEqual(eng.isRunning(), false);
  eng.setPaused(false);
  assert.strictEqual(eng.isRunning(), true, "Must resume rAF when active springs remain");
  eng.destroy();
  assert.strictEqual(eng.getActiveCount(), 0);
});

run("5_static_wiring_and_webgl_context_restoration", () => {
  const root = path.resolve(__dirname, "..");
  const idx = fs.readFileSync(path.join(root, "index.html"), "utf8");
  assert(idx.includes("molten-motion.js"), "index.html must load molten-motion.js");
  assert(idx.includes("ms-idle-glint"), "index.html must include subtle M1 idle glint keyframes");
  assert(idx.includes("--ms-px"), "index.html must include M7 pointer-tracked specular CSS");
  for (const f of ["docbreak-engine.html", "deckcraft-engine.html", "gridcraft-engine.html"]) {
    const html = fs.readFileSync(path.join(root, f), "utf8");
    assert(html.includes("webglcontextlost"), `${f} missing webglcontextlost handler`);
    assert(html.includes("webglcontextrestored"), `${f} missing webglcontextrestored handler`);
  }
});

console.log(JSON.stringify({
  suite: "MS_MOTION_001_Tests",
  allPassed: true,
  results
}, null, 2));
