This is a Wordle solver/hint generator. It is based on a simple core heuristic: recommend words that maximize the number of feedback patterns across the solution set.

The primary target is an interactive web app for phones, but we have a CLI for experiments, testing, and opening suggestion generation (opening suggestions are the most expensive to compute so we pre-compute a set offline and the web app always defers to it).

See FUNCTIONAL.md for the functional spec and UI.md for the UI spec.

Note: never ignore the existing opening cache and never automaticly regenerate it. Do not add versioning or algorithm identification. I will manage it offline manually.

Code layout
-----------

*   `src/lib.rs` handles the dictionary (`words.txt`), feedback, and candidate filtering. `src/tail.rs` implements the suggestion search and scoring shared by the CLI and web app.
*   `src/main.rs` runs the interactive CLI, and `src/cli.rs` parses its options. `src/openings.rs` writes the offline opening suggestions to `openings.json`.
*   `index.html` and `style.css` define the page. `app.js` manages the board and reads `openings.json`. `worker.js` runs suggestion searches in the background, and `tail.js` compares score distributions in the browser.
*   `solver.js` connects the browser and worker to the Rust exports in `src/wasm.rs`. `make wasm` builds the CLI and refreshes `solver.wasm`.
