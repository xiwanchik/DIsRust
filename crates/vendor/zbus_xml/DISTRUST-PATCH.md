# DIsRust compatibility backport (experimental)

Source: https://github.com/z-galaxy/zbus/tree/25876f399b068749c337374505c35e92dc9e5872/zbus_xml (tag zbus_xml-4.0.0). Upstream MIT license and original tests retained. Changes: use registry versions of zvariant and zbus_names; pin quick-xml 0.41.0 with the original serde/overlapped-list features; distinguish serialization errors; remove unused doc-comment dev dependency; add roundtrip and I/O-failure tests. The package version remains 4.0.0 for the existing zbus-lockstep consumers. This is a local fork, not a published upstream security release. Qualification required before merge.

Follow-up: omit absent optional name and direction attributes on serialization. First CI exposed a roundtrip failure caused by the new serializer emitting an empty direction for None. Keep the failing roundtrip regression unchanged and add a focused optional-attribute regression.
