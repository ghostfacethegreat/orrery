# .Bat roadmap

This roadmap keeps the project small enough to maintain while leaving room to grow into a dependable workstation product. A milestone is complete only when its behavior is documented and tested, not merely when a package is listed.

## Milestone 1: dependable macOS workstation

- [x] One-command bootstrap and explicit install profiles.
- [x] Detect existing tools before installing packages.
- [x] Back up managed dotfiles and preserve personal configuration.
- [x] Add read-only diagnostics, dry-run, restore, and uninstall.
- [x] Support the current Miyori Node/pnpm/Rust development stack.
- [x] Refuse destructive bootstrap updates when a checkout is dirty or on another branch.
- [ ] Run a clean first-install and uninstall on the maintainer's actual Mac (temporary-HOME installs verified; real HOME still pending).
- [x] Capture fresh terminal screenshots from a real install (see `assets/screenshots/`, captured from the 1.1.0 binary).
- [ ] Publish a tagged release after macOS and Linux CI pass on the release commit (release workflow added; first tag pending).

## Milestone 2: maintainable personal workstation

- [ ] Document supported macOS versions and Apple Silicon/Intel differences with real test results.
- [ ] Validate all profile packages against current Homebrew metadata.
- [ ] Add profile diff/export commands so users can preview and share their setup.
- [ ] Add more supported visual presets without overwriting personal terminal settings.
- [ ] Add optional project bootstrap helpers for Python, TypeScript, Rust, and Roblox workspaces.
- [ ] Keep large tools and model downloads opt-in.

## Milestone 3: healthy open-source project

- [ ] Enable GitHub Discussions when moderation coverage is available.
- [ ] Create and configure the Discord server using the community checklist.
- [ ] Recruit at least one trusted moderator before inviting a broader community.
- [ ] Publish release notes and a clear support/bug-report path.
- [ ] Label a small number of beginner-friendly issues backed by real documentation.

## Milestone 4: independent developer business

- [ ] Offer fixed-scope workstation setup and small automation gigs.
- [ ] Use written scope, acceptance criteria, delivery date, and payment terms for every job.
- [ ] Select a legitimate payment provider only after checking account eligibility, payout route, fees, and tax/reporting requirements.
- [ ] Add verified sponsorship or donation links only after the payout account is ready.
- [ ] Track income, fees, refunds, costs, and delivery status without placing financial data in GitHub or Discord.

## Product principles

- Keep the core free and useful.
- Prefer official package managers and small, well-maintained tools.
- Never collect or store raw payment credentials.
- Do not promise income, support coverage, or compatibility without evidence.
- Keep the project independent of Miyori while making Miyori an actively tested integration target.
