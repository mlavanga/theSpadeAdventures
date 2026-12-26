# Baton 1: finish the full game

**Goal.** The full game (forest with five zones, village and quests, six enemies, three lords, journeys, water, touch, app) is played from start to end by a script,
judged by independent agents, repaired, measured, packed for every system, tagged locally and reported to the owner.

**Read first:** `plan/batons/README.md`, `CLAUDE.md`, `docs/STATUS.md`, `docs/workflow/full/README.md`, `docs/BACKLOG.md`.

## State

| Part | State, 26 December, shortly before midnight |
|---|---|
| Everything that was promised for the full game | built, reviewed, repaired, on the branch `full-game` |
| Fights weighed again (E16), blows on Difficile ×1.08, stronger sickle and blades | done and tested; look with `git log` whether it is committed |
| Bones in the Radura delle Ossa | done; pictures in `artifacts/full/bones/`; look with `git log` whether they are committed |
| **Q1**, the last helper of the run `wf_dd389d01-e29` (script `artifacts/full/runs/day-26-c.js`, list `docs/workflow/full/day-26-c.json`) | at work since 22:57 on 26 December: new steps *villaggio, mappa, scheda, viaggio, tasti, signore, ripresa* for the playing script, tests of the whole program, a check of `GUIDA.md` and the texts. A review and a repair follow by themselves |
| `main` | the state of noon, 26 December (`d7fc0a6`). Everything since then is only on `full-game` and not pushed |
| `dist/` of this laptop | the packages of noon |

**If the run was stopped before Q1 had finished:** its files are in the worktree (`git status`), its trials in `artifacts/full/Q1/`. Read what is there, then go on by hand:
`tools/invisible.sh node e2e/play.mjs --help` shows the steps. In the same Claude session the run can also be taken up again:
`Workflow({scriptPath: "/home/mea/Documents/amazing_game/artifacts/wt/artifacts/full/runs/day-26-c.js", resumeFromRunId: "wf_dd389d01-e29"})`. Do not change the script before that.

## Steps

1. **Join.** Read the report of Q1, look at its pictures, run its tests, commit with explicit paths (`bins/thespade/tests`, `e2e/play*`, `e2e/speed.mjs`, `GUIDA.md`,
   `assets/i18n/it`).
2. **Gates** on the frozen copy (command in the README of the batons). On 26 December two of 144 steps failed, both are repaired: a formatted line in
   `bins/thespade-server/tests/server.rs`, and a test that waited a fixed 700 ms (`e2e/tests/costs.test.mjs`).
3. **Green?** `git -C /home/mea/Documents/amazing_game merge --ff-only full-game`, then `git -C /home/mea/Documents/amazing_game push -q origin main`.
4. **Packages for in between**, so that the owner finds the game of the evening: `build.sh`, `build-linux.sh`, look into them with `newest.py`, `inside.py` and `wasm-size.py`, try the app on
   the virtual phone at two sizes, then `deliver.sh here`.
5. **Batons 2 and 3** (languages, bundle) may come in here, so that the judges see the final state.
6. **Evidence:** page and desktop program with hooks from one commit, then `collect.sh` (17 jobs, two at a time, about an hour). Look at every picture sheet yourself. Fill in
   `artifacts/full/evidence/INDEX.draft.md`; the model for it is `/home/mea/Documents/amazing_game/artifacts/B/round-2/INDEX.md`.
7. **Judges:** `Workflow({scriptPath: "docs/workflow/thespade-milestone.js", args: {milestone: "M7", integrated: true, evidence: {dir, report}, maxParallel: 4, maxVerifyRounds: 2,
   lenses: ["functional-spec", "player-experience", "platforms", "phone-and-tablet", "performance", "visual-realism", "italian-language", "code-architecture",
   "robustness-security", "originality-licensing"], note}})`. The owner has allowed workflows for this project. Take the script as it is: every `agent()` has effort max.
8. **Repair** blockers and majors, at most two rounds. Everything else goes to `docs/BACKLOG.md`.
9. **Speed**, alone on the real screen, on mains power and a cooled laptop (15 minutes without a build): `cargo xtask bench`. Limits: Chrome ≥ 55 pictures a second, 95 % ≤ 22 ms,
   99 % ≤ 33 ms, title ≤ 20 s with an empty cache and ≤ 8 s with a full one. Compare with `artifacts/full/S1/noon.json` and `artifacts/full/S1/speed-cool`. Measure a flood, a fight against a lord and
   the ranks III of Pioggia and EMP as well, and `sent` (350 kB a picture in `graphics.ron`), which nobody has timed yet. Firefox once more.
10. **Final packages from one commit:** Android, Linux with server and website, Windows (`cargo xtask dist --archive --target x86_64-pc-windows-gnu`; the one in `dist/` is still
    the base game), `cargo xtask platforms` for the rest. Try each, then `deliver.sh`.
11. **Papers:** `docs/SPEC_COMPLIANCE.md` (P6, S1 and S6 wait for steps 6 and 9), `docs/FINAL_REPORT.md` from `artifacts/full/evidence/FINAL_REPORT.draft.md` (fill in every `[[…]]`), the
    table "What has been tried" in `README.md` (still from 24 December; "Over the network the game is 16 MB" is now about 17), `docs/BACKLOG.md`, `docs/STATUS.md`. Tag `v1.0.0-rc1`,
    local only. Push `main`.

## What the final report has to say to the owner

- How to start each version, what was tried and what not (no judgement by real ears and hands, no tablet, no phone with another graphics chip, no Mac).
- What was left for later: the list in `docs/STATUS.md`.
- **The accident with the saved game:** on 26 December a trial of the orchestrator saved over the owner's desktop game. It was brought back from its backup (25 December, 23:32, Ambra,
  level 1). Copies: `artifacts/full/node/final/desktop-save-after-trial/`. The causes are repaired.
- Tips: KDE slows the pointer of a trackpad while somebody types (System Settings → Touchpad); KDE's file indexer uses about 1 GB and a fifth of a processor because of the
  many build files (System Settings → Search: leave out the project folder); on Ubuntu `sudo ufw allow 8080/tcp` lets other devices reach the server.
- What was changed on this laptop: 38 Fedora packages, rustup in the shell profiles, Android SDK (7.4 GB) in `~/Android`, about 4 GB of crash dumps in `/var/lib/systemd/coredump`
  (`sudo coredumpctl` lists them), the Gmail address in the commits.
- The file `32839` in the main folder is the output of an `adb pair` of the owner. Nobody touches it.

## Done when

All gates green on the tagged commit, no open blocker or major, the limits of step 9 met or the gap reported honestly, the same files on both laptops (or baton 5 still waiting for the
second one), `main` pushed, report delivered.

## Small things if time is left

The ring of far trees compared in Chrome · the Tana dei Ragni is rather dark · the leaves turn yellowish in full sun · `looks.menu` for the far map in `hero.ron`, if the title stutters ·
`--mover touch` as default in `e2e/touch/phone.mjs`.
