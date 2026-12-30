import { expect } from '@playwright/test';
import { createBdd } from 'playwright-bdd';

const { Given, When, Then } = createBdd();

Given('I open the shop', async ({ page }) => {
  await page.goto('/');
});

When('I add the {word} {word}', async ({ page }, first, second) => {
  await page.getByRole('button', { name: `Add ${first} ${second}` }).click();
});

Then('the total is {word}', async ({ page }, amount) => {
  await expect(page.getByTestId('total')).toHaveText(amount, { timeout: 2000 });
});
