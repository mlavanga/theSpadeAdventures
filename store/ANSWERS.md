# What the stores ask, and what to answer

For whoever creates the app in the Play Console or in App Store Connect. The texts to paste are in `google/<language>/` and `apple/<language>/` beside this file, the
pictures are made by the baton for the store (`dist/store/`, not in git). Everything here was looked up in the game on 27 December 2026; if the game changes, look again.
**These are the answers given in the Play Console that evening**, in its own words. Those for the App Store were given on 29 December.

**Address of the privacy page, for both stores:** <https://github.com/mlavanga/theSpadeAdventures/blob/main/store/PRIVACY.md>. Whoever wants another address or an e-mail
as contact changes that file.

## Google Play

| Question | Answer |
|---|---|
| Name of the package | `thespade.adventures.app`. The names `thespade.adventures` and `thespade.adventures.game` are used up by entries that are private for ever (`plan/batons/3-google-play.md`, *29 December*) |
| Who can see it | Everybody. *Advanced settings → Managed Google Play* has to say "Your app is publicly available on Google Play" before anything is uploaded |
| App or game, free or paid | Game, free. A free app can never be made a paid one |
| Category | Adventure |
| Sign-in details | No: nothing in the app is restricted |
| Ads | No, my app does not contain ads |
| Data safety: does your app collect or share any of the required user data types? | No. The app has no permission at all, not even for the internet |
| Advertising ID | No |
| Target age groups | 13–15, 16–17, 18 and over. Younger ones cannot be chosen: the game is rated *Teen* in North America |
| Government app, financial features, health | No, none of them |
| Pictures made with AI | The icon only: an AI has drawn it. Pictures and banner are photographs of the running game |
| Google Play Games on PC | Opted out: nobody has tried the app there, and there is a package for Windows. Google opts every game in by itself |
| Automatic protection, *App optimization*, *Play as you Download*, *Sidekick* | Off, all four: each of them changes the app after it was tried, or puts something of Google into it. A new app begins with some of them switched on |
| Trader (law of the European Union) | Yes: the owner says that the game is published as part of a business (27 December 2026) |
| Purchases | None |
| Signing | Google makes a key of its own (decision of the owner, 27 December 2026). The key of the game only signs what is uploaded. So the app from Google Play cannot replace the one from GitHub. With a package name of its own it lies beside it, with saved games of its own |

**Rating of the content (IARC), category "Game":**

| Question | Answer |
|---|---|
| Violence against people | Yes, for Google means everybody who looks like a human, and the heroes are struck. In a fantastical setting, not childlike, reactions unrealistic, often seen from close up, no blood, no war, nobody innocent, fierce sounds |
| Violence against anything else | Yes: creatures, animals (jaguars of shadow, spiders) and machines, with fantasy weapons and magic. The other answers are the same, and they do not behave like humans |
| Gory images, blood without violence | No. No creature bleeds. The edge of the picture turns red while the hero is hurt |
| Fear | Scary elements, often: large spiders and trolls that roar. No horrifying ones |
| Sexuality, gambling, language, controlled substances, crude humour | None. The vials hold the sap of a tree |
| Purchases, prizes, NFTs; do players talk with each other or share where they are? | No |

What came out: 12 in Europe (PEGI, USK), in Brazil, South Korea and the rest of the world, *Teen* in North America, 15 in Indonesia, 16 in Saudi Arabia, *Mature* in Australia.

## App Store

| Question | Answer |
|---|---|
| Bundle ID | `thespade.adventures`, for ever |
| Category | Games: Adventure; second one: Role Playing |
| Price | Free |
| App Privacy | Data Not Collected |
| Age rating | Cartoon or Fantasy Violence: frequent. **Guns or Other Weapons: frequent**, because for Apple swords and knives count. Horror or Fear Themes: infrequent. Everything else: none. No web access, no chat, no user content, no gambling, no advertising. *Shared Location*, *Social Media Disabled for Users Under 13* and *Dating and Relationships*, which are new: no. What comes out: 13+, 12+ in Korea, 16+ in Brazil and Vietnam |
| Encryption | None. The app does not use the network (`ITSAppUsesNonExemptEncryption` is `NO` in it) |
| Content rights | It contains content of others and has the rights: `assets/LICENSES.md` (CC0 and SIL Open Font License) |
| Trader in the European Union | Yes, as with Google |
| Where | Everywhere but in China mainland, which wants papers of its own |
| *iPhone and iPad Apps on Apple Silicon Macs*, *Apple Vision Pro* | Both off: nobody has tried the app there, and the Mac gets an app of its own |
| Release | By itself after the review (decision of the owner, 29 December 2026) |
| Pictures | Real ones for each screen and each language, the same scenes as in Google Play. Pictures of an iPhone with black bars around them are refused for the iPad. No video: there is none in Google Play either |
| Header and search results | `header.png` and `search.png`, in every language (`README.md` beside this file) |
| Sign-in for the reviewer | Not needed |
| Notes for the reviewer | `apple/review.txt` for iPhone and iPad, `apple/review-mac.txt` for the Mac: the seven answers that Apple wants of every new app |
| Attachment for the reviewer | A recording from a real device: plan/batons/4-app-store.md, *State*. It is not in git |

The version for macOS is a page of its own in the same entry. Name, subtitle, category, price, privacy and age count for both; its description is `description-mac.txt`, because nobody plays with the
fingers there, and everything else is the same text.
