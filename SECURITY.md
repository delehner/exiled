# Security policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub private vulnerability reporting: open the **Security** tab of this repository and choose **Report a vulnerability**. Do not open a public issue for a security problem.

You can expect an acknowledgement and a fix or mitigation plan as soon as the maintainer can review it. This is a personal project maintained in spare time, so there is no guaranteed response time.

## Scope: GGG third-party policy compliance

Exiled follows Grinding Gear Games' third-party policy: one server action per key press, no game memory reads, no client file changes, no information the game does not show, and telemetry opt-in and off by default (see "Non-negotiable" in [CLAUDE.md](CLAUDE.md)).

Anything that breaks one of those rules is treated as a security issue and is in scope for private reporting. Examples: sending input to the game other than the single Ctrl+C on a manual hotkey press, reading game memory, writing or locking `Client.txt`, or sending clipboard, account or character data anywhere.

Exiled is not affiliated with Grinding Gear Games.
