import { keepReplays } from './replay.mjs';

const recorded = {
  video: {
    mode: 'on',
    size: { width: 1280, height: 720 },
    show: {
      actions: {
        duration: 600,
        position: 'top-right',
        fontSize: 1,
        cursor: 'pointer',
        style: {
          point: 'width: 28px; height: 28px; border-radius: 50%; background: rgba(239, 68, 68, .55); box-shadow: 0 0 0 7px rgba(239, 68, 68, .25)',
          highlight: 'outline: 3px solid #f59e0b; outline-offset: 2px; background: rgba(245, 158, 11, .10)',
          title: 'display: none',
        },
      },
    },
  },
  screenshot: { mode: 'on', animations: 'disabled' },
  trace: 'off',
  viewport: { width: 1280, height: 720 },
  deviceScaleFactor: 1,
  locale: 'en-GB',
  timezoneId: 'UTC',
};

const evenLetters = (use) => (['firefox', 'webkit'].includes(use?.browserName ?? use?.defaultBrowserType) ? [] : ['--font-render-hinting=none']);

export function changeproof(base, settings) {
  keepReplays(settings);
  const own = base?.default ?? base ?? {};
  const use = (u) => ({
    ...(u ?? {}),
    ...recorded,
    ...(settings.baseURL ? { baseURL: settings.baseURL } : {}),
    launchOptions: { ...(u?.launchOptions ?? {}), args: [...(u?.launchOptions?.args ?? []), ...evenLetters(u)], slowMo: settings.slowMo },
  });
  return {
    ...own,
    ...(settings.testDir ? { testDir: settings.testDir } : {}),
    use: use(own.use),
    projects: own.projects?.map((p) => ({ ...p, use: use(p.use) })),
    reporter: [[settings.reporter, { outputFile: settings.outputFile, root: settings.root }]],
    outputDir: settings.outputDir,
    workers: 1,
    retries: 0,
    repeatEach: 1,
    fullyParallel: false,
    forbidOnly: false,
  };
}
