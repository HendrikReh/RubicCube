# 0016 · One physical grip for notation, capture and instruction

Accepted for [My Cube](../my-cube.md) · MC-Q14, MC-Q15, MC-Q43, MC-Q44, MC-Q61

Beads `RubicCube-9v9.1`, `RubicCube-9v9.2`, `RubicCube-9v9.3`, `RubicCube-9v9.5`, `RubicCube-9v9.6`, `RubicCube-9v9.13`

## Context

The learner can orbit the on-screen model, turn a layer or rotate the entire real cube. Conflating those actions can make a correct instruction appear backwards.

## Decision

Represent a hold by adjacent top and front centres with the third direction fixed by handedness. Support all 24 proper rotations. Start with white up, green front and red right on the standard scheme. Substitute actual colour names for other schemes. In guided entry name the face and its upper neighbour, demonstrate the regrip and show how to return. Reject opposite or identical reference centres.

Project each planner turn into the confirmed hold. Show the face name, notation, direction, angle and arrow as viewed straight at that face. Prompt separately for a required whole-cube rotation. For example, from the standard start, **roll 180° around the front-to-back axis** to keep green facing you, put yellow on top and move red to the left. Derive each instruction from the current and requested holds.

Orbit, zoom, layout changes and a mirrored camera preview leave the grip unchanged. Provide a return-to-grip action. Confirm a physical regrip before changing subsequent labels. Count it as zero face turns.

## Consequences and verification

Test every hold, every face, inverse and half turns and reversal of regrips. Check a complete asymmetric scan against hand-labelled stickers and a solve interrupted between a grip request and its confirmation.
