# Network recovery — isolation required

**Current gate:** the application cannot launch the global WinDivert profile. Its delayed connection hint opens this documentation only. The optional helper rejects execution unless the user explicitly opts into the SYSTEM-WIDE laboratory mode using `-AllowSystemWidePilot`; that mode is not application-isolated and must not be used as the default. `-VerifyOnly` only inspects the pinned ZIP and driver signature, without starting it. No administrator access needed for normal client use.

The first archive check (47919847377) failed because the official ZIP omitted LICENSE.txt. The source notice from the pinned upstream commit is retained as Flowseal-LICENSE.txt and copied into the extracted staging area if absent. This does not independently establish safety or licensing compliance of all binaries.

The new Rust isolation laboratory in security/network-isolation models a bounded ownership gate and tests it separately from the packet engine. It does not intercept, alter, or redirect packets. See its README for limitations and production acceptance.

## Historical system-wide pilot (not the supported client integration)

# Optional Discord network recovery — Windows pilot

DIsRust first uses its ordinary connection. When the initial login document has not arrived for 12 seconds, or the native gateway remains connecting/reconnecting, a recovery bar appears. It does not interpret a login refusal, captcha, or fatal account error as DPI blocking. Demo does not use this feature. The initial pilot proposed a user click to elevate the companion; that launcher has now been removed. The login page may also arrive while individual assets fail; for this pilot launch the helper manually in that case.

## Setup

This is a draft engineering pilot, not enabled by default and not part of the ordinary installer. Review the two scripts in this directory. From an administrator Windows PowerShell, run `./Install-Recovery.ps1` from this directory. It only copies the reviewed script into a new Program Files folder; no engine, driver or service is installed. It refuses to overwrite an existing folder. Use the same commit as the client so the exact script bytes match. Do not disable antivirus, driver signature enforcement or PowerShell policy to run the pilot. If local policy prohibits the unsigned script, stop and report it.

The earlier native launcher is removed. Main client remains unelevated.

## Adaptive behavior

The companion first checks public HTTPS and unauthenticated WebSocket reachability twice, with six-second timeouts per leg. It does not send account credentials, IDENTIFY or other authenticated requests. HTTP non-2xx is inconclusive, not proof of censorship. Network failures also can be ordinary outage/firewall/offline problems. If direct access succeeds, exit without loading any engine. Only after two failures and explicit confirmation, acquire the exact upstream ZIP; SHA-256 must match. Optional `-ArchivePath` permits offline acquisition of the identical archive. Use `-VerifyOnly` to validate the archive and inspect driver signature without launching the engine.

Pinned Flowseal release 2.0.0 (published 2026-12-03), source commit 7c8937de28e0cf6534e565f2ee3820450018e7f0, ZIP SHA256 d684dd566ff286a4c4fc5615e06455058859f01e98142e2853468a9509ac3d70. Official URL: https://github.com/Flowseal/zapret-discord-youtube/releases/tag/2.0.0 . Upstream MIT scripts, WinDivert LGPLv3/GPLv2, Cygwin runtime and other third-party components have their own licensing obligations. No upstream binaries are redistributed by DIsRust; the user obtains the pinned original archive. Preserve original notices; full source provenance review is required before any redistribution.

Use one native winws2 process and a narrow Discord TLS domain profile derived from upstream general.bat. No general IP filter, game filter, YouTube profile, broad Cloudflare domain list, or service.bat. Voice/STUN is separately opt-in via `-Voice` in manual mode and is not process-specific. No packet driver hiding, anti-cheat workarounds, or security exclusions. Test direct HTTPS/WSS after starting; if still failing, stop only our child. Normally stop on parent exit or Ctrl+C and remove the private staging directory. Abrupt termination of the helper can leave the child or WinDivert driver service behind; no claim of guaranteed cleanup until a native job-object supervisor is implemented and tested. Never stop/uninstall another tool's driver or process.

## Acceptance

1. Direct accessible: no engine started, no download, no driver.
2. HTTP rejection: no bypass.
3. Network failure: consent + pinned hash; invalid hash rejected.
4. Qualified blocked test: restore login, REST, gateway; media and optional voice measured separately.
5. Native process supervision, protected installation/ACL checks and real Windows packet-level benchmarks are required before enabling this in the normal installer.

The current pilot uses PowerShell only as the optional supervisor; the actual packet engine is native. A future small Rust supervisor can replace it after the strategy and driver are qualified. No measured latency/CPU/RAM gain claimed. No automatic strategy rotation or retries of real Discord account logins. Current CI only verifies upstream archive/structure and Rust compilation; it must not load a driver on a shared runner.
