// The two controls of the page, and its scroll scenes where CSS has no scroll timelines.
// Nothing here makes a request or stores anything.
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

// Hosted limits: tabs with roving focus. style.css lights the blocks from data-plan.
{
  const panel = document.querySelector('.capacity');
  const blocks = panel.querySelector('.blocks');
  const tabs = [...panel.querySelectorAll('[role="tab"]')];
  const show = (tab) => {
    panel.dataset.plan = tab.dataset.plan;
    blocks.classList.remove('dark');
    for (const t of tabs) {
      const on = t === tab;
      t.setAttribute('aria-selected', on);
      t.tabIndex = on ? 0 : -1;
      document.getElementById(t.getAttribute('aria-controls')).hidden = !on;
    }
  };
  tabs.forEach((tab, i) => {
    tab.addEventListener('click', () => show(tab));
    tab.addEventListener('keydown', (e) => {
      const last = tabs.length - 1;
      const to = {
        ArrowRight: i === last ? 0 : i + 1,
        ArrowLeft: i === 0 ? last : i - 1,
        Home: 0,
        End: last,
      }[e.key];
      if (to === undefined) return;
      e.preventDefault();
      show(tabs[to]);
      tabs[to].focus();
    });
  });

  // The blocks light up when they come into view.
  if (!still && 'IntersectionObserver' in window) {
    blocks.classList.add('dark');
    new IntersectionObserver(([entry], seen) => {
      if (!entry.isIntersecting) return;
      blocks.classList.remove('dark');
      seen.disconnect();
    }, { threshold: 0.4 }).observe(blocks);
  }
}

// Copy the commands. The prompt signs are drawn by CSS, so they are not part of the text.
{
  const button = document.querySelector('.copy');
  const status = document.querySelector('.spoken');
  const code = document.querySelector('.shell code');
  let timer;
  const say = (label, spoken) => {
    button.textContent = label;
    button.classList.toggle('done', label !== 'Copy');
    status.textContent = spoken;
  };
  button.hidden = false;
  button.addEventListener('click', async () => {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(code.textContent);
      say('Copied', 'Commands copied');
    } catch {
      // No clipboard access: leave the text selected for a manual copy.
      getSelection().selectAllChildren(code);
      say('Selected', 'Commands selected, copy them with your keyboard');
    }
    timer = setTimeout(say, 2000, 'Copy', '');
  });
}

// Scroll scenes: reads the layout and writes --p, the progress of each scene.
if (!still && !CSS.supports('animation-timeline', 'view()')) {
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
}
