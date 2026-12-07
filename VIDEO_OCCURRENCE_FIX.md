# Inline video occurrence isolation

User reproduction in Windows demo: #links contains a direct MP4 embed and a video attachment that both point to the exact same MDN flower.mp4 URL. Starting one makes both boxes display the same live texture and playback position. Source confirmed: the old renderer and action dispatch compared only VideoPlayer.url.

Key playback by typed message/media occurrence (message + embed index, or message + attachment ID + optional forwarded snapshot index), while retaining the actual URL for media fetch and validation. Play, seek, mute and fullscreen actions address the occurrence; the fullscreen view uses the active key. Preserve the existing single native decoder/player and its drop/stop behavior. Switching to a different occurrence starts that video, does not launch a second persistent player. Same attachment shown in two views of the same message intentionally represents the same occurrence. No extra decoder, cache, dependencies or changes to network policy.

Three predicate regressions: embed vs attachment with same URL, repeated attachment across messages/snapshots, distinct embeds and replacement URL. These do not simulate actual UI clicks; manual Windows demo retest remains required. Base 1650be65718ad9d16ec31850a8e7040faa54ce41; do not release until CI and manual playback check pass.

CI follow-up: Linux 47905083906 and Windows 47905083962 failed with E0061 at ui/members.rs:493, the pinned-message card retained the previous attachments_ui signature. Pass the original message ID and no forwarded snapshot, preserving the same media occurrence when shown in the pin and ordinary chat. No changes to playback semantics. Requalification required.
