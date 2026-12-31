# RubicCube 1.0 engineering programme

**Programme `RubicCube-7vl`** · Baseline `daeb868` · Review `RubicCube-mpg`

This specification records the 85 decisions accepted across four design rounds.
It describes the target system. Use Beads for current work, dependencies and verification evidence.
The review found eight reproducible defects despite 34 passing tests. Protect users’ data and
restore correct gameplay before moving responsibilities between crates.

The [My Cube programme](my-cube.md) extends 1.0 after M9 with offline teaching for a physical
cube. Its 120 decisions use MC-Q numbers and ADRs 0013–0028. Keep the original decisions
and E01–E14 identifiers stable. The addendum extends the workspace and import boundaries.

## Product and boundaries

Keep RubicCube an offline 3×3×3 application for Apple silicon Macs. Preserve Play, Learn,
Tutorial and Scores, their controls, teaching material and visual identity. Make room for
additional teaching methods and training scenarios. General puzzle sizes, third-party plugins,
online services, cross-platform UI and App Store distribution remain outside this programme.

```mermaid
flowchart LR
    A["app · Bevy and macOS"] --> G["gameplay · sessions and policy"]
    G --> C["cube · mathematics and solving"]
    A --> C
```

Arrows show allowed dependencies. At the baseline the workspace has only app and cube.
The migration introduces gameplay. Keep rules independent of frame rate, file access and
Bevy. Let the app run background work and deliver results as inputs to a session that can reject them.

## Decision index

Q1–Q8 set product scope, Q9–Q25 define architecture, Q26–Q54 refine behaviour
and Q55–Q85 set delivery and verification rules. The records give the rationale,
consequences and checks. The delivery rules below cover the remaining decisions.

| Architecture decision | Agreed questions |
|---|---|
| [0001 · Apple silicon and macOS](decisions/0001-platform.md) | Q1, Q2, Q4, Q18, Q48, Q79, Q80 |
| [0002 · Three internal Rust crates](decisions/0002-workspace.md) | Q3, Q8, Q9, Q28, Q46, Q47, Q56, Q57, Q58 |
| [0003 · Gameplay state and replacement](decisions/0003-session.md) | Q6, Q10, Q21, Q55, Q56 |
| [0004 · Commands, events and turn history](decisions/0004-commands.md) | Q11, Q21, Q39, Q46, Q56 |
| [0005 · Solver requests, cancellation and result validation](decisions/0005-solving.md) | Q5, Q12, Q13, Q15, Q30, Q31 |
| [0006 · Legal cube states and mathematical invariants](decisions/0006-cube.md) | Q4, Q26, Q27, Q28, Q29, Q32, Q51 |
| [0007 · Timing, scoring and history](decisions/0007-scores.md) | Q6, Q19, Q20, Q35, Q36, Q37, Q38, Q39, Q40, Q45 |
| [0008 · Save compatibility, single ownership and recovery](decisions/0008-persistence.md) | Q16, Q20, Q41, Q42, Q43, Q44, Q45 |
| [0009 · Lessons, coaching and progress](decisions/0009-teaching.md) | Q4, Q30, Q33, Q34, Q42, Q57 |
| [0010 · Measurement and performance budgets](decisions/0010-performance.md) | Q5, Q13, Q14, Q15, Q73, Q74, Q75 |
| [0011 · Offline operation and diagnostics](decisions/0011-privacy.md) | Q16, Q17, Q29, Q48, Q49, Q79, Q81 |
| [0012 · Testing, delivery and release gates](decisions/0012-quality.md) | Q7, Q22, Q23, Q25, Q50, Q52, Q53, Q54, Q68, Q69, Q70, Q71, Q72, Q78, Q79, Q80, Q81, Q82, Q83, Q84, Q85 |

## Execution graph

The [physical teaching graph](my-cube.md#dependency-graph) connects `RubicCube-9v9` to
E10–E14. MC04 supplies upgrade fixtures. MC16 contributes documentation, a capability
manifest and the manual solve handoff. E14 requires the manual journey and evidence for
each selected option. Camera, photo and speech capabilities can be deferred independently.

Q25, Q55, Q56, Q59, Q60, Q61 and Q62 govern sequencing. Each E-number maps to
a child of `RubicCube-7vl`, so E04 is `RubicCube-7vl.4`. Child issues contain
scope, relevant decisions, prerequisites, acceptance tests, documentation and verification
commands. Prefix relative app module names with `crates/app/src/` at the baseline.
Some commands target recipes or crates introduced by the work itself.

The diagram summarises major handoffs. Each arrow points from prerequisite to consumer.
Individual Beads links determine what can actually start. An epic can contribute early
fixtures and later verification, so waiting for whole epics to close would introduce false dependencies.

```mermaid
flowchart TD
    Prep["E12 · Agreed design"] --> Tests["E01 · Eight regression fixes"]
    Prep --> Data["E02 · Save protection and isolated scripts"]
    Prep --> Base["E09 / E11 · Measurements, fixtures and CI"]
    Tests --> Engine["E03 · Legal cube and solver contracts"]
    Engine --> Session["E04 · Gameplay session"]
    Base --> Session
    Session --> Jobs["E05 · Commands, requests and playback"]
    Jobs --> Rules["E06 / E07 · Scoring and teaching"]
    Data --> Rules
    Rules --> App["E05 / E08 · Integration and Bevy plugins"]
    App --> Verification["E09 / E10 / E11 · Performance, security and endurance"]
    Verification --> Bundle["E13 · Rehearse distribution"]
    Verification --> Docs["E12 · Check as-built documentation"]
    Bundle --> Gate["E14 · Candidate acceptance"]
    Docs --> Gate
```

Query the local Beads database from the repository. The filtered graph includes closed
work. The readiness query excludes the epic containers.

```sh
bd show RubicCube-7vl
bd ready --label rubiccube-v1 --exclude-type epic --limit 0
bd list --label rubiccube-v1 --all --limit 0 --format dot
bd graph check
bd dep cycles
```

Start with the headless harness, failed-recovery regression and automation isolation.
Cube property tests, local recipes and baseline measurements can proceed independently,
subject to the concurrency limit. Capture visual references with an isolated save.
Verify all eight fixes together before extracting gameplay. Introduce stable identifiers,
timing, eligibility, transitions and history, then solver jobs, playback, coaching and final
integration. Migrate one owner at a time. Make the release decision against a single candidate.

## Delivery rules

### Worktrees and review

Q8, Q57, Q58 and Q63–Q67 govern local work. Use one branch and worktree per
feature or agent under `/Volumes/OWC Envoy Ultra/Worktrees/RubicCube/<task>/`.
Keep the main checkout for integration, reviews and services. Limit concurrent implementation
worktrees to three on the external drive. Assign one owner to coupled transitions. Independent
agents may take separate areas when dependencies and file ownership permit.

Name branches `<kind>/<beads-id>-<purpose>`. Use worktree-specific Cargo targets and
`*-local` recipes once available. Keep each change buildable. Include its tests and
documentation. Aim for 200–500 production lines where natural. Split independent upgrades
and unrelated formatting. Preserve existing behaviour except agreed corrections and changes.

After successful checks, local commits are authorised. Keep branch pushes, PR publication,
merges, Dolt remote sync, external submissions and release publication for separate approval.
A release readiness decision does not itself grant distribution authority.

### Documentation

Q24, Q62, Q76, Q77 and Q78 govern the developer reference. Maintain subsystem
boundaries, interfaces, invariants, failure modes, rationale and Mermaid diagrams alongside
changes. Use the architecture, cube model, solver, gameplay, persistence, performance,
security, testing and release guides under `docs/`. The decision records describe intent.
The guides should describe verified behaviour. Keep the README short, align AGENTS.md
and CLAUDE.md, and maintain CONTRIBUTING.md, SECURITY.md and CHANGELOG.md.
Update the site guide and help alongside control or rule changes. Check examples, links,
assets, anchors, HTML, accessibility and metadata. Review screenshots and instruction
accuracy manually.

### Quality and handoff

Q68–Q75 and Q79–Q85 govern evidence. See [performance budgets](decisions/0010-performance.md)
and [release gates](decisions/0012-quality.md). Write tests first for gameplay changes and defect fixes. Capture the expected failure
before implementation and the passing result afterwards. Use equivalent before-and-after traces during migration.
Run relevant checks, record outputs and arrange independent review for significant architecture,
scoring, state transitions, recovery, cancellation, unsafe code and packaging. Resolve critical
findings before closing. For every issue verify acceptance criteria, tests, applicable quality
gates, updated documentation, review and recorded evidence before closure. Track independent
findings in linked Beads issues.

Standardise check, fmt, fmt-check, clippy, test, test-engine, test-gameplay, test-integration,
audit, bench, docs-check, bundle and verify via just, including isolated local variants.
Keep direct Cargo equivalents available. Each milestone report records delivered work,
verification, performance changes, architecture, risks, Beads and Git status, and next dependencies.

### Provisional release sequence

Q53 and Q54 define a readiness-based path. The versions are planning targets.
Early recovery protection is distinct from the full schema migration. Early regression fixes
preserve the current architecture and precede the domain extraction.

| Version | Intended outcome |
|---|---|
| 0.1.x | Critical regressions fixed and existing data protected |
| 0.2.0 | Gameplay boundaries and state transitions established |
| 0.3.0 | Versioned persistence, verified scoring and independent tutorial progress |
| 0.4.0 | Performance, diagnostics and engineering gates verified |
| 1.0.0 | Supported systems, migration, My Cube manual teaching, distribution and release evidence accepted |
