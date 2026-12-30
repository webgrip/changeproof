import { defineConfig } from '@playwright/test';
import { defineBddConfig } from 'playwright-bdd';

const scenarios = defineBddConfig({ features: 'proof/features/*.feature', steps: 'proof/features/steps/*.mjs' });

export default defineConfig({
  use: { baseURL: 'http://localhost:3000' },
  projects: [
    { name: 'specs', testDir: 'proof/web' },
    { name: 'scenarios', testDir: scenarios },
  ],
});
