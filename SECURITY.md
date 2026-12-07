# Security

devwrapped reads private data: your commit history, repo names and the people
you work with. A bug that leaks any of that into a card is a security bug.

## What counts

- A card, SVG or GIF that shows a private detail you did not agree to, for
  example a repo name after `--redact`, a commit message you declined, or a
  token the scanner should have masked.
- Any network access. devwrapped must never send anything anywhere.
- A repo that makes devwrapped write outside the folder you chose, or run code.
- A way to make `install.sh` or `install.ps1` install a binary that does not
  match the release checksum.

A crash on a strange repo is a normal bug: open an issue.

## How to report

Report privately through
[GitHub security advisories](https://github.com/rafi-zadanly/devwrapped/security/advisories/new).
Do not open a public issue. Include the version (`devwrapped --version`), your
system and the smallest steps that show the problem. If a real repo is
involved, describe its shape instead of sending its content.

You get an answer within a week. Fixes go into a new release, and the advisory
credits you unless you ask not to be named.

## Supported versions

Only the latest release gets fixes.
