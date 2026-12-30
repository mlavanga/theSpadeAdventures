# Batons: what is still to do, ready for an agent with an empty context

Written on 26 December 2026, brought up to date on 27 December, when version 1.0.0 was finished, by the orchestrator of the full game. Each baton is one package of work with everything
that somebody needs who has seen nothing of it before. Whoever finishes something writes it into the *State* of the baton and commits it.

## For the owner: how to start with a clean context

1. Nothing runs any more. Batons 1 and 2 are done; 3, 4 and 5 wait for somebody or something: each says in its *State* for what.
2. Type `/clear`, or open a new terminal: `cd /home/mea/Documents/amazing_game/artifacts/wt; claude`
3. Check `/model` (Opus 5.6) and `/effort` (max), then paste:

   > Read plan/batons/README.md and go on with the work: you are the orchestrator. The Ubuntu laptop is on (or: the Play Console is open in Chrome; or: this is what the
   > developer of the stores says: …). Take the baton that waited for it, give parts to helpers where they can work side by side (at most four at once), and stop when it is done.

   For one package only: *Read plan/batons/README.md, then do baton 2.*

## The batons

| # | Baton | Needs | What it writes | Time of an agent, with builds and tests | State |
|---|---|---|---|---|---|
| 1 | [Finish the full game](1-finish-the-full-game.md): last play-through, gates, evidence, judges, repairs, speed, packages, report | nothing | everything, but only small repairs | 8 to 10 h | **done** on 27 December: versions 1.0.0 and 1.0.1, `docs/FINAL_REPORT.md` |
| 2 | [Italian, English, Spanish](2-three-languages.md) | the last helper of the run (Q1) has finished, because it owns the texts | `crates/i18n`, `assets/i18n`, `crates/ui`, `crates/hud`, one field in `crates/core`, `web/` | 4 to 5 h | **done** on 27 December |
| 3 | [Google Play and releases on GitHub](3-google-play.md): bundle, Android 16, the key, texts and pictures for the store | nothing for the bundle, baton 2 for texts and pictures | `xtask/src/android.rs`, `xtask/package/android`, `crates/app/src/android*`, `store/google` | 3 to 4 h | version 1.0.1 is a release on GitHub (`.apk`, Linux, Windows). **Public on Google Play since 29 December, 22:47** (`thespade.adventures.app`); the old private one is unpublished. See the *State* of the baton |
| 4 | [App Store](4-app-store.md): the game on iPhone and iPad | nothing: GitHub's Macs are free for a public repository, and the owner has said yes | `bins/thespade-ios` (new), `crates/app/src/ios*` (new), `xtask/package/ios`, `store/apple` | 3 to 4 h here, then 1 to 2 days with GitHub's Macs and a device | **with Apple for review again since 30 December, 11:25**, public by itself after that. The app for the **Mac App Store** is prepared and tried, and waits for its signature |
| 5 | [Second laptop, and tidying up](5-second-laptop-and-tidying-up.md) | the laptop is in the home network; tidying up comes last of all | nothing in the code | 1 h | waits for the Ubuntu laptop |

**Decided by the owner,** 26 December, 23:40: the game is **free**, the package name is **`thespade.adventures`** for ever (on Google Play since 29 December another one, because this one is used up there), the stores get it through the account of a developer who already has one with Google
and Apple, and the public repository offers the `.apk` as a release.
27 December, 16:05: **GitHub's computers may be used "only if they are free"** (for a public repository the standard ones are; labels with `-large` or `-xlarge` cost money), and **the app for Android is to be published in the
Play Console that is open in the owner's own browser**. 16:09: the packages for **Linux and Windows go into the releases** as well. 21:30: the owner agrees to Google's declarations, **Google makes a key of its own**, the app becomes public by itself after the review, and
the package for the Mac does not go into the releases (changed on 30 December, see below). 22:50 and later: the game is published as part of a **business**; Safari is left for later; the **keys of Apple come to GitHub as secrets**
(baton 4, *Signing and TestFlight*). Whether there will be an iPhone is open.
29 December: Google Play gets **a new entry under a new package name**, and once that is with Google, the private one is **unpublished**; the trials on **GitHub's Macs go on**, and Safari with them (`docs/BACKLOG.md`, last row). 21:15: the owner
**agrees to submit the app for iPhone and iPad and the one for the Mac to Apple** in App Store Connect; each becomes public by itself after the review.
30 December: **the package for macOS and the app for iPhone and iPad go into the releases on GitHub as well**, the latter unsigned (`TheSpade-ios-unsigned.ipa`). So a release has five files.

**After a change of the game** the way is always the same: gates on the frozen copy → a play-through in the browser and one by touch → a higher version in `Cargo.toml` → packages from that one
commit → their trials → `main` to GitHub → release (`artifacts/full/releases/publish.sh`) → `deliver.sh`. Google and Apple want a higher number with every upload; it comes from the version.

## Rules of the owner that hold for everybody

- `videogame_specs.md` is never changed. New wishes of the owner are decisions in `docs/adr/`.
- **Publishing:** the repository `git@github.com:mlavanga/theSpadeAdventures.git` is **public**: everything that is pushed can be read by everybody. Only the branch `main` goes there, and
  only states that have passed the gates. The owner wants **releases with the `.apk` and the packages for Linux and Windows** there (`gh` is signed in): only what has passed its trials, see baton 3, part D. No other branches.
  **Google Play** only in the owner's own browser, only in the tab of the console, and only as far as the owner has said. **Apple** gets nothing before the developer has given keys and the owner a yes.
- **Network:** crates.io, rustup, npm, the CC0 sources named in `assets/LICENSES.md`, the Android tools of Google, ssh to the second laptop, GitHub for `main`, the releases and
  the workflows, and the Play Console in the owner's browser. Nothing else.
- **sudo** only for the system packages of the toolchain (plan, section 4.4). Nothing else is installed system-wide.
- **The owner's phone** was lent for one hour, and that hour is over. Never connect to it. `adb` always with `-s emulator-5554`, never `adb -e`: that once reached the
  owner's real phone over Wi-Fi.
- **The owner's saved game** in `~/.local/share/thespade-adventures` is never touched. `tools/invisible.sh` has a folder of its own; anywhere else start the program with
  `THESPADE_STORAGE_FOLDER=<a folder of yours>`. One trial once saved over it.
- **The second laptop** gets finished packages and a quick look, no build tools and no long tests.
- **Privacy:** no name, no e-mail address, no address of the home network and no other person in anything that leaves this laptop (pushed files, release notes, store texts, web pages, packages,
  requests to services).
- **Helpers:** Opus 5.6 (they inherit the model), max effort, at most four at the same time. More overloaded the laptop and used up the weekly limit.
- **Lean steps.** No test and no measurement that cannot change a decision. Short, plain progress reports. Never save time by leaving out a check that counts.
- Stop and ask only for what nobody else can decide (plan, section 8.8).
- Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. Add files by name, never `git add -A`: the owner's file `32839` in the main folder and
  `artifacts/` do not belong into git.

## Where everything is

| What | Where |
|---|---|
| The owner's folder, branch `main`. Never work in it. It only moves by `git -C /home/mea/Documents/amazing_game merge --ff-only full-game` | `/home/mea/Documents/amazing_game` |
| **Here the work happens**: a git worktree on the branch `full-game` | `/home/mea/Documents/amazing_game/artifacts/wt` |
| Rules for every agent, shell traps, commands | `CLAUDE.md` |
| State, decisions, known defects | `docs/STATUS.md`, `docs/adr/`, `docs/BACKLOG.md` |
| How the code is built and where the next thing goes | `docs/ARCHITECTURE.md` |
| What builders of the full game have to know | `docs/workflow/full/README.md` |
| The requirements against what exists | `docs/SPEC_COMPLIANCE.md`, `docs/FINAL_REPORT.md` |
| Packages for the owner, and the page that explains building and publishing | `/home/mea/Documents/amazing_game/dist/`, there `BUILD_AND_PUBLISH.md` (not in git) |

## Tools on this laptop

They lie in `artifacts/`, which git ignores: they exist only here. All paths from the worktree.

| Goal | Command |
|---|---|
| Quick gates on a copy that nobody changes, about 20 min, in the background | `artifacts/full/tools/freeze.sh artifacts/full/app/tree; ( . ~/.cargo/env; cd artifacts/full/app/tree; nice cargo xtask ci --quick > ../gates.txt 2>&1; echo "exit $?" )`. `freeze.sh` brings the copy to HEAD and **throws away changes made only there** |
| Which copy owns a build folder (call it first whenever two copies share one) | `artifacts/full/tools/own.sh <tree> <build folder>` |
| A page and a desktop program with test hooks | `artifacts/full/app/web.sh <name>` → `artifacts/full/app/pages/<name>`; `cargo build --release -p thespade --features testhooks`, then **copy the program out of `target`** |
| The app for phones, for the emulator | `artifacts/full/app/build.sh <name>`, with `--emulator` for the virtual phone → `artifacts/full/app/tree/dist/` |
| The package for Linux | `artifacts/full/app/build-linux.sh <folder>` |
| Is everything in a package new, and does it hold the data of HEAD? | `artifacts/full/tools/newest.py`, `inside.py`, `wasm-size.py` (the web program may have 18 MB packed, ADR-001) |
| Trial of the app on the virtual phone | `artifacts/full/app/try.sh <apk> <name> [1440x3120 500]` |
| Everything by touch | `tools/invisible.sh node e2e/touch/play.mjs --screen phone,tablet,small --web <page> --server target/release/thespade-server --out <folder>`; the app: `e2e/touch/emulator.sh node e2e/touch/play.mjs --app <apk with hooks> --screen phone --out <folder>` |
| Pictures of the whole game without a window | `cargo build -p thespade --example sight`, then `target/debug/examples/sight <folder> <hero> "name=x,z>lookx,lookz" …` |
| Quick gates on the frozen copy, then `main` to GitHub by itself | `artifacts/full/app/gates-push.sh`. If only papers, workflows, scripts and texts of the stores differ from a commit that has passed them all: `artifacts/full/app/papers-push.sh <that commit>`, 2 minutes |
| Try finished packages on a Windows computer and a Mac of GitHub | `gh workflow run try.yml --repo mlavanga/theSpadeAdventures --ref main -f release=v1.0.1` (or `-f run=<a run of ci.yml>`), `-f system=windows` for one of them, `-f witness=safari` to learn why a browser on the Mac shows nothing; then `python3 -I artifacts/full/ios/github/job.py <run> <part of the job's name> <absolute folder>` waits, asks again if no computer was free, and fetches pictures and log |
| All evidence for judges (24 jobs, 77 minutes), and sheets of all pictures | `artifacts/full/evidence/collect.sh <folder> <page with hooks> <program with hooks>`, then `python3 -I artifacts/full/evidence/sheets.py <folder>` |
| Bring packages to the owner | `artifacts/full/node/final/deliver.sh here`, `there`, `compare` (takes them from `artifacts/full/node/final/out/`) |

Two build folders exist: `target` in the worktree, and the `target` of the main folder, which belongs to the frozen copy. Two cargo commands at the same time need two of
them (`docs/workflow/full/README.md` says how to make a third one, `.target-2`). The app has one of its own (`artifacts/full/android/target`), checks for other systems use `target/cross`.

## Traps that cost hours

- `cd folder && command` skips the command on this laptop. Use absolute paths, or `( cd folder; command )`.
- Pure crates and engine crates in one cargo command compile the engine again (`xtask/src/deps.rs` lists them).
- Two copies of the tree with one build folder silently mix old code, texts and data. Always `own.sh` first.
- More than two programs that draw at the same time make the kernel reset the graphics chip. More than one emulator does not fit into the memory.
- The picture in Chrome has little reserve (`docs/FINAL_REPORT.md` has the last official measurement). Whoever adds something saves as much elsewhere.
- Workflow helpers cannot be sent messages. Leave notes for them in `docs/workflow/full/README.md`.
