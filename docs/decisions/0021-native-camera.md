# 0021 · An optional macOS capture adapter

Accepted for [My Cube](../my-cube.md) · MC-Q20, MC-Q69, MC-Q92, MC-Q93, MC-Q94

Beads `RubicCube-9v9.9`, `RubicCube-9v9.11`, `RubicCube-9v9.14`, `RubicCube-9v9.16`

## Context

A camera makes six-face entry easier but introduces permission prompts, asynchronous callbacks and devices that can disappear during a lesson.

## Decision

Keep AVFoundation behind an optional app adapter. Review minimal Rust bindings for availability, provenance, licence, binary impact, callback lifetime and thread ownership. Confine unsafe conversions to the adapter. Follow Apple’s [capture authorization guidance](https://developer.apple.com/documentation/avfoundation/requesting-authorization-to-capture-and-save-media). Inspect the purpose string and applicable camera entitlement in the actual bundle. Request access only after a deliberate camera action. Keep manual and photo routes available on denial.

List compatible built-in, USB and [Continuity Camera](https://developer.apple.com/documentation/avfoundation/supporting-continuity-camera-in-your-macos-app) sources. Let the learner choose, remember a preference locally and require approval before changing devices. Explain [iPhone setup](https://support.apple.com/en-us/102546) when applicable, including compatible hardware, OS, proximity and account requirements. Treat the proposed macOS 13 minimum and each hardware combination as unverified until rehearsed.

Display an active indicator. Own timestamped frames with checked dimensions, stride and byte length. Use a single latest pending frame, bounded in-flight processing and generation checks. Keep capture and analysis off the UI thread. Stop on exit, inactivity, revocation or disconnect. Clear buffers, invalidate callbacks, preserve the draft and require explicit restart.

## Consequences and verification

Test absence, denial, unplug, wake, revocation, slow consumers and repeated startup/shutdown. Inspect actual device release and memory. Record permission and device evidence for each claimed configuration. A build without live capture needs no camera access.
