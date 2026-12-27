# Baton 5: the second laptop, and tidying up

## A. The second laptop

**Goal.** The owner wants exactly the same app, desktop program and server on both laptops.

**State.** Ubuntu 22.04 in the home network, folder `~/Documents/theSpadeAdventures/dist`. Its address is the line `HOST=` of `artifacts/full/node/final/deliver.sh` (not here, because this
repository is public). It has been offline since 11:52 on 26 December. It still holds the app of 11:04 and
the Linux package of the base game. The error *GLIBC_2.39 not found* that the owner saw there is repaired in the packages since noon (they ask for nothing above 2.34), but nobody has seen the
new package run there.

**Steps**

1. Does it answer? `ssh -o BatchMode=yes -o ConnectTimeout=8 <HOST> true`. If not, ask the owner to switch it on. Do not search the network for it.
2. `artifacts/full/node/final/deliver.sh there` copies the packages and compares every file. It stops if the game is running there.
3. A quick look, nothing more: unpack into `/tmp/thespade-check` over there, `check.py` (server) and `window.py` (window) from `artifacts/full/node/final/`, with a storage folder of
   their own, look for a message about GLIBC, then remove the folder.
4. A trial of the morning may have left a saved game in `~/.local/share/thespade-adventures` over there. Only look at it and tell the owner. Never change or delete it.
5. Correct the line "Second laptop" in `docs/STATUS.md`, commit, push.

## B. Tidying up (last of all, after the final report)

Build leftovers in the worktree that nobody needs any more. Look at each before you delete it:

`.target-2`; the worktrees `artifacts/full/lang` and `artifacts/full/ios/tree` once their branches are joined (`git worktree remove`); in `artifacts/full/`: `android/bundle-trial`, `android/target`, `android/avd`, `N1`, `M2/try`, `T4`, `W7/bin`, `W7/libs`, `E16/balance-now`, `E16/repair/balance`, `E16/weapons/balance-*`, `K4`, `join/unpacked`,
`app/{pages,evening,keys,life,spot,tour-evening*,split,pause,blows,blows2,shade,ladder,target-xtask}`, `hooks`, `E6/work`, `E7/work`, `E4/before/enemies-old`, `F2/frozen`; also `artifacts/straight`, `artifacts/linux-quiet/pack`,
`artifacts/phone/wrap/stage`, `target/x86_64-pc-windows-gnu`.

- **Links first:** `artifacts/full/app/tree/target`, `artifacts/full/app/tree/e2e/node_modules` and `artifacts/full/K10/src/target` point to folders that are still needed. Remove the
  link itself before you delete the folder around it.
- `artifacts/full/E16/after` stays: its deletion was refused once.
- **`artifacts/keys` of the main folder is not a leftover:** it holds the key with which the app is signed. Whoever deletes it ends all updates of the app.
- Keep `artifacts/full/evidence`, all `INDEX.md`, and the pictures that the reports name.
- At the very end, and only if the owner agrees: `git worktree remove artifacts/wt`, the branch `full-game`, `refs/backup/*`. The tools of the batons go with it.
