# Prove a command-line change

The example is [`fixtures/cli-total`](https://github.com/webgrip/changeproof/tree/main/fixtures/cli-total):
a total that skipped the last price, and the merge request that fixes it.

1. **Write a regression test** in the merge request, as you would anyway. It fails on the old code.
2. **Write a tape** that shows the behaviour, with a `Wait` for what must appear:

   ```
   Set Shell bash
   Set FontSize 28
   Set Width 1200
   Set Height 420
   Sleep 1s
   Type "python3 total.py 10 20 12.5"
   Enter
   Wait+Screen@2s /Total: 42\.50/
   Sleep 1s
   ```

   Start with `Sleep 1s`, so the shell is ready before the first key. `Output` lines are replaced by
   changeproof. Each `Wait /pattern/` becomes a pause of its timeout (`@2s`; 2 seconds without one), and the
   pattern is checked afterwards against the screen text: that is how the old side can fail and still be
   filmed.
3. **Add `changeproof.toml`** naming the tape, the test command and the criterion each proves
   ([reference](../reference/proof-config.md)).
4. **Run it:**

   ```sh
   changeproof run --base origin/main --description mr.md
   ```

   The report says per criterion whether the merge request shows it (failed before, passes now), whether it
   still holds, or whether it is broken; `proof.mp4` shows each terminal before and after.
