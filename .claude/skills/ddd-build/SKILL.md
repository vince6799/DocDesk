---
name: ddd-build
description: "Decision-Driven Development, step 4 of 5: build what a spec states, tests first. Writes a test that cites each planned behaviour's ID, sees it fail, writes the code, and makes the behaviour active. Unknowns go to a spike in docs/spikes/. Use after the spec's planned behaviours have merged."
---

<!-- Managed by dd-dev 0.0.2. An upgrade of dd-dev replaces this file; put your team's own rules in AGENTS.md. -->

# ddd-build

This repository follows Decision-Driven Development (DDD, not Domain-Driven Design): decisions are recorded as ADRs,
specs build on accepted ADRs, and code builds on specs. The steps are `ddd-explore`, `ddd-decide`, `ddd-spec`,
`ddd-build` (this one) and `ddd-review`.

## Start

1. Read `AGENTS.md`. Its rules apply throughout.
2. Read `.dd-dev/HANDOFF.md` if it exists, and check its claims against the repository before relying on them.
3. Read the spec being built, the ADRs it cites, and the project's own build and test commands.

## Do

1. **Check the gate.** The behaviours to build are `planned` in the spec on the base branch: their text merged in an
   earlier pull request. If the spec changes are only in a branch or an open pull request, stop and tell the user that
   pull request must merge first. If the behaviours are not written at all, stop and use `ddd-spec`. Run
   `npx @decision-driven/dd-dev@0.0.2 validate --base <base branch>`: if DDV-REF-003 warns that a spec in the
   area you change cites a superseded ADR, stop and ask the user whether to move the spec first with `ddd-spec`. If
   they say go on, build what the spec says, not what the newer ADR says. If DDV-REF-004 warns in an ADR that the
   spec cites, stop and ask whether to wait for that ADR's revision; for any other ADR, do not edit it, tell the user
   and name the issue that tracks the supersede, or draft its text in `.dd-dev/HANDOFF.md` when there is none. Open
   each ADR listed under `## Proposed` in `docs/adrs/index.md` and read its `follows-from`: if one names an ADR the spec cites, stop and ask the user whether
   to wait until it is decided; if they say go on, the code does not answer its question.
2. **Work on a branch.** The base branch is the one the pull request will merge into, `main` unless the user says
   otherwise. Start this step on a new branch from it, unless the user says otherwise. Commit, push and open a pull
   request only when the user asks; the pull request holds only this step's work. Write its description from the
   repository's pull request template (`.github/pull_request_template.md`, or the one GitHub reads in this
   repository; with several in a `PULL_REQUEST_TEMPLATE/` folder, the one that fits the change): fill in each of its
   sections and pass the text with `gh pr create --body-file -`, never a description of another shape.
3. **List the choices** the code makes. A choice that needs an ADR and has none stops the work: draft it with
   `ddd-decide` and ask the user. Investigate an unknown in a spike,
   `docs/spikes/<YYYY-MM-DD>-<topic>.md`, before deciding on it.
4. **A question about an accepted ADR** that comes up now goes one way, never written in silently. If a person
   could reasonably pick another answer, it is a choice: stop and ask the user, then the first of these that fits:
   * the answer changes the ADR's chosen option: a supersede, a new proposed ADR drafted with `ddd-decide` in its own
     pull request;
   * the question has options of its own: when it needs an ADR, a new proposed ADR drafted with `ddd-decide` in its
     own pull request, with `follows-from: [<that ADR>]`; otherwise a `spec-level:` choice in the spec that says who
     decided it, with `ddd-spec`;
   * otherwise: a revision of that ADR, with `ddd-decide`.

   A question that is not a choice is either work that changes behaviour, which goes through `ddd-spec` first, or a
   fact to verify or other work, which becomes an issue that names the ADR: draft its text in `.dd-dev/HANDOFF.md`,
   show it to the user before you end, and let them open it.
5. **Tests first.** For each behaviour, write a test that cites its ID, in the test's name where the language allows
   (`test("BHV-<capability>-001: ...")`), otherwise in a comment above it. Put it where dd-dev finds tests: a `test`,
   `tests` or `__tests__` folder, a test target such as `AppTests/`, a source set such as `src/test/` or
   `src/androidTest/`, or a file named `*.test.*`, `*_test.*`, `*.spec.*`, `test_*.py`, `tests.py` or `tests.rs`.
   A Rust unit test cites from its own module file, `src/<module>/tests.rs`.
6. **See it fail**, for the reason the behaviour states, before writing the code. Then write the code until it
   passes.
7. **Make the behaviour `active`** in the same pull request as its test, without changing its Given, When or Then.
8. Run the project's tests and `npx @decision-driven/dd-dev@0.0.2 validate --base <base branch>`, and fix every
   failure. Never skip or disable a test to get a pass; fix the code, or fix or delete the test and say why. A
   DDV-SPEC-009 warning means an ADR the changed spec cites has a proposed follow-up: stop and ask, as in step 1.

## Do not

* Change a behaviour's Given, When or Then here; that is a spec change (`ddd-spec`).
* Change a decision through code.
* Build from an ADR that the spec does not cite yet.
* Review your own work as the final check; that is `ddd-review`, in another session.

## End

1. Write `.dd-dev/HANDOFF.md`: what was built, the behaviours made `active` and their tests, spikes written, choices
   and who made them, open questions and where each went, the test and validator results, and the next step
   (`ddd-review`, in a new session). No secrets. `init` ignores it through `.dd-dev/.gitignore`; check with
   `git check-ignore -v .dd-dev/HANDOFF.md`, and if it is not ignored, ask the user to restore `.dd-dev/.gitignore`
   or to add the line `.dd-dev/HANDOFF.md` to `.git/info/exclude` (this clone only) or to a `.gitignore` (for
   everyone); in Codex's sandbox the user adds it, because an agent there cannot write `.git/`.
2. Tell the user what was built and verified, what was not, and that the review runs in a separate session. Open a
   pull request only when the user asks; its description names the spec it builds, as `spec:<capability>`.
