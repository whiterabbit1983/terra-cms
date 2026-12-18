# Terra CMS security reporting

Terra CMS 1.2.0-beta.1 is a prerelease for isolated evaluation of the immutable runtime. Test with invented data and separate signing and access keys. No long-term support policy or public response SLA has been announced.

**Do not post sensitive details in public issues, discussions, CI logs or pull requests.** Use the repository's private vulnerability reporting feature if enabled. Otherwise contact the project owner using an independently verified private channel and ask for a secure transfer method. If none is listed, request a private contact without disclosing details. A monitored contact must be published before public release.

Include the version or commit, operating system, database type, affected feature, observed impact, expected behavior and a minimal example using invented data on an isolated installation. Never include a real database, production URL with credentials, cookies, passwords, environment files, private keys or personal data.

## Maintainer procedure

1. Acknowledge privately, assign an owner, restrict access to evidence and agree on follow-up. Identify affected versions and deployments.
2. Assess impact, containment and recovery needs with operators. Preserve necessary evidence separately under limited access; stop unnecessary processing and follow local incident notification obligations.
3. Validate a fix and regression test in a disposable environment. Review dependency advisories, compatibility, backup restoration and rollback. Have a second maintainer review the change.
4. Coordinate a release notice, affected versions, mitigation, fixed version, migration instructions and checksums. Notify reporters and operators. Record remaining risk and securely retire unnecessary evidence.

Before shipping, run `cargo audit` on the locked dependency graph and `npm audit --prefix tests` for browser tooling. A clean report is not an independent security review. Document unmaintained dependencies and assign a replacement review. See [retention and deployment](docs/guide/release.md).
