'use strict';
{
  const $ = (id) => document.getElementById(id);
  const nl = STORY.language === 'nl';
  const say = (en, dutch) => (nl ? dutch : en);
  const clamp = (x, low = 0, high = 1) => Math.min(high, Math.max(low, x));
  const lerp = (a, b, q) => a + (b - a) * q;
  const ramp = (t, from, to) => clamp((t - from) / (to - from));
  const smooth = (q) => q * q * (3 - 2 * q);
  const out = (q) => 1 - (1 - q) ** 3;
  const ease = (t, from, to) => out(ramp(t, from, to));
  const spring = (t) => (t <= 0 ? 0 : 1 - Math.exp(-9 * t) * Math.cos(13 * t));
  const css = (e, style) => Object.assign(e.style, style);
  const plain = (text) => String(text).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const h = (tag, name, parent, html = '') => {
    const e = document.createElement(tag);
    if (name) e.className = name;
    e.innerHTML = html;
    parent?.append(e);
    return e;
  };
  const TICK = '<svg viewBox="0 0 112 112"><path d="M32 58l17 17 32-36" fill="none" stroke="#fff" stroke-width="13" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const CROSS = '<svg viewBox="0 0 112 112"><path d="M36 36l40 40M76 36l-40 40" fill="none" stroke="#fff" stroke-width="13" stroke-linecap="round"/></svg>';
  const HAND = '<svg viewBox="0 0 24 24" width="52" height="52"><path d="M5 2l15 11.500-6.900.800 3.900 7-3.200 1.700-3.800-7.100L5 20.400z" fill="#111" stroke="#fff" stroke-width="1.700" stroke-linejoin="round"/></svg>';
  const GROUND = { cause: 'before', contrast: 'contrast', code: 'code', pattern: 'pattern', close: 'after', answer: 'after' };
  const groundOf = (scene) => (scene.kind === 'take' ? (scene.side === 'before' ? 'before' : scene.good ? 'after' : 'wrong') : GROUND[scene.kind]);
  const painted = (text) =>
    plain(text).replace(/(&#39;.*?&#39;|'[^']*'|`[^`]*`|&quot;.*?&quot;)|\b(const|let|await|async|function|return|if|else|export|import|from|new|try|catch|public|private|protected|static|class|fn|def|func|use|match|null|true|false)\b|\b([A-Za-z_]\w*)(?=\()/g, (all, string, word, call) =>
      string ? `<span class="s">${string}</span>` : word ? `<span class="k">${word}</span>` : `<span class="f">${call}</span>`);
  const ready = [];

  const withFiles = ({ changes, files = {} }) => {
    const found = Object.entries(files);
    return found.length ? JSON.parse(found.reduce((json, [address, data]) => json.replaceAll(address, data), JSON.stringify(changes))) : changes;
  };

  const replayer = (root, replay) => {
    const changes = withFiles(replay);
    const size = changes.find((c) => c.type === 4).data;
    css(root, { width: `${size.width}px`, height: `${size.height}px` });
    const player = new rrweb.Replayer(changes, { root, mouseTail: false, showWarning: false, skipInactive: false, triggerFocus: false, insertStyleRules: ['x-pw-glass { display: none !important }', '*, *::before, *::after { transition: none !important; animation: none !important; text-rendering: geometricPrecision !important }'] });
    player.iframe.style.colorScheme = replay.dark ? 'dark' : 'light';
    let drawn = -1;
    const show = (ms) => {
      const due = changes.filter((change) => change.timestamp <= ms).length;
      if (due === drawn) return;
      const scrolls = changes.slice(due < drawn ? 0 : Math.max(drawn, 0), due).filter((c) => c.type === 3 && c.data.source === 3).slice(-3);
      for (const { timestamp } of scrolls) if (timestamp > 1) player.pause(timestamp - 1);
      drawn = due;
      player.pause(Math.max(1, ms + 1));
      if (player.iframe.contentDocument.readyState === 'loading') player.iframe.contentDocument.close();
    };
    return { player, show, size };
  };

  const together = (nodes, size) => {
    let best = { count: 0 };
    for (const node of nodes) {
      for (let around = node.parentElement; around; around = around.parentElement) {
        const { width, height } = around.getBoundingClientRect();
        const area = width * height;
        if (area > size.width * size.height * 0.4) break;
        const inside = nodes.filter((other) => around.contains(other));
        if (inside.length > best.count || (inside.length === best.count && area < best.area)) best = { count: inside.length, area, inside };
      }
    }
    return best.inside ?? nodes;
  };

  const settled = async ({ player }) => {
    const page = player.iframe.contentDocument;
    await Promise.allSettled([...page.fonts].map((font) => font.load()));
  };

  const changedArea = async ({ player, show, size }, replay, checked) => {
    const since = replay.clicks.at(-1)?.t ?? 0;
    const ids = replay.changes
      .filter((c) => c.type === 3 && c.data.source === 0 && c.timestamp >= since * 1000)
      .flatMap(({ data }) => [...data.texts.map((x) => x.id), ...data.adds.map((x) => x.node.id)]);
    const scrolled = replay.changes.findLast((c) => c.type === 3 && c.data.source === 3)?.timestamp ?? 1;
    show(scrolled - 1);
    await settled({ player });
    show(replay.length * 1000 + 1000);
    await settled({ player });
    const inView = (b) => b.width > 1 && b.height > 1 && b.right > 0 && b.bottom > 0 && b.left < size.width && b.top < size.height;
    const nodes = ids
      .map((id) => player.getMirror().getNode(id))
      .map((node) => (node?.nodeType === 3 ? node.parentElement : node))
      .filter((node) => node?.isConnected && node.nodeType === 1 && !node.closest('x-pw-glass, head') && inView(node.getBoundingClientRect()));
    const said = (text) => (text ?? '').toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
    const wanted = said(checked);
    const named = nodes.map((node) => ({ node, text: said(node.textContent) })).filter(({ text }) => text.length > 1 && wanted.includes(text) && (/\d/.test(text) || text.length * 3 >= wanted.length)).reduce((best, one) => (one.text.length >= (best?.text.length ?? 0) ? one : best), null);
    const boxes = (named ? [named.node] : together(nodes, size))
      .map((node) => node.getBoundingClientRect());
    show(0);
    if (!boxes.length) return null;
    const left = Math.max(0, Math.min(...boxes.map((b) => b.left)));
    const top = Math.max(0, Math.min(...boxes.map((b) => b.top)));
    const width = Math.min(size.width, Math.max(...boxes.map((b) => b.right))) - left;
    const height = Math.min(size.height, Math.max(...boxes.map((b) => b.bottom))) - top;
    return width * height > size.width * size.height * 0.5 ? null : Object.assign([left, top, width, height], { named: Boolean(named) });
  };

  const holds = ([x, y, w, h], [left, top, wide, tall]) => left >= x && top >= y && left + wide <= x + w && top + tall <= y + h;

  const shopWindow = (frame, replay, W, H, good, checked, part) => {
    const film = h('div', 'film', frame);
    const kept = replayer(film, replay);
    const { size, show } = kept;
    let area = null, mark = null, near = 1;
    const rings = replay.clicks.map((click) => ({ click, e: h('div', 'ring', frame) }));
    const hand = h('div', 'hand', frame, HAND);
    const K = Math.min(W / size.width, H / size.height);
    ready.push(changedArea(kept, replay, checked).then(async (found) => {
      area = part ?? found;
      if (area) near = clamp(Math.min((W * (part ? 0.96 : 0.9)) / (area[2] * K), (H * (part ? 0.96 : 0.7)) / (area[3] * K)), 1, part ? 2 : 1.6);
      if (found?.named && (!part || holds(part, found))) {
        mark = h('div', 'mark', film);
        css(mark, { opacity: 0 });
        css(mark, { left: `${found[0] - 5}px`, top: `${found[1] - 5}px`, width: `${found[2] + 10}px`, height: `${found[3] + 10}px`, borderColor: `var(--${good ? 'good' : 'bad'})` });
      }
      await settled(kept);
    }));
    return (t, verdict, close) => {
      show(t * 1000);
      const q = area ? smooth(close) : 0;
      const s = K * lerp(1, near, q);
      const place = (centre, view, whole) => (whole * s <= view ? (view - whole * s) / 2 : clamp(view / 2 - centre * s, view - whole * s, 0));
      const x = place(lerp(size.width / 2, area ? area[0] + area[2] / 2 : 0, q), W, size.width);
      const y = place(lerp(size.height / 2, area ? area[1] + area[3] / 2 : 0, q), H, size.height);
      film.style.transform = `translate(${x}px, ${y}px) scale(${s})`;
      let spot = [size.width * 0.6, size.height * 0.95];
      let press = 0;
      for (const { click, e } of rings) {
        const m = smooth(ramp(t, click.t - 0.45, click.t - 0.05));
        spot = [lerp(spot[0], click.x, m), lerp(spot[1], click.y, m)];
        const r = ramp(t, click.t, click.t + 0.5);
        if (t >= click.t) press = Math.max(press, 1 - ramp(t, click.t, click.t + 0.16));
        css(e, { opacity: t >= click.t && r < 1 ? 1 - r : 0, transform: `translate(${click.x * s + x}px, ${click.y * s + y}px) scale(${0.25 + out(r)})` });
      }
      css(hand, { transform: `translate(${spot[0] * s + x - 10}px, ${spot[1] * s + y - 5}px) scale(${1 - 0.2 * press})`, opacity: rings.length ? ramp(t, rings[0].click.t - 0.5, rings[0].click.t - 0.3) : 0 });
      if (mark) css(mark, { opacity: clamp(verdict * 2), transform: `scale(${lerp(1.1, 1, verdict)})` });
    };
  };

  const heading = (root, scene) => {
    const bar = h('div', 'bar', root);
    const parts = STORY.scenes.map((s) => { const i = h('i', '', bar); i.style.flex = s.seconds; return h('b', '', i); });
    const top = h('div', 'top', root);
    h('div', 'chip', top, plain(scene.chip));
    const says = h('div', 'says', top);
    const lines = scene.lines.map(({ at, text }) => { const box = h('div', 'say', says); return { at, box, inner: h('div', '', box, plain(text)) }; });
    let fitted = false;
    const index = STORY.scenes.indexOf(scene);
    return (t) => {
      if (!fitted) {
        for (const { box, inner } of lines) { let size = 54; while ((inner.scrollHeight > 114 || inner.scrollWidth > box.clientWidth) && size > 30) box.style.fontSize = `${--size}px`; }
        fitted = true;
      }
      parts.forEach((part, i) => { part.style.width = `${i < index ? 100 : i > index ? 0 : 100 * clamp(t / scene.seconds)}%`; });
      const now = lines.findLastIndex(({ at }) => t >= at - 0.001);
      lines.forEach(({ at, box }, i) => css(box, { visibility: i === now ? '' : 'hidden', opacity: ramp(t, at - 0.05, at + 0.18), transform: `translateY(${(1 - ease(t, at, at + 0.3)) * 16}px)` }));
    };
  };

  const callsOf = (replay) => {
    const first = replay.clicks[0]?.t ?? Infinity;
    return replay.calls.map((call, i) => ({ call, i })).filter(({ call }) => call.t >= first - 0.05 || !call.label.startsWith('GET '));
  };

  const railOf = (root, scene, replay) => {
    const e = h('div', 'rail', root);
    h('div', 'kicker', e, plain(STORY.ticket ? `Ticket ${STORY.ticket}` : say('The change', 'De wijziging')));
    h('div', 'ticket', e, plain(STORY.title));
    h('div', 'kicker', e, say('Done when', 'Klaar als'));
    const list = h('ol', '', e);
    const rows = STORY.criteria.map(({ text, result }, i) => {
      const li = h('li', '', list);
      li.dataset.point = i;
      const mark = h('i', '', li, result === 'not_shown' ? CROSS : TICK);
      h('span', '', li, plain(text));
      return { li, mark, wrong: result === 'not_shown' };
    });
    if (scene.was) h('div', 'was', e, `<b>${say('Before', 'Eerst')}</b>${plain(scene.was)}`);
    const room = scene.was ? 2 : 3;
    const calls = callsOf(replay);
    if (calls.length) h('div', 'kicker', e, say('What is sent', 'Wat er verstuurd wordt'));
    const cards = calls.map(({ call, i }, n) => {
      const card = h('div', 'call', e, `<b>${plain(call.label.length > 25 ? `${call.label.slice(0, 24)}…` : call.label)}</b>`);
      card.dataset.call = i;
      card.hidden = n < calls.length - room;
      for (const [, value] of call.headers) h('em', '', card, plain(value.slice(0, 4)));
      const answer = h('p', call.lost ? 'lost' : '', card, call.lost ? say('answer lost', 'antwoord kwijt') : `<code>${call.status ?? ''}</code>${plain(short(call.body))}`);
      return { card, answer, call };
    });
    return (t, verdict) => {
      rows.forEach(({ li, mark, wrong }, i) => {
        const mine = i === scene.criterion && scene.side !== 'before';
        const q = scene.done.includes(i) ? 1 : mine ? verdict : 0;
        mark.firstChild.style.transform = `scale(${q})`;
        li.className = `${i === scene.criterion ? 'now' : ''} ${q > 0 ? 'ok' : ''} ${wrong ? 'no' : ''}`;
      });
      for (const { card, answer, call } of cards) {
        const q = ease(t, call.t, call.t + 0.3);
        css(card, { opacity: q, transform: `translateX(${(1 - q) * 50}px)` });
        css(answer, { opacity: call.end == null ? 0 : ramp(t, call.end, call.end + 0.2) });
      }
    };
  };
  const short = (body) => { const line = body.replace(/\s+/g, ' ').trim(); return line.length > 26 ? `${line.slice(0, 25)}…` : line; };

  const toReplay = (scene, t) => {
    const p = scene.pieces.findLast((piece) => t >= piece.at) ?? scene.pieces[0];
    return lerp(p.from, p.to, clamp((t - p.at) / Math.max(p.play, 0.001)));
  };
  const toScene = (scene, t) => {
    const p = scene.pieces.findLast((piece) => t >= piece.from) ?? scene.pieces[0];
    return p.at + p.play * clamp((t - p.from) / Math.max(p.to - p.from, 0.001));
  };

  const draws = {
    take(root, scene) {
      const replay = REPLAYS[scene.replay];
      const rail = railOf(root, scene, replay);
      const paint = shopWindow(h('div', 'window', root), replay, 1248, 702, scene.good, scene.checks, scene.part);
      const near = scene.part && scene.pieces.length > 1 ? scene.pieces[1].at : scene.verdict - 0.8;
      const seen = h('div', 'seen', root, scene.good ? TICK : CROSS);
      if (!scene.good) seen.style.background = 'var(--bad)';
      const chips = scene.pieces.filter((p) => p.faster).map((p) => ({ p, e: h('div', 'faster', root, plain(p.faster)) }));
      return (t) => {
        const verdict = spring(t - scene.verdict);
        const at = toReplay(scene, t);
        paint(at, clamp(verdict), ramp(t, near, near + 0.7));
        rail(at, verdict);
        css(seen, { opacity: verdict > 0 ? 1 : 0, transform: `scale(${verdict}) rotate(${(1 - verdict) * -40}deg)` });
        for (const { p, e } of chips) e.style.opacity = t >= p.at && t < p.at + Math.max(p.play, 1) ? 1 : 0;
      };
    },
    contrast(root, scene) {
      const pair = h('div', 'pair', root);
      const [left, top, width] = scene.part;
      const s = 830 / width;
      const sides = [['old', say('Before', 'Eerst'), scene.was, scene.before], ['new', say('Now', 'Nu'), scene.now, scene.after]].map(([name, chip, text, picture]) => {
        const e = h('section', name, pair, `<h3><b>${chip}</b><span>${plain(text)}</span></h3>`);
        const image = h('img', '', h('div', 'part', e));
        image.src = PICTURES[picture];
        image.alt = '';
        css(image, { transform: `translate(${-left * s}px, ${-top * s}px) scale(${s})` });
        ready.push(image.decode());
        return e;
      });
      return (t) => sides.forEach((e, i) => { const q = ease(t, 0.1 + i, 0.5 + i); css(e, { opacity: q, transform: `translateY(${(1 - q) * 30}px)` }); });
    },
    cause(root, scene) {
      const X = { left: 250, right: 1000, answer: 1120 };
      const step = Math.min(230, 560 / scene.rows.length);
      const sides = [[say('Browser', 'Browser'), X.left], ['Server', X.right]].map(([name, x]) => {
        const box = h('div', 'party', root, name);
        const line = h('div', 'life', root);
        css(box, { left: `${x - 150}px` });
        css(line, { left: `${x - 3}px`, height: `${60 + scene.rows.length * step}px` });
        return { box, line };
      });
      const rows = scene.rows.map((row, i) => {
        const y = 350 + i * step;
        const label = h('div', 'sent', root, `${plain(row.label)}${row.header ? `<em>+ ${plain(row.header)}</em>` : ''}`);
        const arrow = h('div', 'arrow', root);
        css(label, { left: `${X.left + 30}px`, top: `${y + 26}px`, width: `${X.right - X.left - 60}px` });
        css(arrow, { left: `${X.left}px`, top: `${y + 86}px` });
        const answers = [[row.before, 'Before', 'Eerst', 'var(--bad)', '#1B0D0B'], [row.after, 'Now', 'Nu', 'var(--good)', '#04200F']].map(([text, en, dutch, background, color], n) => {
          const e = h('div', 'reply', root, `<small>${say(en, dutch)}</small>${plain(text || '=')}`);
          css(e, { left: `${X.answer + n * 370}px`, top: `${y + 38}px`, width: '350px', overflow: 'hidden', textOverflow: 'ellipsis', background, color });
          return e;
        });
        return { label, arrow, answers };
      });
      return (t) => {
        sides.forEach(({ box, line }, i) => { const q = ease(t, 0.1 + i * 0.1, 0.6 + i * 0.1); css(box, { opacity: q }); css(line, { transform: `scaleY(${q})` }); });
        rows.forEach(({ label, arrow, answers }, i) => {
          const from = 0.6 + i * 0.6;
          css(label, { opacity: ramp(t, from, from + 0.3) });
          css(arrow, { width: `${smooth(ramp(t, from, from + 0.5)) * (X.right - X.left)}px`, opacity: t > from ? 1 : 0 });
          answers.forEach((e, n) => { const s = spring(t - from - 0.6 - n * 0.7); css(e, { opacity: s > 0 ? 1 : 0, transform: `scale(${s})` }); });
        });
      };
    },
    code(root, scene) {
      const pane = h('div', 'pane', root);
      const name = scene.file.split('/').at(-1);
      h('h3', '', pane, `<b>${plain(name)}</b>${plain(scene.file)}`);
      const least = Math.min(...scene.rows.filter((r) => r.trim().length > 1).map((r) => r.slice(1).search(/\S|$/)));
      const rows = scene.rows.map((line) => {
        const row = h('div', `row ${line[0] === '+' ? 'plus' : line[0] === '-' ? 'minus' : ''}`, pane);
        h('u', '', row, line[0] === ' ' ? '' : plain(line[0] ?? ''));
        h('div', '', row, painted(line.slice(1 + least)) || '&nbsp;');
        return row;
      });
      const side = h('div', 'notes', root);
      const notes = scene.notes.map(({ row, text }, i) => {
        const badge = h('s', '', rows[row], String(i + 1));
        const note = h('div', 'note', side, `<s>${i + 1}</s><span>${plain(text)}</span>`);
        note.dataset.note = i;
        return { row: rows[row], badge, note, at: 0.9 + (i * Math.max(0.9, scene.seconds - 2)) / scene.notes.length };
      });
      if (!notes.length) pane.style.width = '1728px';
      let fitted = false;
      return (t) => {
        if (!fitted) { fitted = true; const s = Math.min(1, 780 / pane.offsetHeight); css(pane, { transformOrigin: '0 0', zoom: s }); if (s < 1) css(pane, { left: `${96 / s}px`, top: `${212 / s}px` }); }
        css(pane, { opacity: ease(t, 0.05, 0.5) });
        for (const { row, badge, note, at } of notes) {
          const s = spring(t - at);
          css(badge, { transform: `scale(${s})` });
          css(note, { opacity: clamp(s * 2), transform: `translateX(${(1 - s) * 40}px)` });
          row.style.boxShadow = `inset 0 0 0 100px color-mix(in srgb, #FFD443 ${12 * ease(t, at, at + 0.3)}%, transparent)`;
        }
      };
    },
    answer(root, scene) {
      const two = h('div', 'two', root);
      const sides = [['old', say('Before', 'Eerst'), scene.before], ['new', say('Now', 'Nu'), scene.after]].map(([name, title, lines]) => {
        const e = h('section', name, two, `<h3>${title}</h3>`);
        for (const { text, differs } of lines.length ? lines : [{ text: '–', differs: false }]) h('p', differs ? 'differs' : '', e, plain(text));
        return e;
      });
      return (t) => sides.forEach((e, i) => css(e, { opacity: ease(t, 0.1 + i * 0.6, 0.5 + i * 0.6), transform: `translateY(${(1 - ease(t, 0.1 + i * 0.6, 0.6 + i * 0.6)) * 30}px)` }));
    },
    pattern(root, scene) {
      const name = h('div', 'name', root, plain(scene.name));
      const means = h('div', 'means', root, plain(scene.means));
      const meet = h('div', 'meet', root, `<b>${say('You meet it in', 'Je ziet het bij')}</b>`);
      const places = scene.meet.map((place) => h('span', '', meet, plain(place)));
      const care = h('div', 'care', root, `<b>${say('Mind', 'Let op')}</b><span>${plain(scene.care)}</span>`);
      const learn = h('div', 'learn', root, `<span>${say('Read more', 'Meer lezen')}</span><a href="${plain(scene.link)}" target="_blank" rel="noopener">${plain(scene.read)}</a>`);
      const [, second, third] = scene.lines.map(({ at }) => at);
      return (t) => {
        css(name, { opacity: ease(t, 0.1, 0.5), transform: `translateY(${(1 - ease(t, 0.1, 0.6)) * 50}px)` });
        css(means, { opacity: ease(t, second, second + 0.4) });
        css(meet, { opacity: ease(t, second + 0.8, second + 1.1) });
        places.forEach((e, i) => { e.style.transform = `scale(${spring(t - second - 1 - i * 0.2)})`; });
        css(care, { opacity: ease(t, third, third + 0.4) });
        css(learn, { opacity: ease(t, third + 0.8, third + 1.2) });
      };
    },
    close(root, scene) {
      const e = h('div', 'end', root);
      h('h1', '', e, plain(scene.title));
      const list = h('ul', '', e);
      const rows = STORY.criteria.map(({ text, result }) => {
        const li = h('li', result === 'not_shown' ? 'no' : result === 'shown' ? '' : 'open', list);
        const mark = h('i', '', li, result === 'not_shown' ? CROSS : result === 'shown' ? TICK : '');
        h('span', '', li, plain(result === 'not_tried' ? `${text} (${say('no test yet', 'nog geen test')})` : text));
        return { li, mark };
      });
      for (const text of scene.more) h('p', '', e, plain(text));
      if (scene.preview) h('p', '', e, `${say('Try it yourself', 'Zelf proberen')}<code>${plain(scene.preview)}</code>`);
      return (t) => rows.forEach(({ li, mark }, i) => { const from = 0.4 + i * 0.25; css(li, { opacity: ease(t, from - 0.1, from + 0.2) }); mark.style.transform = `scale(${spring(t - from)})`; });
    },
  };

  const scenes = STORY.scenes.map((scene) => {
    const root = h('section', `scene g-${groundOf(scene)}`, $('stage'));
    const head = heading(root, scene);
    const draw = draws[scene.kind](root, scene);
    root.style.visibility = 'hidden';
    return { scene, root, paint: (t) => { head(t); draw(t); } };
  });
  const END = STORY.seconds;
  let shown = -1;
  const indexAt = (t) => Math.max(0, scenes.findLastIndex(({ scene }) => t >= scene.start - 0.0005));
  window.seek = (t) => {
    const i = indexAt(t);
    if (i !== shown) scenes.forEach(({ root }, n) => { root.style.visibility = n === i ? 'visible' : 'hidden'; });
    shown = i;
    scenes[i].paint(clamp(t - scenes[i].scene.start, 0, scenes[i].scene.seconds));
  };
  window.ready = Promise.all([...ready, ...['800 54px Bricolage', '650 40px Bricolage', '500 27px "JetBrains Mono"', '700 27px "JetBrains Mono"'].map((f) => document.fonts.load(f))]).then(() => { window.seek(0); return END; });

  if (location.hash === '#film-frames') document.documentElement.classList.add('film');
  else operate();

  function operate() {
    const clock = (t) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, '0')}`;
    const names = { play: say('Play', 'Afspelen'), back: say('Previous step', 'Vorige stap'), next: say('Next step', 'Volgende stap'), seek: say('Place in the film', 'Plaats in de film'), rate: say('Speed', 'Snelheid'), sound: say('Sound', 'Geluid'), play2: say('Play', 'Afspelen'), seek2: say('Place in the recording', 'Plaats in de opname'), rate2: say('Speed', 'Snelheid'), which: say('Criterion', 'Punt'), shut: say('Close', 'Sluiten'), levels: say('Your level', 'Jouw niveau'), chapters: say('Chapters', 'Hoofdstukken'), steps: say('Steps in this chapter', 'Stappen in dit hoofdstuk') };
    for (const [id, name] of Object.entries(names)) $(id).setAttribute('aria-label', name);
    document.querySelector('h1').textContent = STORY.title;
    $('tab-film').textContent = say('The film', 'De film');
    $('tab-compare').textContent = say('Before next to now', 'Eerst naast nu');
    $('tab-learn').textContent = say('Learn more', 'Verder leren');
    $('start').lastElementChild.textContent = say('Play', 'Speel af');
    document.querySelector('.same span').textContent = say('The same test, on the old and the new code.', 'Dezelfde test, op de oude en de nieuwe code.');
    document.querySelector('footer').textContent = say('Made by changeproof from this change\'s own tests. Tap a step, a request or a criterion to go there.', 'Gemaakt door changeproof uit de eigen tests van deze wijziging. Tik op een stap, een verzoek of een punt om erheen te gaan.');

    const momentsOf = (scene) => {
      if (scene.kind !== 'take') return scene.lines.map(({ at, text }) => ({ t: scene.start + at + 0.6, text }));
      const { clicks } = REPLAYS[scene.replay];
      return [
        ...clicks.map((c) => ({ t: scene.start + toScene(scene, c.t), text: c.name ? `${say('Click', 'Klik op')} “${c.name}”` : say('Click', 'Klik') })),
        ...callsOf(REPLAYS[scene.replay]).flatMap(({ call: c, i }) => (c.end == null ? [] : [{ t: scene.start + toScene(scene, c.end), text: c.lost ? say('Answer lost', 'Antwoord kwijt') : `${c.label.slice(0, 32)} → ${c.status}`, call: [scene.replay, i] }])),
        { t: scene.start + scene.verdict + 0.4, text: scene.good ? say('Checked, and right', 'Nagekeken en goed') : scene.lines.at(-1).text },
      ].sort((a, b) => a.t - b.t);
    };
    const chapters = STORY.scenes.map((scene) => ({ scene, moments: momentsOf(scene), name: scene.kind === 'contrast' ? `${scene.chip}: ${STORY.criteria[scene.criterion].text}` : scene.criterion != null && scene.side !== 'before' ? STORY.criteria[scene.criterion].text : scene.kind === 'code' ? `${scene.chip}: ${scene.file.split('/').at(-1)}` : scene.chip }));
    const moments = chapters.flatMap((c) => c.moments);

    const player = ({ button, end, rate, draw, sound }) => {
      let t = 0, playing = false, base = 0, since = 0;
      const speed = () => Number(rate.value);
      const anchor = () => { base = t; since = performance.now(); };
      const mark = () => { button.classList.toggle('on', playing); button.setAttribute('aria-label', playing ? say('Pause', 'Pauze') : say('Play', 'Afspelen')); };
      const stop = () => { playing = false; sound?.pause(); mark(); draw(t); };
      const tick = (now) => {
        if (!playing) return;
        t = base + (Math.max(0, now - since) / 1000) * speed();
        if (sound && !sound.paused && Math.abs(sound.currentTime - t) > 0.12) { t = sound.currentTime; anchor(); }
        if (t >= end()) { t = end(); stop(); return; }
        draw(t);
        requestAnimationFrame(tick);
      };
      const start = () => {
        if (t >= end() - 0.05) t = 0;
        playing = true;
        anchor();
        mark();
        if (sound) { sound.currentTime = t; sound.playbackRate = speed(); sound.play().then(anchor).catch(() => {}); }
        requestAnimationFrame(tick);
      };
      const go = (to) => { t = clamp(to, 0, end()); anchor(); if (sound) sound.currentTime = t; draw(t); };
      rate.addEventListener('change', () => { anchor(); if (sound) sound.playbackRate = speed(); });
      return { start, stop, go, toggle: () => (playing ? stop() : start()), at: () => t };
    };

    const audio = $('audio').getAttribute('src') ? $('audio') : null;
    $('sound').hidden = !audio;
    $('sound').addEventListener('click', () => { audio.muted = !audio.muted; $('sound').setAttribute('aria-pressed', !audio.muted); });
    $('seek').max = END;
    const bars = chapters.map(({ scene, moments: inside }) => {
      const e = h('i', '', $('parts'));
      e.style.flex = `${scene.seconds} 0 0`;
      const fill = h('b', '', e);
      for (const { t } of inside) h('u', '', e).style.left = `${(100 * (t - scene.start)) / scene.seconds}%`;
      return fill;
    });
    const tabs = chapters.map(({ scene, name }) => { const b = h('button', '', $('chapters'), plain(name)); b.addEventListener('click', () => { wake(); film.go(scene.start + 0.02); }); return b; });
    let chapter = -1, buttons = [];
    const first = STORY.scenes.find(({ kind }) => kind === 'contrast') ?? STORY.scenes[0];
    const poster = first.start + first.seconds - 0.1;
    let awake = false;
    const wake = () => { awake = true; $('start').hidden = true; };
    const draw = (t) => {
      window.seek(awake ? t : poster);
      const c = indexAt(awake ? t : poster);
      if (c !== chapter) {
        chapter = c;
        document.body.className = `g-${groundOf(STORY.scenes[c])}`;
        tabs.forEach((tab, i) => tab.setAttribute('aria-current', i === c));
        $('chapters').scrollTo({ left: tabs[c].offsetLeft - $('chapters').offsetLeft - 40, behavior: 'smooth' });
        $('steps').replaceChildren();
        buttons = chapters[c].moments.map((moment) => { const b = h('button', '', h('li', '', $('steps')), `<small>${clock(moment.t)}</small>${plain(moment.text)}`); b.addEventListener('click', () => { film.stop(); wake(); film.go(moment.t + 0.02); if (moment.call) openCall(...moment.call); }); return b; });
      }
      const now = chapters[c].moments.findLastIndex((m) => t >= m.t - 0.01);
      buttons.forEach((b, i) => { b.className = i === now ? 'now' : i < now ? 'past' : ''; });
      bars.forEach((fill, i) => { fill.style.width = `${100 * clamp((t - STORY.scenes[i].start) / STORY.scenes[i].seconds)}%`; });
      const { scene } = chapters[c];
      $('says').textContent = (scene.lines.findLast(({ at }) => t >= scene.start + at) ?? scene.lines[0]).text;
      $('seek').value = t;
      $('time').textContent = `${clock(t)} / ${clock(END)}`;
    };
    const film = player({ button: $('play'), end: () => END, rate: $('rate'), draw, sound: audio });
    for (const id of ['play', 'start']) $(id).addEventListener('click', () => { wake(); film.toggle(); });
    $('seek').addEventListener('input', () => { wake(); film.go(Number($('seek').value)); });
    $('back').addEventListener('click', () => { film.stop(); wake(); film.go((moments.filter(({ t }) => t < film.at() - 0.1).at(-1)?.t ?? 0) + 0.02); });
    $('next').addEventListener('click', () => { film.stop(); wake(); film.go((moments.find(({ t }) => t > film.at() + 0.05)?.t ?? END) + 0.02); });

    const openCall = (path, i) => {
      const call = REPLAYS[path].calls[i];
      let body = call.body;
      try { body = JSON.stringify(JSON.parse(body), null, 2); } catch { /* shown as it came */ }
      const rows = [...call.headers.map(([name, value]) => [name, value, 'code']), call.lost ? [say('Answer', 'Antwoord'), say('Lost on the way', 'Onderweg kwijt'), 'span'] : [`${say('Answer', 'Antwoord')} ${call.status ?? ''}`, body || '–', 'pre']];
      film.stop();
      $('detail-title').textContent = call.label;
      $('detail-body').innerHTML = `<dl>${rows.map(([label, value, how]) => `<div><dt>${plain(label)}</dt><dd><${how}>${plain(value)}</${how}></dd></div>`).join('')}</dl>`;
      if (!$('detail').open) $('detail').showModal();
    };
    $('detail').addEventListener('click', (event) => { if (event.target === $('detail')) $('detail').close(); });
    $('stage').addEventListener('click', (event) => {
      const hit = (name) => event.target.closest(`[data-${name}]`)?.dataset[name];
      if (event.target.closest('a')) { film.stop(); return; }
      if (hit('point') !== undefined) { const goal = STORY.scenes.find((s) => s.criterion === Number(hit('point')) && s.kind !== 'contrast' && s.side !== 'before'); if (goal) film.go(goal.start + 0.02); return; }
      if (hit('call') !== undefined) { openCall(STORY.scenes[shown].replay, Number(hit('call'))); return; }
      if (!String(getSelection())) film.toggle();
    });

    const twins = Object.keys(REPLAYS).filter((p) => p.startsWith('after/') && REPLAYS[p.replace('after/', 'before/')]);
    const titleOf = (path) => { const s = STORY.scenes.find((x) => x.replay === path); return s ? STORY.criteria[s.criterion].text : path; };
    $('tab-compare').hidden = !twins.length;
    for (const path of twins) $('which').append(new Option(titleOf(path), path));
    $('which').hidden = twins.length < 2;
    let pair = null, span = 1;
    const build = () => {
      const after = $('which').value;
      const both = [after.replace('after/', 'before/'), after];
      const LEAD = 0.6;
      const shift = both.map((p) => (both.every((q) => REPLAYS[q].clicks.length) ? REPLAYS[p].clicks[0].t : REPLAYS[p].steps[0].end) - LEAD);
      span = Math.max(...both.map((p, i) => REPLAYS[p].length - shift[i])) + 0.5;
      $('seek2').max = span;
      $('sides').replaceChildren();
      const paints = both.map((path, i) => {
        const replay = REPLAYS[path];
        const failed = replay.steps.some((s) => s.outcome === 'failed');
        const side = h('section', `side g-${i ? 'after' : 'before'}`, $('sides'), `<h2><span>${i ? say('Now', 'Nu') : say('Before', 'Eerst')}</span><em>${failed ? say('Test fails', 'Test faalt') : say('Test passes', 'Test slaagt')}</em></h2>`);
        const shop = h('div', 'shop', side), inner = h('div', '', shop);
        const paint = shopWindow(inner, replay, 800, 540, !failed, replay.steps.map((s) => s.text).join(' '));
        const calls = h('div', 'calls', side);
        const rows = callsOf(replay).map(({ call, i: n }) => {
          const b = h('button', '', calls, `<span>${plain(call.label)}</span><u></u><b>${call.lost ? '×' : plain(short(call.body) || String(call.status ?? ''))}</b>`);
          const from = call.t - shift[i], until = (call.end ?? replay.length) - shift[i];
          const [label, bar, answer] = b.children;
          label.style.left = '8px';
          bar.style.left = `${(100 * from) / span}%`;
          answer.style.left = `min(${(100 * until) / span}%, calc(100% - 210px))`;
          b.addEventListener('click', () => { pair.stop(); openCall(path, n); });
          return (t) => { b.style.opacity = t >= from ? 1 : 0.25; bar.style.width = `${(100 * clamp(Math.min(t, until) - from, 0, span)) / span}%`; answer.style.opacity = t >= until ? 1 : 0; };
        });
        new ResizeObserver(() => { inner.style.transform = `scale(${shop.clientWidth / 800})`; }).observe(shop);
        const end = replay.steps.at(-1).end;
        return (t) => { const at = clamp(t + shift[i], 0, replay.length + 1); paint(at, at >= end ? 1 : 0, 0); rows.forEach((row) => row(t)); };
      });
      return (t) => { paints.forEach((paint) => paint(t)); $('seek2').value = t; $('time2').textContent = `${t.toFixed(1)} s`; };
    };
    let paintPair = null;
    const begin = () => Promise.all(ready).then(() => { if (!$('compare').hidden) { pair.go(0); pair.start(); } });
    const LEVELS = [
      ['Junior', say('What is it, and where do I see it in this change?', 'Wat is het, en waar zie ik het in deze wijziging?')],
      ['Medior', say('How do I use it well myself?', 'Hoe gebruik ik het zelf goed?')],
      ['Senior', say('Where does it go wrong, and what do I weigh?', 'Waar gaat het mis, en wat weeg ik af?')],
      ['Staff+', say('What does it mean for the whole system and for other teams?', 'Wat betekent het voor het hele systeem en voor andere teams?')],
    ];
    const teach = () => {
      document.querySelector('.made').textContent = say('What was used in this change, and where to read on.', 'Wat er in deze wijziging is gebruikt, en waar je verder leest.');
      const cards = STORY.lessons.map((lesson) => {
        const card = h('article', lesson.kind, $('lessons'), `<small>${lesson.kind === 'pattern' ? say('Pattern', 'Patroon') : say('Technology', 'Techniek')}</small><h2>${plain(lesson.name)}</h2><p>${plain(lesson.what)}</p>`);
        if (lesson.file) h('figure', '', card, `<figcaption>${plain(lesson.file)}</figcaption><code class="${lesson.line[0] === '-' ? 'gone' : 'come'}">${plain(lesson.line)}</code>`);
        return { lesson, told: h('div', 'told', card) };
      });
      const choose = (level) => {
        buttons.forEach((b, i) => b.setAttribute('aria-pressed', i === level));
        $('aim').textContent = LEVELS[level][1];
        for (const { lesson, told } of cards) {
          const { text, read, link } = lesson.levels[level];
          told.innerHTML = `<p>${plain(text)}</p><a href="${plain(link)}" target="_blank" rel="noopener">${plain(read)}</a>`;
        }
      };
      const buttons = LEVELS.map(([name], i) => { const b = h('button', '', $('levels'), name); b.addEventListener('click', () => choose(i)); return b; });
      choose(0);
    };
    let taught = false;
    const VIEWS = ['film', 'compare', 'learn'];
    const open = (tab) => {
      film.stop();
      for (const name of VIEWS) { $(name).hidden = name !== tab; $(`tab-${name}`).setAttribute('aria-selected', name === tab); }
      if (tab !== 'compare') pair?.stop();
      if (tab === 'compare') {
        document.body.className = 'g-before';
        paintPair ??= build();
        pair ??= player({ button: $('play2'), end: () => span, rate: $('rate2'), draw: (t) => paintPair(t) });
        begin();
      } else if (tab === 'learn') {
        document.body.className = 'g-pattern';
        if (!taught) teach();
        taught = true;
      } else { chapter = -1; draw(film.at()); }
    };
    $('tab-learn').hidden = !STORY.lessons.length;
    $('which').addEventListener('change', () => { pair.stop(); paintPair = build(); begin(); });
    $('play2').addEventListener('click', () => pair.toggle());
    $('seek2').addEventListener('input', () => { const to = Number($('seek2').value); pair.stop(); pair.go(to); });
    for (const name of VIEWS) $(`tab-${name}`).addEventListener('click', () => open(name));
    addEventListener('keydown', (event) => {
      if ($('detail').open || event.target.closest('select, input') || event.ctrlKey || event.metaKey || event.altKey) return;
      if (event.key === ' ' && $('learn').hidden && !event.target.closest('button, a')) { event.preventDefault(); if ($('compare').hidden) { wake(); film.toggle(); } else pair.toggle(); }
      if (!$('film').hidden && event.key === 'ArrowRight') $('next').click();
      if (!$('film').hidden && event.key === 'ArrowLeft') $('back').click();
    });
    new ResizeObserver(() => { $('stage').style.transform = `scale(${$('screen').clientWidth / 1920})`; }).observe($('screen'));
    window.ready.then(() => draw(0));
  }
}
