# DIsRust isolation

This branch is based on f92ab84023687ed2f7b22afca57e9d1c73761eb2. Do not install builds from intermediate commits.

Goal: no automatic reuse, alteration or deletion of original RustCord's credentials, data, installation files or instance IPC. No automatic import of upstream credentials. Existing DIsRust test builds using upstream namespaces are intentionally not migrated. A new login is required.

First changes: independent OS credential service and configuration/cache roots; remove the global Windows taskkill-by-image fallback. Other platform/packaging identifiers must be updated before qualification.

Security scope: user-level isolation, not a sandbox against malicious software running as the same OS user. Discord tokens still carry account authority. Full release remains blocked by crypto advisories and runtime qualification.
