---
name: ddd-decide
description: "Decision-Driven Development, step 2 of 5: turn a choice into an ADR. Drafts one ADR per decision in docs/adrs/ from .dd-dev/templates/adr.md as proposed, asks the user to decide, and records who decided. Also revises or supersedes an existing ADR. Use when a choice has a real alternative and reaches beyond one document, is a public interface or is hard to reverse."
---

<!-- Managed by dd-dev 0.0.2. An upgrade of dd-dev replaces this file; put your team's own rules in AGENTS.md. -->

# ddd-decide

This repository follows Decision-Driven Development (DDD, not Domain-Driven Design): decisions are recorded as ADRs,
specs build on accepted ADRs, and code builds on specs. The steps are `ddd-explore`, `ddd-decide` (this one),
`ddd-spec`, `ddd-build` and `ddd-review`.

## Start

1. Read `AGENTS.md`. Its rules apply throughout.
2. Read `.dd-dev/HANDOFF.md` if it exists, and check its claims against the repository before relying on them.
3. Read `docs/adrs/index.md`, and every ADR the choice touches.

## Do

1. **Work on a branch.** The base branch is the one the pull request will merge into, `main` unless the user says
   otherwise. Start this step on a new branch from it, unless the user says otherwise. Commit, push and open a pull
   request only when the user asks; the pull request holds only this step's work. Write its description from the
   repository's pull request template (`.github/pull_request_template.md`, or the one GitHub reads in this
   repository; with several in a `PULL_REQUEST_TEMPLATE/` folder, the one that fits the change): fill in each of its
   sections and pass the text with `gh pr create --body-file -`, never a description of another shape.
2. **List the choices** being made. A choice needs an ADR when it has a real alternative and reaches beyond one
   document, is a public interface or is hard to reverse. Others stay in the spec's Choices
   section as `spec-level:`.
3. **One decision per ADR**. Split a choice that bundles two.
4. **Research the options** before writing: the repository, official documentation, other tools. Test a claim
   about a tool when you can.
5. **Draft the ADR** from `.dd-dev/templates/adr.md`, with `status: proposed`:
   * ID `ADR-<scope>-NNNNN`: the next free number for the scope, counting `docs/adrs/`, `docs/adrs/superseded/` and
     `docs/adrs/rejected/`; never reuse a number. File `docs/adrs/<scope>-NNNNN-<slug>.md`.
   * Scope: the capability folder under `docs/specs/` the decision applies to, or `shared`.
   * `applies-to`: path globs of the files the decision governs; `["**"]` for the whole repository.
   * Decision Drivers; every real option in Considered Options; for every rejected option, its pros and at least
     one "Bad, because" line.
   * More Information: who proposed the decision and each part, and what you added without being asked.
   * `follows-from: [<ADR>]` in the front matter only when this ADR answers a question that an accepted ADR, its
     origin, left open; leave the key out otherwise. Never edit the origin to record it. The entries may change while
     the ADR is proposed, never after it is accepted. A supersede does not use the key: it names the old ADR in its
     Context.
   * `depends-on: [<ADR>, ...]` in the front matter, listing every ADR this decision rests on. Every ADR you mention
     in the decision text (Decision Outcome before its first sub-heading) must be listed; name the ADR it supersedes
     in Context, not in the decision text. Mention there only ADRs the decision rests on, and give reasons and history
     elsewhere. Also list a premise you state in Context when the decision would need review if that ADR were
     replaced.
6. **Ask the user** to decide, one question at a time, with your recommendation and its reasons. Never set
   `accepted` or `rejected` yourself. When the user decides, set the status, add the people
   who decided to `decision-makers`, and record in More Information who decided what. The Revisions line names them
   too: `* r1, <YYYY-MM-DD>, initial. Proposed by <who>; accepted by <who> on <YYYY-MM-DD>.` When the user rejects it,
   set `status: rejected` and move the file to `docs/adrs/rejected/`.
7. **Changing an existing decision** happens only in its own ADR:
   * The chosen option and the problem stay: edit the ADR, raise `revision` by one and add one Revisions line,
     `* rN, <YYYY-MM-DD>, <what changed>. Decided by <who>.`
   * The chosen option or the problem changes: write a new ADR, `proposed`, that names the old one in its Context.
     In the change where the user accepts the new one, set the old one's `status: superseded` and `superseded-by`,
     and move it to `docs/adrs/superseded/`; marking it earlier fails the validator.
   * A question about an accepted ADR that has options of its own is a new decision, not a revision: when it needs
     an ADR, a follow-up ADR with `follows-from`, in its own pull request; otherwise a `spec-level:` choice in the spec.
     When the user cannot decide a follow-up at once, its pull request may merge with it still proposed.
   * A change to the rule of an accepted ADR, by a revision that changes the rule or by a supersede, lists in its pull
     request the specs and documents that cite the ADR, and the ADRs that list it in `depends-on`. Draft the text of
     one issue that tracks moving them and put it in `.dd-dev/HANDOFF.md`, for the person who authored the pull
     request to open after merge. The specs move in their own `ddd-spec` step.
   * For each ADR that lists a superseded ADR in `depends-on` (DDV-REF-004), ask the user whether its decision still
     holds with the ADR in force: if it does, a revision replaces the entry and any mention in its decision text; if
     not, a revision that changes or removes the dependency, a supersede, or a follow-up ADR. Never replace the ID on
     your own.
8. Run `npx @decision-driven/dd-dev@0.0.2 index --write`, then
   `npx @decision-driven/dd-dev@0.0.2 validate`, and fix every error.

## Do not

* Write a spec or code that depends on the decision before the user has accepted it.
* Change a decision from another ADR, a spec or code.

## End

1. Write `.dd-dev/HANDOFF.md`: the ADRs written or changed and their status, who decided what, open questions and
   where each went, and the next step (`ddd-spec`). No secrets. `init` ignores it through `.dd-dev/.gitignore`; check
   with `git check-ignore -v .dd-dev/HANDOFF.md`, and if it is not ignored, ask the user to restore
   `.dd-dev/.gitignore` or to add the line `.dd-dev/HANDOFF.md` to `.git/info/exclude` (this clone only) or to a
   `.gitignore` (for everyone); in Codex's sandbox the user adds it, because an agent there cannot write `.git/`.
2. Tell the user what was decided, by whom, what is still proposed, and the next step. Open a pull request only when
   the user asks.
