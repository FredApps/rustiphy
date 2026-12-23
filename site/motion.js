// Moves the scenes of style.css where CSS scroll timelines are missing.
// It only reads the layout and writes --p, the progress of each scene.
(() => {
  if (CSS.supports('animation-timeline', 'view()')) return;
  const hero = document.querySelector('.hero');
  const parts = [...document.querySelectorAll('.scene, .fade')];
  const clamp = (n) => Math.min(1, Math.max(0, n)).toFixed(4);
  let width, end, ranges, queued;

  // Heights are kept until the width changes: the address bar of a phone must not move the scenes.
  const measure = () => {
    if (width === innerWidth) return;
    width = innerWidth;
    const vh = innerHeight / 100;
    end = Math.min(90 + 52 * vh, 600);
    ranges = parts.map((el) => {
      const style = getComputedStyle(el);
      const a = +style.getPropertyValue('--a');
      const b = +style.getPropertyValue('--b');
      return el.matches('.fade') ? [a, a - b] : [(100 - a) * vh, (b - a) * vh];
    });
  };
  const draw = () => {
    queued = 0;
    const tops = parts.map((el) => el.getBoundingClientRect().top);
    hero.style.setProperty('--p', clamp(scrollY / end));
    parts.forEach((el, i) => el.style.setProperty('--p', clamp((ranges[i][0] - tops[i]) / ranges[i][1])));
  };
  const queue = () => { queued = queued || requestAnimationFrame(draw); };

  measure();
  draw();
  addEventListener('scroll', queue, { passive: true });
  addEventListener('resize', () => { measure(); queue(); });
})();
