# Working on CabBridge

For everyone who changes this repository, by hand or with an AI tool. If `AGENTS.local.md` exists, read it too: it holds
the notes of this computer.

## Where things are

`crates/` has the app, the bridge to the game, the firmware for the Pico, the website and the tools,
`profiles/` the vehicles, `hardware/` the desk. The [software chapter](docs/7-software.mdx#folders-and-commands) lists
every folder and command.

## Before you start

- Open an [issue](https://github.com/ablasik/cab-bridge/issues) first for a new feature, a change of the protocol or
  anything in `hardware/`. A fix can come straight as a pull request.
- What the driver sees, hears or feels at the lever is a decision of the author: ask in the issue.
- Tests in the game or on a real desk help most. Say which board, which vehicle and which version you used.

## Checks

```bash
git config core.hooksPath .githooks  # once: every commit then formats its Markdown

cargo tool check          # format, lints, licences and all tests
cargo tool virtual-desk   # firmware, app and a fake game together
make firmware             # only after a change of the firmware, installs the Pico SDK: docs/7-software.mdx
```

You need [Rust](https://rustup.rs) and `cargo install --locked cargo-deny`.
Linux also needs `pkg-config` and `libudev-dev`. GitHub runs the same checks on Linux for every
pull request. CodeRabbit reviews by itself only from 10 stars on. Until then ask it with the
comment `@coderabbitai review`. Its rules are in `.coderabbit.yaml`.

## Rules of the code

- Every warning is an error. No `unwrap`, `expect` or `panic` outside of tests, no tuple in place of a type.
- A fix comes with a test that fails without it. A test must not depend on how fast the computer is.
- Safety comes first: after a lost connection, a fault or a restart a lever gives no power before it was at zero, and
  the emergency brake always works. This holds on every way to the game: levers, buttons, functions on the screen of
  the desk and what the app sends by itself. It holds for every vehicle, also for one without a lever for the function.
- A message to the game can be refused, because the queue is full. What counts as sent, held or released changes only
  after it went out, and a zero, a release or a brake that was refused goes out later. Right after a
  connect the state of a button is only remembered, unless it is an emergency brake, the game still has it as pressed or may not
  have heard its release.
- No new dependency for a few lines. New ones come from crates.io in their newest stable version. Run
  `cargo tool licenses` after every change of a dependency.
- The texts of the window are English in the code and Polish in `crates/app/locales/pl.json`.
- Interactions in the pages of the desk go through htmx, without scripts of their own.
- Tools are written in Rust and run with `cargo tool`. No Python and no Node.

## Rules of the hardware and the documents

- The KiCad projects in `hardware/platform/pcb/kicad/` are the source of the boards. Change them in KiCad, never as text,
  and read the [rules for the boards](docs/5-electronics.mdx#rules-for-the-boards) before.
- Do not edit what a command writes: Gerber files, `docs/tables.json`, the licence lists, the schemas.
- Do not add models or data sheets from makers who do not allow them to be passed on.
- All documentation is in the chapters of `docs/`, in English. Change them together with the code.

## Commits and pull requests

[Conventional Commits](https://www.conventionalcommits.org), in the imperative and in lower case:

```text
fix(bridge): drop old presses when the app was kept from reading
```

- Types: `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `build`, `ci`, `chore`. A `!` marks a change that breaks something for users.
- Scopes, when one fits: `app`, `bridge`, `firmware`, `haptics`, `scene`, `site`, `tools`, `pcb`, `hardware`, `profiles`.
- The body says why, when the title does not.
- One subject for each pull request. Its title has the same form, because it becomes the commit on `master`.
- The [template](.github/pull_request_template.md) asks why, what, what breaks, what you tested and what you did not, and where the risk is.

### Review

- Every pull request gets an internal code review before the merge: `/code-review medium <number>` in a session that did not
  write the change. The review only reads. It never builds or runs the code of the pull request. The author of the project
  runs it and publishes the result, also for the pull requests of others.
- The result is public, also when nothing was found: a review comment on the pull request, always in the shape below.
  `github-actions[bot]` publishes it, and the answers in the threads too.
- What the change causes is fixed in the same pull request. On changed lines the finding is also a comment there, with a
  suggested change where that is possible. The thread is answered with the commit that fixes it, or with the reason why not,
  and resolved.
- A fault that was there before the change gets a pull request or an issue of its own.
- A new commit needs a re-review of what changed since the last one, and so does a finding that was settled without a commit.
  When `git range-diff` shows the same patches after a rebase, the re-review says so and repeats the verdict.
- The merge waits for green CI and a clean verdict on the last commit: every finding is fixed, rejected or moved.

```text
Automated internal code review at <commit>.
(later: Automated internal re-review at <commit>, over <earlier commit>.)
Read: <the diff and the files read beside it>. Not checked: <what was not read, built or tried>.

**Checked** <what was looked at closely and is in order>

**Fixed** (only when there were earlier findings)
- <finding>: <commit, and where the cause is gone>.

**Rejected** (only when there are some)
- <finding>: <why>.

**Moved** (only faults that were there before)
- <fault>: <its pull request or issue>.

**Findings** ("None." when there are none)
- 🔴 critical, 🟠 major, 🟡 minor: <file and line, what goes wrong, the fix>.

**Verdict:** Changes needed: <findings>. Or: Clean at <commit>. CI: <green, running or failed>.
```

```bash
# review.json: {"commit_id": "<full hash>", "body": "<the text above>", "comments": [{"path": "", "line": 1, "body": ""}]}
gh workflow run review.yml -f pr=<number> -F review=@review.json
# replies.json: [{"comment_id": 1, "body": "Fixed in <commit>."}]
gh workflow run review.yml -f pr=<number> -F replies=@replies.json
```

## Licence

Your changes come under the licence of the folder: [MIT](LICENSE), and [CC BY-NC-SA 4.0](LICENSE-HARDWARE) in `hardware/`.
For the desk you also agree that the author may use them commercially. Your name stays with them.

Releases are made by the author, see [Release](docs/7-software.mdx#release).
