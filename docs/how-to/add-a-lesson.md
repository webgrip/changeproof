# Add a lesson

The tab *Learn more* in `proof.html` tells a reader what a change is made with and where to read on. No model
writes it: a rule finds the lesson in the diff, and the words are written once, so the same commits always
give the same lessons.

Lessons live in `crates/changeproof-core/src/lessons.toml`. One entry:

| Key | Meaning |
| --- | --- |
| `id` | a name that stays; `film.json` refers to it |
| `kind` | `pattern` or `technology` |
| `files` | a regular expression over the path of a changed file |
| `line` | a regular expression over an added line; leave it out when the file alone says enough |
| `pattern` | instead of `files` and `line`: the `id` of a pattern in `patterns.rs`, which the film explains too |
| `tests` | `true` looks at every changed file, tests included, instead of at the code alone |
| `name`, `what` | the name, and one sentence anyone can follow, in `en` and `nl` |
| `junior`, `medior`, `senior`, `staff` | a text in `en` and `nl`, and the title and address of a source |

Each level asks another question:

- **Junior**: what is it, and where do I see it in this change?
- **Medior**: how do I use it well myself?
- **Senior**: where does it go wrong, and what do I weigh?
- **Staff**: what does it mean for the whole system and for other teams?

Point to the maker's own documentation or a source that has lasted, and open the address before you add it.

A page shows at most two patterns, four technologies and what the tests are made with, the technologies with
the most changed lines first. When no rule knows the change, it shows the lesson marked `otherwise`: how to
read a change. `cargo test -p changeproof-core learn` checks that every rule in the file works.
