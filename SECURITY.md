# Security policy

## Supported versions

Security fixes are made against the latest version on the default branch. Older snapshots may not receive fixes.

## Reporting a vulnerability

Please do not publish credentials, private client data, exploitable details, or an unpatched vulnerability in a public issue.

Use GitHub's private vulnerability reporting feature for this repository when it is enabled. If it is not enabled, contact the repository owner through the GitHub profile and include:

- A short description of the affected component and version.
- Reproduction steps and the expected security impact.
- A safe proof of concept, if necessary. Do not include real secrets or other people's data.

Allow reasonable time for investigation and a fix before public disclosure. Do not test against systems or accounts you do not own or have permission to assess.

## Scope

Orrery changes a developer's local shell, dotfiles, and package environment. Reports are especially important for:

- Unsafe file replacement, backup, restore, or uninstall behavior.
- Command execution or shell-injection issues.
- Package source or installer integrity problems.
- Credential, token, or private configuration disclosure.
- Destructive Git operations or data loss.

Never send API keys, passwords, recovery codes, or payment information in a report.
