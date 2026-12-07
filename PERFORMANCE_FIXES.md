# Targeted correctness and profiling changes

Base: e10007ebb3d3ba2c7f86b0fcd90522b61aef6187. Previous network-privacy run https://github.com/xiwanchik/DIsRust/actions/runs/47884591599 failed because embed_view::tests::pages still required the removed speculative preconnect. Updated the assertion to require an idle local page with no external URLs, preconnect, DNS prefetch or iframe. Security behavior is retained; not a skipped test.

Removed Box::leak from repaint-cause accounting, which leaked a formatted string on every reported cause each frame when RUSTCORD_PERF was enabled. Owned location counters are reused during each report interval and released on clear. Counters are no longer mislabeled as milliseconds. Added repeated-cause and disabled-profiling regression tests. No rendering cadence changes.

Media size cap now checks length and arithmetic before allocating or appending data, including the case where a response exceeds its claimed Content-Length. Existing 64 MiB limit is unchanged. Added boundary/overflow tests.

No dependency changes, no numerical speedup claimed. Current benchmark branch compares the earlier integration commit against upstream; a new paired comparison is needed to quantify these changes. Full CI is pending. Separate branch so current integration tests are not cancelled.

Windows integration run 47888148318 failed in the same stale embed_view::tests::pages assertion (201 passed, 1 failed, 1 ignored in the application suite). The fix is already in this PR. Enable the Windows security workflow for PRs targeting security/integration so the actual new candidate receives locked release tests, installer checks and RustSec audit; no skipped assertions or release publication. Results pending.
