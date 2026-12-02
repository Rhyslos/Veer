# .github

Settings for GitHub.

- `workflows/checks.yml` runs on every pull request and every change to `main`, on Windows and Linux: it checks the code's formatting, runs clippy (Rust's checker for common slips) with every warning counted as a failure, and runs every test.
