# What the stores ask, and what to answer

For whoever creates the app in the Play Console or in App Store Connect. The texts to paste are in `google/<language>/` and `apple/<language>/` beside this file, the
pictures are made by the baton for the store (`dist/store/`, not in git). Everything here was looked up in the game on 27 December 2026; if the game changes, look again.

**Address of the privacy page, for both stores:** <https://github.com/mlavanga/theSpadeAdventures/blob/main/store/PRIVACY.md>. Whoever wants another address or an e-mail
as contact changes that file.

## Google Play

| Question | Answer |
|---|---|
| Name of the package | `thespade.adventures`, for ever |
| App or game, free or paid | Game, free. A free app can never be made a paid one |
| Category | Adventure |
| App access | All functionality is available without special access |
| Ads | No, my app does not contain ads |
| Data safety: does your app collect or share any of the required user data types? | No |
| Target age groups | 13–15, 16–17, 18 and over. With younger ones the rules for families come on top |
| Government app, financial features, health, news | No, none of them |
| Purchases | None |
| Signing | *Use a different key* → *Export and upload a key from Java keystore*: the key of the owner, the same as for the `.apk` on GitHub |

**Rating of the content (IARC), category "Game":**

| Question | Answer |
|---|---|
| Violence | Yes: the hero fights fantasy creatures, animals and machines with fantasy weapons and magic |
| Blood | No creature bleeds. The edge of the picture turns red while the hero is hurt |
| Violence against people | No. The hero falls and gets up again at an altar |
| Fear | Large spiders and trolls; nothing is meant to frighten |
| Sex, nudity, coarse language, drugs, alcohol, tobacco, gambling | None |
| Do players talk with each other, share where they are, buy anything? | No |

## App Store

| Question | Answer |
|---|---|
| Bundle ID | `thespade.adventures`, for ever |
| Category | Games: Adventure; second one: Role Playing |
| Price | Free |
| App Privacy | Data Not Collected |
| Age rating | Cartoon or Fantasy Violence: frequent. Horror or Fear Themes: infrequent. Everything else: none. No web access, no chat, no user content, no gambling |
| Encryption | None. The app does not use the network (`ITSAppUsesNonExemptEncryption` is `NO` in it) |
| Content rights | It contains content of others and has the rights: `assets/LICENSES.md` (CC0 and SIL Open Font License) |
| Trader in the European Union | The holder of the account decides that. A free game without advertising by a private person is usually no trade |
| Sign-in for the reviewer | Not needed |
| Notes for the reviewer | "The game starts without an account. Tap to start, New Game, choose a hero, Easy. The first fight: follow the golden marker on the compass, about one minute." |
