# Contributing to Orrery

Thanks for helping improve Orrery. The project values small, tested changes and safe behavior on real developer machines.

## Before opening a change

1. Check existing issues and pull requests for duplicate work.
2. Open an issue for a substantial feature or behavior change.
3. Keep changes scoped and explain the user problem they solve.
4. Never include personal dotfiles, credentials, access tokens, client data, or machine-specific paths.

## Local checks

Orrery's test suite uses temporary home/config/state directories and does not install packages or modify real dotfiles.

```sh
PYTHONPATH=lib ./scripts/check.sh
```

The checks cover shell syntax, Python compilation, unit tests, zsh syntax when available, TOML/YAML parsing when the optional parser is installed, and an installer dry run.

## Pull requests

- Describe the behavior before and after the change.
- Include tests for safety-sensitive installer, backup, restore, and update behavior.
- Update README or docs when user-facing commands or requirements change.
- Do not add a package to an automatic profile without explaining its value and install footprint.
- Prefer official package managers and vendor documentation.
- Never make provider credentials, large model weights, or payment details part of the repository.

## Project principles

- Detect before installing.
- Preserve existing user configuration.
- Make dry-run and rollback paths explicit.
- Keep default installs useful but reasonably lightweight.
- Do not use destructive Git commands in bootstrap or update paths.
