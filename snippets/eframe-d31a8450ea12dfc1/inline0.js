export function egui_text_agent_session() {
  return { active: true, wantsKeyboard: false };
}
export function egui_text_agent_activate(session, active) {
  session.active = true;
  session.wantsKeyboard = !!active;
  if (active && typeof window !== "undefined" && typeof window.__obOnEguiWantsKeyboard === "function") {
    try {
      window.__obOnEguiWantsKeyboard();
    } catch (_) {}
  }
}
export function egui_text_agent_listener(session, callback) {
  return event => {
    callback(event);
  };
}