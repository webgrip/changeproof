const recorded = {
  video: { mode: 'on', size: { width: 1280, height: 720 } },
  screenshot: 'on',
  trace: 'off',
  viewport: { width: 1280, height: 720 },
  deviceScaleFactor: 1,
  locale: 'en-GB',
  timezoneId: 'UTC',
};

export function changeproof(base, settings) {
  const own = base?.default ?? base ?? {};
  const use = (u) => ({
    ...(u ?? {}),
    ...recorded,
    ...(settings.baseURL ? { baseURL: settings.baseURL } : {}),
    launchOptions: { ...(u?.launchOptions ?? {}), slowMo: settings.slowMo },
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
