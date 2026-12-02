This is a Wordle solver/hint generator. It is based on a simple core heuristic: recommend words that maximize the number of feedback patterns across the solution set.

The primary target is an interactive web app for phones, but we have a CLI for experiments, testing, and opening suggestion generation (opening suggestions are the most expensive to compute so we pre-compute a set offline and the web app always defers to it).

See FUNCTIONAL.md for the functional spec and UI.md for the UI spec.

Note: never ignore the existing opening cache and never automaticly regenerate it. Do not add versioning or algorithm identification. I will manage it offline manually.
