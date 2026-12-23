# Security policy

mzLab runs entirely in the browser (or in the desktop app): your files never leave your computer. This page says how to report a vulnerability and what to expect.

## Reporting a vulnerability

Please **do not open a public issue** for a security problem. Use the private form of GitHub instead:

1. Open <https://github.com/mzCommons/mzlab/security/advisories/new> (tab *Security* → *Report a vulnerability*).
2. Describe what you found, how to reproduce it and which version or page address is affected.
3. Never attach real laboratory or personal data: a synthetic file or a description is enough.

This project is maintained on a best-effort basis: we read every report and aim to answer within a few weeks, but we cannot promise a deadline. When a fix is released, the advisory is published and the reporter is credited unless they prefer not to be.

## Supported versions

Only the latest release of the desktop app and the version of the site published at <https://mzcommons.github.io/mzlab/> receive security fixes.

## What the project already does

- A Content-Security-Policy in the page (no `unsafe-eval`) and in the desktop app. The page connects only to its own origin, with two exceptions that start only from your action: the error-report form sends the report you write to a Cloudflare Worker that files it as a GitHub issue, and the optional AI assistant (off by default) talks, from a separate frame, only to the AI service you choose after you turn it on and give consent.
- The desktop app checks each update against the project's signature and its SHA-256 before it installs it.
- Dependencies are watched by Dependabot (Cargo, pip, GitHub Actions; weekly, never merged automatically) and checked by `cargo-deny` (advisories and licenses).
- CodeQL scans the JavaScript and Rust code every week.
- A CycloneDX software bill of materials (SBOM) is attached to every release.
- Every release file carries a build provenance attestation: `gh attestation verify FILE --repo mzCommons/mzlab` checks that it was built by the release workflow of this repository.
