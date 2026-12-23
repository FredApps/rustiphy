// The controls of the page, and its scroll scenes where CSS has no scroll timelines.
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
// Escape closes whatever is pinned.
const onEscape = (close) => addEventListener('keydown', (e) => { if (e.key === 'Escape') close(); });
// Our own server asks GitHub.
fetch('/stars.json').then((r) => r.json()).then(({ stargazers_count: n }) => {
  if (n) document.querySelector('.stars').textContent = n + (n > 1 ? ' stars' : ' star');
}, () => {});
// For buttons that are drawings or text.
const onPress = (el, run) => {
  el.addEventListener('click', run);
  el.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    e.preventDefault();
    run();
  });
};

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

  // Pointing at a block names its plans. The first block is drawn last.
  const cells = [...blocks.querySelectorAll('g[class]')];
  const notes = [...panel.querySelectorAll('figcaption p')].map((p) => p.lastChild);
  const usual = notes.map((note) => note.data);
  const tell = (text) => notes.forEach((note, i) => { note.data = text || usual[i]; });
  blocks.addEventListener('pointerover', (e) => {
    const n = 30 - cells.indexOf(e.target.closest('g[class]'));
    if (e.pointerType === 'touch') return;
    tell(n < 31 && ` Block ${n} / 30: ${n > 10 ? 'team only' : `included in ${n > 1 ? '' : 'free, '}pro and team`}`);
  });
  blocks.addEventListener('pointerleave', () => tell());

  // The blocks light up on arrival.
  if (!still) {
    blocks.classList.add('dark');
    new IntersectionObserver(([entry], seen) => {
      if (!entry.isIntersecting) return;
      blocks.classList.remove('dark');
      seen.disconnect();
    }, { threshold: 0.4 }).observe(blocks);
  }
}

// Call graph: pointer or focus lights the path of a box, a click opens the inspector.
{
  const graph = document.querySelector('.drawing');
  const seed = graph.querySelector('.seed');
  const boxes = [...graph.querySelectorAll('li button')];
  const paths = [...graph.querySelectorAll('.across path')];
  const lanes = [...graph.querySelectorAll('.down path')];
  const probe = graph.querySelector('.probe');
  const fields = [...probe.firstElementChild.children];
  const hint = fields.map((el) => el.textContent);
  const all = [seed, ...boxes];
  let pinned;

  const light = (box = graph.querySelector('[data-sig]:focus-visible') || pinned) => {
    const at = boxes.indexOf(box);
    // On a phone, each column shares a path.
    const lane = at < 4 ? at % 2 : 2 + at % 2;
    const mark = (el, on) => el.classList.toggle('on', on || box === seed);
    graph.classList.toggle('lit', !!box);
    for (const set of [boxes, paths]) set.forEach((el, i) => mark(el, i === at));
    lanes.forEach((el, i) => mark(el, i === lane));
  };
  const pin = (box) => {
    const role = box === seed ? 'Target' : boxes.indexOf(box) < 4 ? 'Caller' : 'Callee';
    pinned = box;
    graph.dataset.pin = box ? role : '';
    const text = box ? [box.firstChild.textContent, `${role} \u00b7 ${box.lastChild.textContent}`, box.dataset.sig] : hint;
    fields.forEach((el, i) => { el.textContent = text[i]; });
    all.forEach((el) => el.setAttribute('aria-pressed', el === box));
    light();
  };

  for (const el of all) {
    el.addEventListener('click', () => pin(el === pinned ? undefined : el));
    el.addEventListener('pointerenter', (e) => e.pointerType !== 'touch' && light(el));
    el.addEventListener('pointerleave', () => light());
  }
  graph.addEventListener('focusin', () => light());
  graph.addEventListener('focusout', () => light());
  const reset = () => {
    pinned.focus({ preventScroll: true });
    pin();
  };
  probe.lastElementChild.addEventListener('click', reset);
  onEscape(() => pinned && (graph.contains(document.activeElement) ? reset() : pin()));
  // A tap outside resets. A scroll never sends pointerup.
  document.addEventListener('pointerup', (e) => { if (pinned && !e.target.closest('.probe, [data-sig]')) pin(); });
}

// Stack of files: a click pins a layer and reads its label.
{
  const layers = [...document.querySelectorAll('.iso .hit')];
  const pick = document.querySelector('.pick');
  const [name, fact] = pick.firstElementChild.children;
  const [, next, reset] = pick.children;
  let at = -1;
  const pin = (i) => {
    at = i;
    layers.forEach((el, n) => el.setAttribute('aria-pressed', n === i));
    const [file, size] = i < 0 ? ['', ''] : layers[i].getAttribute('aria-label').split(', ');
    const times = parseInt(size.replace(',', '')) / 504;
    name.textContent = file;
    fact.textContent = size && `${size}, ${times === 1 ? '1.8% of the 6 whole files' : `~${times.toFixed(1)}x larger than the enqueue slice`}`;
  };
  const close = () => {
    if (at < 0) return;
    if (pick.contains(document.activeElement)) layers[at].focus({ preventScroll: true });
    pin(-1);
  };
  layers.forEach((el, i) => onPress(el, () => pin(i === at ? -1 : i)));
  // Some layers are thinner than a finger.
  next.addEventListener('click', () => pin((at + 1) % layers.length));
  reset.addEventListener('click', close);
  onEscape(close);
}

// Benchmark cards: one proof open at a time.
{
  const cards = [...document.querySelectorAll('.repo button')];
  const open = (card) => cards.forEach((el) => {
    el.setAttribute('aria-expanded', el === card && el.getAttribute('aria-expanded') === 'false');
  });
  cards.forEach((el) => el.addEventListener('click', () => open(el)));
  onEscape(open);
}

// FAQ: style.css animates the row of the answer. A closing answer stays open until its row is flat.
for (const box of document.querySelectorAll('details')) {
  const [head, answer] = box.children;
  head.addEventListener('click', (e) => {
    e.preventDefault();
    const shut = box.open && !box.classList.contains('shut');
    if (!box.open) {
      box.classList.add('shut');
      box.open = true;
      // Start from the flat row, not from a transition towards it.
      box.getAnimations({ subtree: true }).forEach((a) => a.finish());
    }
    box.classList.toggle('shut', shut);
    // Another click cancels the animation, and this promise.
    Promise.all(answer.getAnimations().map((a) => a.finished)).then(() => {
      if (!box.classList.contains('shut')) return;
      box.open = false;
      box.classList.remove('shut');
    }, () => {});
  });
}

// Copy all the commands, or one. Prompts and roles are drawn by CSS, never copied.
{
  const button = document.querySelector('.copy');
  const status = document.querySelector('.spoken');
  const code = document.querySelector('.shell code');
  let timer;
  let clear = () => {};
  const copy = async (el, what, show) => {
    let word = 'copied';
    try {
      await navigator.clipboard.writeText(el.textContent);
    } catch {
      // No clipboard access: leave the text selected for a manual copy.
      getSelection().selectAllChildren(el);
      word = 'selected';
    }
    clearTimeout(timer);
    clear();
    clear = () => { show(''); status.textContent = ''; };
    show(word);
    status.textContent = word === 'copied' ? `${what} copied` : `${what} selected, copy with your keyboard`;
    timer = setTimeout(clear, 1600);
  };
  button.hidden = false;
  button.addEventListener('click', () => copy(code, 'Commands', (word) => {
    button.textContent = word ? word[0].toUpperCase() + word.slice(1) : 'Copy';
    button.classList.toggle('done', word);
  }));
  for (const line of code.children) {
    line.role = 'button';
    line.tabIndex = 0;
    line.title = 'Copy this command';
    onPress(line, (e) => {
      // The end of a manual selection is not a click.
      if (e && !getSelection().isCollapsed) return;
      copy(line, 'Command', (word) => { word ? line.dataset.done = word : delete line.dataset.done; });
    });
  }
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
      return el.matches('.fade') ? [a, a - b] : [(100 - a) * vh, (b - a) * vh + (+style.getPropertyValue('--k') && el.offsetHeight)];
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
