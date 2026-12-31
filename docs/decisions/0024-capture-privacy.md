# 0024 · Privacy, untrusted inputs and local diagnostics

Accepted for [My Cube](../my-cube.md) · MC-Q75, MC-Q106, MC-Q107

Beads `RubicCube-9v9.4`, `RubicCube-9v9.9`, `RubicCube-9v9.10`, `RubicCube-9v9.11`, `RubicCube-9v9.13`, `RubicCube-9v9.14`, `RubicCube-9v9.15`, `RubicCube-9v9.16`

## Context

An image may show a home or a person. Session exports and filenames can also identify someone. Existing [privacy rules](0011-privacy.md) extend to physical evidence.

## Decision

Use camera access only for requested capture or verification. Keep image buffers transient and release them on completion, cancellation, focus loss or error. Do not retain source photos, record video, request a microphone or send data elsewhere. Preserve the user’s originals. A separately consented test corpus has its own lifecycle. Calibration retention is opt-in.

Treat native frames, metadata, session documents and photographs as untrusted. Bound counts, lengths, dimensions, stride, offsets and decoded memory with checked arithmetic before allocation. Reject photos over 32 MiB encoded or 50 megapixels and enforce an independent aggregate decode budget, including scratch and conversion buffers. Limit concurrent decoding. Reject unsupported, truncated or malformed input without replacing a draft. Never trust an imported path.

Keep diagnostics local, bounded and explicitly exported. Allow aggregate timings, counts and coarse failure reasons. Exclude images, sticker layouts, moves, history, names, paths, metadata and device identifiers. No automatic clipboard, network or developer automation in ordinary builds.

## Consequences and verification

Fuzz decoders and document readers under resource limits. Exercise malicious dimensions and redirected paths. Seed synthetic secrets in fixtures and inspect exports, failures, logs and retained files for leakage. Inspect bundled permissions and test a complete solve with access denied.
