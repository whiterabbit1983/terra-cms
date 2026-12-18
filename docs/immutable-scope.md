# Immutable Runtime: completion criteria

[Русский](immutable-scope.ru.md) · [Test evidence](runtime-acceptance.md)

Baseline: 503da4d. This is the remaining scope, not a reconstruction of 100 numbered requirements. The repository records group boundaries but no authoritative list of the individual 501–600 items. A commit title is not acceptance evidence.

| Area | Already exercised | Remaining acceptance criterion |
|---|---|---|
| Development | Forms, components, models, locales, block and field merging | Passed in `tests/source_editor.mjs`: edit nested rows, columns and component placement visually, round-trip layouts and preserve custom source. |
| Collaboration | Two editors, hash conflicts, path changes | Passed with a Git worktree and two browser sessions: notify editors of concurrent changes, preserve unsaved edits, review changes from a Git branch without overwriting the worktree. |
| Compiler | Signed static resources and optional native embedding | Passed in `tests/native_site.py`: generate and execute site-specific record validators with equivalent type, choice, presence and unknown-field checks; reject a mismatched model contract. |
| Services | Linux units; Windows and macOS application smoke tests | Verified with `tests/host_service.py` on [Windows Server 2025](https://github.com/whiterabbit1983/terra-cms/actions/runs/50076969954/job/154387359565) and [macOS 15](https://github.com/whiterabbit1983/terra-cms/actions/runs/50076969954/job/154387360286): per-site Operator registration, permission checks, readiness, restart and removal. These temporary runners do not certify customer host policies. |
| Payments | Hosted checkout, reconciliation, full refund request and dispute indicator | Dispute history, deadlines and evidence status passed with the protocol fixture. Test against an authorized provider sandbox and verify SMTP delivery separately. |
| Operations | Disposable HTTPS proxy, restore drills, user systemd, compiled policies | [System rollout and deployer crash recovery](https://github.com/whiterabbit1983/terra-cms/actions/runs/50083941289/job/154411789877) passed on a disposable Linux host at 5a4cf71. Verify enforcing host policies, real DNS/TLS renewal and sustained load against agreed objectives on staging. |
| Release | Automated regression and packaging | Independent security review and owner acceptance. Publishing, licensing and version changes are separate decisions. |

Keep product work, host verification and third-party acceptance separate. Do not mark an unexecuted check as passed.
