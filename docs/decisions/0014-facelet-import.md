# 0014 · A checked route from 54 stickers to a legal cube

Accepted for [My Cube](../my-cube.md) · MC-Q5, MC-Q26, MC-Q29, MC-Q76, MC-Q98

Beads `RubicCube-9v9.1`, `RubicCube-9v9.2`

## Context

[0006](0006-cube.md) permits only reachable positions. The new input boundary must also preserve the learner’s frame. Nine stickers of each colour alone cannot establish reachability.

## Decision

Define one typed checked constructor in `cube`. Supply 54 face identities in U R F D L B order, nine per face, row-major from the outside. Map physical colours through a six-centre bijection first. Use the [spatial axes](../cube-model.md).

| Face | Outward | Screen right | Screen down |
|---|---|---|---|
| U | +Y | +X | +Z |
| R | +X | −Z | −Y |
| F | +Z | +X | −Y |
| D | −Y | +X | −Z |
| L | −X | +Z | −Y |
| B | −Z | −X | −Y |

For zero-based row and column, the position is outward + (column − 1) × right + (row − 1) × down. Check length, symbols, inventory, centres and a proper rotation relative to the chosen scheme. Normalize this frame. Identify each of eight ordered corners and twelve edges exactly once. Reject reflected corner order, bad twist sum modulo three, odd edge flip sum and mismatched permutation parity. Reuse compact legality checks. Restore the hold and compare all 54 visible stickers. Plain centre stickers carry no observable spin.

## Consequences and verification

Return typed conflicts with piece or cell locations and preserve the draft on error. Test asymmetric hand-labelled fixtures before round trips, all 24 holds, mirrored input and independently proven impossible positions. Replay both solving methods on imported cases. Compare observable stickers across equivalent centre spins.
