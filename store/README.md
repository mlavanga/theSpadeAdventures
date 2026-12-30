# Pictures for Google Play and the App Store

`store/pictures.mjs` makes them all out of the running game: eight scenes in Italian, English and Spanish, in the six sizes that the stores want,
besides three wide pictures without words, and the icon for Google. Fingers play each scene in a hidden Chrome, the time of the forest stands still at the right moment, and that
moment is photographed in every size. Nothing is painted over.

```sh
node store/pictures.mjs --web dist/e2e --server target/release/thespade-server --out dist/store
```

- `--web`: the website **with the test hooks**. `cargo xtask e2e` builds it into `dist/e2e`; the one that is shipped does not have them.
- `--only google/en-US/phone,apple/it` makes only what has a path that begins like this, `--scene water` only this scene, `--help` says the rest.
- Everything takes half an hour on a busy laptop. A scene that fails is tried three times.
- At the end the script names every picture with its size and what is wrong with it: missing, left over from an earlier run, or not what a store
  takes. Then its exit code is 1.
- **Then look at the pictures**: `dist/store/sheets/` has all of a store and a language on one page. That folder is for you and not for the stores.

## Where they go

| Folder in `dist/store/` | Pixels | Play Console or App Store Connect |
|---|---|---|
| `google/<language>/phone/` | 1920 × 1080 | Store listing, *Phone screenshots* |
| `google/<language>/tablet/` | 2560 × 1440 | *7-inch* and *10-inch tablet screenshots*, both; anything but 16:9 is refused |
| `google/icon.png` | 512 × 512, 32 bits | *App icon* |
| `google/banner.png` | 1024 × 500 | *Feature graphic*, the same one for all languages |
| `apple/<language>/iphone/` | 2868 × 1320 | *iPhone*, the largest display (6.9") |
| `apple/<language>/iphone-medium/` | 2622 × 1206 | *iPhone*, the medium display (6.1" and 6.3"). Without them the page shows those of the large one there, pale and as "0 of 10" |
| `apple/<language>/ipad/` | 2752 × 2064 | *iPad*, 13" |
| `apple/<language>/mac/` | 2880 × 1800 | *Mac*, in the version for macOS. The display shows keys there, not buttons for the thumbs |
| `apple/header.png` | 3840 × 1646 | Tab *Header and Search Results*, *Header*: above the page of the app since iOS 27. The same one for all languages, but every language wants it uploaded |
| `apple/search.png` | 1920 × 1280 | The same tab, *Search Results*. That slot takes other sizes than the header: open it first |

The number at the beginning of a name is the order in the store. People see the first two or three.

## Another scene, another angle

`SCENES` at the top of the script has one entry for each scene: the saved game with which it begins, how to get to the moment, and where the camera
looks (`looks`: what is different on one of the screens). `DEVICES` says which scenes every screen shows and in which order. If a word of the menus or
a button has changed its place, the script says at that scene what it was waiting for.
