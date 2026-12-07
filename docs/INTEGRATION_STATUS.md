# Main integration candidate

Prepared 2026-12-08.

## Scope

- Source baseline: `34f4c26b27bf992540bc35f1bc1872dc2df63629` (PR #15), includes candidate/qualification, security integration, all performance changes through PR #11, and PRs #12–15.
- Documentation parent: `aaca089da73929c11e6f38ff25d25db1538d9a21` (DIsRust branding).
- Excluded: PR #16 experimental network recovery. The original source attribution and license remain unchanged.
- No release or installer publication is authorized by this integration.

## Promotion gates

1. Exact integrated candidate: Linux and Windows locked build/test, dependency audit and package/install isolation.
2. macOS build/test and package smoke checks; distinguish infrastructure queue/cancellation from code failures.
3. Windows runtime qualification: installer/uninstaller preservation, Defender evidence, and demo smoke test. Earlier candidate GUI smoke failed on hosted runner; do not equate packaging success with runtime success.
4. Review the final diff and SHA. No force-push or history rewrite. Promote to main only when qualification succeeds; real account, voice and restricted-network compatibility remain separate release gates.

Artifacts remain development candidates, not qualified public releases. The network branch must be rebased or merged separately after its own qualification.
