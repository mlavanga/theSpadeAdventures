# Story and notices (crates/story). When they appear stands in assets/data/story.ron.
# Every notice can use { $livello }, { $semi }, { $nome } (of the hero) and { $salva }: "no" if this version cannot save the game.

storia-inizio = The Heart of the Forest is fading.
storia-compito = Find the three Ancient Seeds and return them to the Great Ceiba.
storia-primo-seme = The first Ancient Seed pulses in your hands. The forest listens.
storia-secondo-seme = Two Ancient Seeds. The roots of the Great Ceiba are stirring.
storia-terzo-seme = You have all three Ancient Seeds. Take them to the Great Ceiba!
storia-cuore = The Heart of the Forest burns again!
storia-grazie = The forest thanks you: you will always have a home here.

# The three Lords: what the forest says to whoever comes near for the first time, and what it says when they have fallen. When and where stands
# in assets/data/quests.ron. Whoever runs reads fast: at most 100 characters.
storia-signori-mirta = Mirta has something to ask you, next time you're in the village.
storia-mapinguari-prima-1 = A smell of fur and rotting leaves: this is Mapinguari country.
storia-mapinguari-prima-2 = He has two mouths. When the one on his belly gapes, step aside: then it's your turn.
storia-mapinguari-dopo-1 = The second mouth closed first. Then, slowly, the eye.
storia-mapinguari-dopo-2 = With the first rain, grass will grow in the Glade again.
storia-colosso-prima-1 = Nothing but stumps, side by side. In their midst an engine idles, waiting.
storia-colosso-prima-2 = Once the Colossus charges, it can't stop. Let it find a tree trunk where you just stood.
storia-colosso-dopo-1 = The saw slows, screeches, stops. One last puff of smoke, and then silence.
storia-colosso-dopo-2 = Even a stump can put out a new shoot. Now it will have the time.
storia-re-prima-1 = The frogs go quiet. From the Mud Throne, someone is watching.
storia-re-prima-2 = If the King raises his arms, get away: the earth will shake. Right after, he's defenseless.
storia-re-dopo-1 = The crown sinks into the mud and is nothing but roots again.
storia-re-dopo-2 = One frog gives it a try. Then another. Then all of them together.
storia-signori-caduti = No Lord rules the forest anymore. Back in the village, Mirta is waiting for the news.

avviso-altare = { $salva ->
    [no] The Altar heals your wounds and refills your vials of Sap.
   *[si] The Altar heals your wounds, refills your vials of Sap, and saves the game.
}
avviso-campana = You have found the village bell!
avviso-linfa-finita = Your vials of Sap are empty. The Altars refill them.
avviso-livello = Level { $livello }: you are growing stronger!
