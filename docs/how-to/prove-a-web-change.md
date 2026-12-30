# Prove a web change

The shop in `fixtures/web-cart` left the last item out of its total. Its head commit fixes that and
proves it three ways: a Playwright test, a Gherkin scenario and a Hurl request.

1. **Write the test as the acceptance criterion.** Name the test after the criterion, and wrap each
   thing a person would do in `test.step`. The steps become the captions of the film.

   ```js
   test('The cart total includes every item', async ({ page }) => {
     await test.step('Open the shop', async () => { await page.goto('/'); });
     await test.step('Add a notebook, a fountain pen and a coffee mug', async () => { /* clicks */ });
     await test.step('The total is €42.50', async () => {
       await expect(page.getByTestId('total')).toHaveText('€42.50', { timeout: 2000 });
     });
   });
   ```

   A short timeout on the last check keeps the failing film short.

2. **Or write a scenario.** With [playwright-bdd](https://vitalets.github.io/playwright-bdd/), a
   `.feature` file is a Playwright test and its Given, When and Then are the steps. Set `prepare = "npx bddgen"`.

3. **Ask the API.** A Hurl file with an assert shows the request and both answers side by side.

4. **Tell changeproof how to serve the app** in `changeproof.toml`: `[app]` builds and starts it, `[web]`
   and `[api]` point at the proofs. See the [reference](../reference/proof-config.md#browser-scenarios-screens-and-the-api).

5. **Run it.**

   ```sh
   changeproof run --base origin/main --description mr.md --title "Count the last item in the cart total"
   ```

The film opens with the change and its criteria, shows each test before the fix under a red bar and after
it under a green one with a caption per step, the API's answers, the part of the screen that changed,
the code and the result.
