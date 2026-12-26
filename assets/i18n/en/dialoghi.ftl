# Conversations of the village, answers, quests and gifts (crates/quests).
# Who says what, and when, stands in assets/data/people.ron; the quests and their gifts in assets/data/quests.ron.
#
# A line has at most 160 characters: that is what the three rows of the window hold.
# Every text can use { $nome } (of the hero) and the keys chosen by the player: { $azione }, { $potere_uno }, { $potere_due }, { $schiva },
# { $cura } and so on (the names are those of ts_core::Control). For fingers they become words, such as "the big button".
# No word depends on whether the hero is a woman or a man.

## Answers. The first two stand below every line without a choice: "Go on", and at the end "See you soon".

risposta-avanti = Go on
risposta-ciao = See you soon
risposta-salgo = All right, up I go
risposta-so-gia = I can handle myself
risposta-accetto = Leave it to me
risposta-dopo = Maybe later
risposta-mapinguari = The Mapinguari
risposta-colosso = The Colossus
risposta-re = The King

## Mirta, the Seed Keeper: dry, affectionate, an enemy of haste

dialogo-mirta-inizio-1 = There you are, { $nome }. The woods are holding their breath, can you feel it? The Heart of the Forest beats a little fainter every day.
dialogo-mirta-inizio-2 = Three Ancient Seeds kept it alive. One ended up in the Trolls' mud, one among the machines of the Steel Yard, one in the webs of the Deep Lair.
dialogo-mirta-inizio-3 = A Seed trusts only one pair of hands. So you go alone, while the rest of the Company of the Spade defends the village.
dialogo-mirta-inizio-4 = But first, show me how you move among the branches. Climb up to our platform: the vine ladder hangs from the big trunk.
dialogo-mirta-scala = The vine ladder hangs from the big trunk. Just point to it: your hands will do the rest.
dialogo-mirta-liana = From the platform, point to a flowering vine. When it swings you forward, press { $azione } and let go.
dialogo-mirta-magia = Now for your superpowers: { $potere_uno } is the first, { $potere_due } the second. You can't hurt anyone here.
dialogo-mirta-pronto = I've seen enough: the vines trust you. Here, take this.
dialogo-mirta-salta = Hardheaded, like everyone in the Company. At least take this with you.
dialogo-mirta-linfa = It's Sap from the Great Ceiba. When your strength runs low, press { $cura } and drink. Every Altar will refill your vials.
dialogo-mirta-parti = Follow the golden marker to the first Seed. But before you leave, hear your companions out: each of them has something weighing on their heart.
dialogo-mirta-cerca = The first Seed sleeps in the Mire. Trolls are slow, but don't let them box you in.
dialogo-mirta-un-seme = One Seed is back in good hands. Last night I felt the roots stirring under my feet.
dialogo-mirta-due-semi = Two Seeds! The leaves of the Great Ceiba have their color back. Just one to go, and no hurry: hurry makes noise.
dialogo-mirta-tre-semi = All three Seeds! Now you have my permission to run: plant them among the roots of the Great Ceiba. We'll be listening from here.
dialogo-mirta-fine-1 = Feel that? It's beating again. I haven't slept this well in years. Thank you, { $nome }.
dialogo-mirta-fine-2 = Stay as long as you like: there's always hot soup here, and a story to finish.

# The three Lords. The request begins after the lines about the Seeds, or after those of the ending. These lines have at most 140 characters.
dialogo-mirta-signori-1 = There's something else. Three Lords have taken the darkest corners of the forest for themselves, and they don't share.
dialogo-mirta-signori-2 = The Mapinguari holds the Glade of Bones, the Logging Colossus the Field of Stumps, the King of the Mire his Mud Throne.
dialogo-mirta-signori-3 = No one's forcing you: the Heart will burn again even if you leave them be. But as long as they're around, the forest will never sleep well.
dialogo-mirta-signori-ancora = The Heart beats even with them around. But a beating Heart deserves a forest without masters.
dialogo-mirta-signori-rinvio = A wise answer. They won't run away: come back when you feel stronger.
dialogo-mirta-signori-attesa = A Lord doesn't stagger and doesn't run. But he winds up before every blow, and that moment is yours. Which one do you want to know about?
dialogo-mirta-signori-da-te = I was hoping you'd take on the three Lords of the forest… and you've already beaten them, without a word to anyone!
dialogo-mirta-signori-grazie-1 = All three. And you're still in one piece! We'll tell this one for a hundred years, and they'll get a little taller every time.
dialogo-mirta-signori-grazie-2 = The forest is breathing again, down to its darkest corners. Tonight we dance, and I won't hear any excuses.
dialogo-mirta-mapinguari-1 = One eye, two mouths, and a smell that arrives before he does. His leaps are enormous, and after each one he needs a moment to recover.
dialogo-mirta-mapinguari-2 = Once he's hurt, the mouth on his belly breathes poison: step aside, and hit him while he's catching his breath.
dialogo-mirta-mapinguari-dopo-1 = The Mapinguari has fallen! Last night the wind came from the Lair, and for the first time it didn't stink.
dialogo-mirta-mapinguari-dopo-2 = When I was a girl, they told me never to look him in the eye. I see nobody told you.
dialogo-mirta-colosso-1 = A machine as tall as a house, with a saw for a hand. It has just one flaw: it never learned to brake.
dialogo-mirta-colosso-2 = Stand in front of a tree trunk, wait for the charge, then jump aside: the Colossus will slam right into it and stand there dazed.
dialogo-mirta-colosso-dopo-1 = The Colossus has stopped. I could tell by the silence: I hadn't heard the grass grow in years.
dialogo-mirta-colosso-dopo-2 = Some of the stumps in that Field are older than I am. I'll go say hello to them, one by one.
dialogo-mirta-re-1 = The King of the Mire thinks he owns every puddle. When he raises his arms, the earth shakes: keep your distance.
dialogo-mirta-re-2 = After the blow he's defenseless for a moment: run right at him. And if the mud starts bubbling under your feet, jump clear.
dialogo-mirta-re-dopo-1 = The King without his crown… The frogs partied all night. I didn't sleep a wink, and for once I'm not complaining.
dialogo-mirta-re-dopo-2 = Do wipe that mud off, though. We just swept in here.

## Ambra, the Huntress: few words, a little mockery, open ears

dialogo-ambra-offerta-1 = Quiet for a second… Listen. A few crickets, and then nothing. No one's singing.
dialogo-ambra-offerta-2 = The Monsters have strung their webs up into the treetops, and the birds are gone. Without their song, I can't tell where danger is coming from.
dialogo-ambra-offerta-3 = Drive off three Monsters, then swing on three vines in a row without touching the ground. The birds need to see it's safe up there again.
dialogo-ambra-rinvio = Fine. The silence isn't going anywhere.
dialogo-ambra-mostri = Spiders leaping at you? Wait for them to land: for an instant they freeze.
dialogo-ambra-liane = The Monsters got the message. Now the vines: three in a row. Platforms are fine, the ground isn't.
dialogo-ambra-grazie-1 = Hear that? The first toucan in a month! It makes a terrible racket. It's beautiful.
dialogo-ambra-grazie-2 = Take this falcon feather: your superpowers will come back faster.
dialogo-ambra-dopo = If the birds go quiet all of a sudden, stop. That's how they scream.
dialogo-ambra-fine = Tomorrow we race: from here to the Great Ceiba, vines only. Whoever touches the ground cooks dinner.

## Toro, the Guardian: a gentle giant who is ashamed of being moved

dialogo-toro-offerta-1 = See that, { $nome }? The beam's there, the rope's there. The bell isn't.
dialogo-toro-offerta-2 = The Trolls took her, at night. They like the noise, I think. But she was the one who warned us of danger. We've slept with one eye open ever since.
dialogo-toro-offerta-3 = I can't leave the village. Stop two Trolls: one of them will have her.
dialogo-toro-rinvio = Whenever you like. I'll be right here.
dialogo-toro-troll = A Troll raises his fists before he strikes. That's when you roll away with { $schiva }. Then hit him hard.
dialogo-toro-grazie-1 = Hear her sing! She's a little dented. Like me.
dialogo-toro-grazie-2 = Nobody will catch us by surprise now. This is for you, a knot from my oak: it'll give you tougher bark.
dialogo-toro-dopo = The bell rings every time you come home. I asked her to.
dialogo-toro-fine = I cried a little. But don't tell the others.

## Iara, the Water Shaman: speaks in images and is never in a hurry

dialogo-iara-offerta-1 = Water remembers everything, { $nome }. Even those who have forgotten it.
dialogo-iara-offerta-2 = The Altars were born from springs. Now their light is weak, because no one stops to listen to them anymore.
dialogo-iara-offerta-3 = Rest at three different Altars. A moment is enough: water knows who can wait.
dialogo-iara-rinvio = Water is patient. So am I.
dialogo-iara-altari = Look for the green lights among the trees. Every Altar has a voice, and three voices make a song.
dialogo-iara-grazie-1 = Yes… now they are singing together. Do you feel it too, under your feet?
dialogo-iara-grazie-2 = This shell holds more Sap than you would think. Take it with you.
dialogo-iara-dopo = When you don't know where to go, follow the water. When you don't know who you are, sit down beside it.
dialogo-iara-fine = This morning the river had a new voice. It was laughing.

## Zeno, the Inventor: talks to the machines first, then to people

dialogo-zeno-offerta-1 = Stop! Not you: the screw. It was about to roll off the edge.
dialogo-zeno-offerta-2 = Now then: every Robot has a copper heart that spins all by itself. With three of those, I can light a little lamp on every ladder in the forest.
dialogo-zeno-offerta-3 = Take down three Robots, then stop by the Steel Yard: I want to know if their generator is still running.
dialogo-zeno-rinvio = No rush. I'll just be here, arguing with this spring.
dialogo-zeno-robot = Drones always dive in a straight line. One step to the side, and they're yours. Elegant, isn't it?
dialogo-zeno-cantiere = There are my copper hearts! All that's left is a quick look at the Steel Yard.
dialogo-zeno-grazie-1 = Still running, you say? Not for long: I know its frequency. Three, two, one… Silence!
dialogo-zeno-grazie-2 = From now on, every vine ladder has its own little lamp. And this copper heart is for you: it keeps a bit of energy in reserve.
dialogo-zeno-dopo = The little lamps are flickering? That's normal. Almost always.
dialogo-zeno-fine = The machines all stopped at once! I'm already planning one that plays the flute.

## Quests: the title, and what there is to do now. { $fatti } and { $tutti } say how far along the hero is.

incarico-semi = The Three Ancient Seeds
incarico-semi-trova = Find the Ancient Seeds: { $fatti } of { $tutti }
incarico-semi-pianta = Plant the Seeds at the Great Ceiba's roots

incarico-passi = First Steps
incarico-passi-parla = Talk to Mirta
incarico-passi-sali = Climb up to the platform
incarico-passi-vola = Swing from a vine
incarico-passi-primo = Use your first superpower: { $potere_uno }
incarico-passi-secondo = Use your second superpower: { $potere_due }
incarico-passi-torna = Go back to Mirta

incarico-rami = Voices in the Branches
incarico-rami-mostri = Drive off the Monsters: { $fatti } of { $tutti }
incarico-rami-liane = Swing from vine to vine, off the ground: { $fatti } of { $tutti }
incarico-rami-torna = Go back to Ambra

incarico-campana = The Stolen Bell
incarico-campana-troll = Stop the Trolls: { $fatti } of { $tutti }
incarico-campana-torna = Take the bell back to Toro

incarico-acque = Water Remembers
incarico-acque-altari = Rest at different Altars: { $fatti } of { $tutti }
incarico-acque-torna = Go back to Iara

incarico-ferri = Copper Hearts
incarico-ferri-robot = Take down the Robots: { $fatti } of { $tutti }
incarico-ferri-cantiere = Reach the Steel Yard
incarico-ferri-torna = Go back to Zeno

incarico-signori = The Three Lords
incarico-signori-sfida = Defeat the Lords of the forest: { $fatti } of { $tutti }
incarico-signori-torna = Go back to Mirta

## Gifts: the name, and what they give for good. { $parte } and { $fiale } come from assets/data/rules.ron.

dono-piuma = Falcon Feather
dono-piuma-effetto = Superpower Cooldown is { $parte }% shorter.
dono-nodo = Oak Knot
dono-nodo-effetto = You have { $parte }% more Health.
dono-conchiglia = River Shell
dono-conchiglia-effetto = You carry { $fiale } more vials of Sap.
dono-cuore = Copper Heart
dono-cuore-effetto = You have { $parte }% more Energy.
