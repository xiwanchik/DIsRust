# Session boundaries and media cleanup

Base 7b23b37cc29b7ff9256dc664fb8b02af054901fe. The old pump_events prefiltered a whole batch using the original generation before dispatch; AuthFailed/LoginRefused can change sessions during that same batch, causing subsequent old events to apply to the replacement account. Check generation immediately before every dispatch. Invalidate the ended generation even when logout leaves no replacement login. Session IDs are opaque monotonically increasing counters; skipped IDs are intentional.

The old close_session_ui stopped video but retained inline audio, pending audio download selection, private audio byte cache, and the soundboard's guild data. Stop audio sinks, drop their shared output, clear the private cache and waiting selection, and reset the soundboard. Preserve public cue bytes and mute preference. Clear local Rich Presence READY user on leave, backend login and logout. No dependencies added.

Regression test covers audio cleanup without a hardware device. Real account transitions and detached soundboard output need manual/integration verification. This is not an exhaustive session audit: untagged RPC events and backend task lifetimes require additional review; no claim that every account-scoped cache or asynchronous operation is isolated.

Changes are kept separate from the media-fix candidate so its current installer qualification is not invalidated.