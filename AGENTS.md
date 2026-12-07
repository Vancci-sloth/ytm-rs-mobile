# Notes for coding agents

This is a personal fork of ytm-rs. Upstream's contribution rules (pull request limits, one
change per pull request, the pull request template) don't apply here.

- Text people see goes through `tr!` with an id in `locales/en-US/`, so it can be translated.
- `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` are what CI
  runs. Running the app shows more than a build does.
