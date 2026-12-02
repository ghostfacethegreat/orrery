# Community and Discord operations

Orrery is intended to grow through useful documentation, reproducible issues, small pull requests, and a welcoming developer community. GitHub remains the source of truth for code, bugs, feature proposals, releases, and decisions. Discord should make collaboration easier, not become a second issue tracker.

> **Server status:** this document is the launch and moderation plan. It does not create a Discord server or publish an invite link.

## Start with GitHub

Before opening a public Discord server:

1. Keep bug reports and feature proposals in the repository issue forms.
2. Use pull requests for code changes and the contributor guide for expectations.
3. Publish clear setup instructions and a known-issues section.
4. Decide who can moderate and who can publish releases.
5. Enable GitHub Discussions when the repository maintainer is ready to moderate it.

## Suggested Discord layout

| Category | Channels | Purpose |
| --- | --- | --- |
| Start here | `#welcome`, `#rules`, `#announcements` | Orientation, rules, release notices |
| Community | `#general`, `#show-your-setup`, `#questions` | User conversation and peer help |
| Development | `#dev-updates`, `#ideas`, `#contributor-help` | Roadmap discussion and contributor coordination |
| Support | `#setup-help`, `#bug-triage` | Reproducible support; link confirmed issues to GitHub |
| Voice | `Development room` | Optional co-working and contributor sessions |

Keep announcements read-only. Direct bug reports to GitHub so the solution remains searchable and benefits everyone.

## Roles and permissions

- **Owner:** account security, server settings, final decisions.
- **Maintainer:** roadmap, releases, triage, contributor coordination.
- **Moderator:** enforce rules, handle reports, remove spam, escalate security concerns.
- **Contributor:** recognized for meaningful merged work.
- **Member:** ordinary community access.
- **Bot:** only the exact permissions required for its stated job.

Require multi-factor authentication for staff accounts. Give bots and moderators the smallest permissions they need. Do not add automation until the server has clear rules and a human owner.

## Moderation and privacy

- No harassment, slurs, threats, doxxing, impersonation, or spam.
- No unsolicited advertising, referral spam, or pressure to pay.
- Never request passwords, API keys, recovery codes, card numbers, bank details, or identity documents in Discord.
- Move private security reports out of public channels and follow the repository security policy.
- Keep moderation actions proportionate, explain decisions where safe, and document serious incidents for the owner.
- Do not promise response times or support coverage that the maintainers cannot sustain.

## Development rhythm

- Post a short weekly update only when there is meaningful progress.
- Keep a public roadmap with small, verifiable milestones.
- Tag releases and publish concise release notes after CI passes.
- Label beginner-friendly issues clearly and keep them genuinely approachable.
- Convert repeated questions into documentation rather than making members search old chat logs.

## Launch checklist

- [ ] Server name, icon, description, and permanent invite configured.
- [ ] Rules, privacy guidance, and moderation escalation route published.
- [ ] Owner and at least one trusted moderator identified.
- [ ] Announcement channels restricted to staff.
- [ ] GitHub repository linked and issue templates working.
- [ ] Bots reviewed individually and permissions minimized.
- [ ] No payment collection or credential handling in Discord.
- [ ] Invite shared from the repository README only after the server is ready.
