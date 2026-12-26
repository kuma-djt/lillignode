# How a change gets in

Every change lands by pull request, into the work branch (`next-0.5` now). A pull request with every check green, and nothing in it that waits for the owner, merges by itself. `main` holds what is released, or about to be.

## What a pull request says

```markdown
## Claims
- What the change does, in a person's words. Anchor: `the test, CI job or file that shows it`

## Not anchored yet
- Anything it does that no check shows yet.
```

A name in an anchor must exist in the change: a test's own name, a CI job, or a file such as `examples/close_check.rs`. It counts only if it can fail. So a fix also gets an entry in `checks/breaks.json`, where its check is run with the fix taken out and must fail (`checks/README.md`).

Small fixes that belong together share one pull request, since a full round of checks takes the better part of an hour.

## What holds a merge

- **The checks of the program**, on Windows, Linux and macOS: `ci.yml` and `browser-checks.yml`.
- **The pull request gate**, `pr-gate.yml`:
  - every claim names a check that exists;
  - every review comment is answered and marked resolved;
  - no added line puts a fix off, skips a test or turns a lint off (`[shortcuts]` in `gate.toml`);
  - a change to how it looks shows pictures;
  - every commit but a merge is signed off, and no text holds a private link or a path from somebody's machine;
  - into `main`: the version is new and its notes are written.

`checks/kitchen.sh` runs the parts that other projects share, from [agent-skills](https://github.com/kuma-djt/agent-skills), at one fixed commit.

## What waits for the owner

Green or not: how it looks; sign-in, keys and the page's door; when agents may hand work on without asking; what is promised about safety, the network or the licence; the rules, the checks and the workflows; the installer; a library; any `gate: allow`; and everything into `main`. The list is in `gate.toml`, and the gate names what it found. A pull request from another repository also waits.

## Merging

```
node checks/merge.mjs 12                    # merges, or says why not
node checks/merge.mjs 12 --owner-agreed     # after the owner said yes to number 12
```

It asks GitHub, not this machine, and then moves the branch forward to the very commit that was checked. If the branch has moved on, the pull request takes it in first (`git merge --signoff`) and is checked again.

## A release

1. One pull request from the work branch into `main`. It gives `Cargo.toml` the new version and adds `docs/releases/<version>.md`, the notes.
2. The owner agrees, and it merges. The work branch then follows: `git fetch origin && git push origin origin/main:refs/heads/next-0.5`.
3. `release.yml` builds the archives, installs each one, and makes a draft release with the files, their hashes and the notes.
4. The owner reads the draft and presses Publish. No workflow does that.
5. `release-check.yml` then fetches the release as a stranger would, checks every file, and runs the one-line installer on Windows and both kinds of Mac.

## When something gets through

Whatever a person or a later change finds that the checks let pass is closed with a check, not with a note to remember. A stop in `gate.toml` is taken away only when nothing has got through it for a while.
