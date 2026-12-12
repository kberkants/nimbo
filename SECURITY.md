# Security policy

## Supported versions

Only the latest release receives fixes. Please update to the newest version from [Releases](https://github.com/kberkants/nimbo/releases/latest) before reporting.

## Reporting a vulnerability

Please do not open a public issue for a security problem. Report it privately:

- Use **Security > Report a vulnerability** on this repository's page, or
- open a normal issue that only says you have a security report, without details, and I will contact you.

Useful details: Nimbo version, Windows version, what you did and what happened. I aim to answer within a few days.

## Scope notes

- Nimbo itself runs without admin rights. The optional CPU temperature helper (`nimbo-temperature.exe`) runs with admin rights through a scheduled task and uses the PawnIO driver; reports about it are especially welcome.
- Nimbo makes no network requests besides weather, city lookup, and the update check (see Privacy in the README).
