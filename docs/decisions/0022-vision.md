# 0022 · Guided grid capture and local calibration

Accepted for [My Cube](../my-cube.md) · MC-Q21, MC-Q22, MC-Q23, MC-Q64, MC-Q65, MC-Q66, MC-Q95, MC-Q96, MC-Q97

Beads `RubicCube-9v9.10`, `RubicCube-9v9.11`

## Context

The same sticker can look different across devices and lighting. Assigning colours from one pixel or a fixed RGB palette can produce a plausible wrong cube.

## Decision

Build an optional portable `vision` library with bounded image views, sample regions, quality measurements, calibration and classified observations. Keep file access, camera discovery and Bevy outside it. Prefer deterministic processing. Compare measured accuracy, latency, dependencies and bundle cost before considering OpenCV or a learned model.

Show one face at a time with the required top neighbour and a movable 3×3 grid. Correct perspective, sample sticker interiors and reject poor alignment, blur, glare, occlusion, shadows, unstable colour or uncertain orientation with a specific remedy. Use a steady countdown and multiple stable frames for live input. Offer manual capture and a single-face retake. Use all six centres from the same pass to calibrate and reclassify earlier samples. Recheck stored references when lighting, cube or source changes. Save only derived calibration with consent.

For explicitly selected Finder files or drops, normalize orientation metadata, assign a face, allow crop and grid correction and review each cell. Route results through the same draft. A still photo has no evidence of temporal stability. Advertise only tested formats.

## Consequences and verification

Compare repeated inputs, mixed sources, stickered and stickerless finishes, bright and dark scenes, reflections, fingers, rotations and changed calibration. Rerun synthetic fixtures without native APIs. Evaluate the final classifier separately under [0027](0027-physical-tests.md).
