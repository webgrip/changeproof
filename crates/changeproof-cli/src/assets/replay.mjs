import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const LONGEST_BODY = 4000;
const LARGEST_FILE = 400_000;
const SHOWN_HEADERS = ['idempotency-key', 'if-match', 'if-none-match'];

const start = (settings) => {
  const keep = window.__changeproofKeep;
  window.rrweb.record({
    emit: (change) => keep(JSON.stringify(change)),
    inlineStylesheet: true,
    inlineImages: true,
    collectFonts: true,
    maskInputOptions: { password: true },
    blockSelector: 'x-pw-glass',
    ...(settings.mask.length ? { maskTextSelector: settings.mask.join(','), maskAllInputs: true } : {}),
  });
  keep(JSON.stringify({ type: 5, timestamp: Date.now(), data: { tag: 'page', payload: { dark: matchMedia('(prefers-color-scheme: dark)').matches } } }));
  addEventListener('click', (event) => {
    const box = event.target.getBoundingClientRect();
    const name = settings.mask.length && event.target.closest(settings.mask.join(',')) ? '' : (event.target.innerText ?? '').trim().slice(0, 60);
    window.rrweb.record.addCustomEvent('click', { x: event.clientX, y: event.clientY, box: [box.x, box.y, box.width, box.height], name });
  }, true);
};

export function keepReplays(settings) {
  const find = createRequire(path.join(settings.root, settings.from, 'changeproof.cjs'));
  let playwright;
  try {
    playwright = find('@playwright/test');
  } catch {
    return;
  }
  const recorder = fs.readFileSync(settings.recorder, 'utf8');
  const script = `if (window === top && !window.__changeproofRecords) { window.__changeproofRecords = true; ${recorder}\n;(${start})(${JSON.stringify({ mask: settings.mask })}); }`;
  const { chromium } = playwright;
  if (chromium.__changeproof) return;
  chromium.__changeproof = true;
  const launch = chromium.launch;
  let count = 0;
  chromium.launch = async function (...options) {
    const browser = await launch.apply(this, options);
    const newContext = browser.newContext;
    browser.newContext = async function (...wanted) {
      const context = await newContext.apply(this, wanted);
      const changes = [];
      const calls = [];
      await context.exposeBinding('__changeproofKeep', ({ page }, change) => {
        if (page === context.pages()[0]) changes.push(JSON.parse(change));
      });
      await context.addInitScript({ content: script });
      const file = path.join(settings.replays, `${process.pid}-${count++}.json`);
      let info;
      try {
        info = playwright.test.info();
      } catch {
        return context;
      }
      info.attachments.push({ name: 'changeproof-replay', path: file, contentType: 'application/json' });
      const files = {};
      const keepFile = async (response) => {
        const kind = response.request().resourceType();
        if (kind !== 'font' && (kind !== 'image' || settings.mask.length)) return;
        const body = await response.body().catch(() => null);
        const type = (response.headers()['content-type'] ?? '').split(';')[0] || (kind === 'font' ? 'font/woff2' : '');
        if (response.ok() && body?.length && body.length <= LARGEST_FILE && type) files[response.url()] = `data:${type};base64,${body.toString('base64')}`;
      };
      const open = new Map();
      let closing = false;
      const close = context.close;
      context.close = function (...why) {
        closing = true;
        return close.apply(this, why);
      };
      context.on('request', (request) => {
        if (!['fetch', 'xhr'].includes(request.resourceType())) return;
        const url = new URL(request.url());
        const headers = Object.entries(request.headers()).filter(([name]) => SHOWN_HEADERS.includes(name));
        const call = { t: Date.now(), method: request.method(), path: decodeURIComponent(url.pathname + url.search), headers };
        open.set(request, call);
        calls.push(call);
      });
      context.on('requestfailed', (request) => {
        const call = open.get(request);
        if (call && !closing) Object.assign(call, { end: Date.now(), lost: true });
      });
      context.on('response', async (response) => {
        const call = open.get(response.request());
        if (!call) return keepFile(response);
        Object.assign(call, { end: Date.now(), status: response.status() });
        if (!settings.mask.length && /json|text/.test(response.headers()['content-type'] ?? '')) {
          call.body = (await response.text().catch(() => '')).slice(0, LONGEST_BODY);
        }
      });
      const save = () => {
        fs.mkdirSync(settings.replays, { recursive: true });
        fs.writeFileSync(file, JSON.stringify({ changes, calls, files }));
      };
      context.on('close', save);
      return context;
    };
    return browser;
  };
}
