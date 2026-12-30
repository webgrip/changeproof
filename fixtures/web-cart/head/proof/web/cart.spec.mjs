import { test, expect } from '@playwright/test';

test('The cart total includes every item', async ({ page }) => {
  await test.step('Open the shop', async () => {
    await page.goto('/');
  });
  await test.step('Add a notebook, a fountain pen and a coffee mug', async () => {
    await page.getByRole('button', { name: 'Add Notebook' }).click();
    await page.getByRole('button', { name: 'Add Fountain pen' }).click();
    await page.getByRole('button', { name: 'Add Coffee mug' }).click();
  });
  await test.step('The total is €42.50', async () => {
    await expect(page.getByTestId('total')).toHaveText('€42.50', { timeout: 2000 });
  });
});
