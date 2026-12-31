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

Open `proof.html` in the package to step through the change, or play `proof.mp4`. Both open on the
problem in the old code, then show the requests that differ, the changed code, and each criterion on the new
code with your steps as the text at the top. A test without `test.step` becomes one long scene.
