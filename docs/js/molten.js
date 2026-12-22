const root = document.documentElement;
addEventListener('pointermove', (e) => {
  const g = e.target.closest?.('.glass, .tech-card, .hero-card');
  if (!g) return;
  const r = g.getBoundingClientRect();
  g.style.setProperty('--x', `${e.clientX - r.left}px`);
  g.style.setProperty('--y', `${e.clientY - r.top}px`);
}, { passive: true });

const stage = root.querySelector('.stage');
const buttons = stage.querySelectorAll('button[data-tier]');
buttons.forEach((b) => b.addEventListener('click', () => {
  stage.dataset.tier = b.dataset.tier;
  buttons.forEach((o) => o.setAttribute('aria-pressed', String(o === b)));
  stage.querySelector('#tierText').textContent = b.dataset.text;
}));
