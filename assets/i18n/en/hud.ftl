# What the display says during the game (crates/hud)

## What Enter does at this moment

invio-attacca = Attack
invio-afferra = Grab the vine
invio-sali = Climb up
invio-scendi = Climb down
invio-lascia = Let go
invio-seme = Pick up the Ancient Seed
invio-cuore = Rekindle the Heart of the Forest
invio-parla = Talk to { $nome }

## Compass and goal. People and places already have their names in gioco.ftl.

bussola-nord = N
bussola-est = E
bussola-sud = S
bussola-ovest = W
meta-seme = Ancient Seed
meta-cuore = The Great Ceiba
meta-scala = The vine ladder
meta-liana = A flowering vine
meta-altare = An Altar

## The line below the compass while the hero travels to a distant goal alone

viaggio-cerca = Finding the way…
viaggio-verso = On the way · { $metri } m

## Hints of the first minutes, one at a time. The picture of the key stands before the words and belongs to the sentence:
## "Click the ground to run there". Before the goal and the Altar stands their symbol instead. A line has room for about
## 45 letters: longer sentences break where the reader pauses.

impara-corri = the ground to run there
impara-scala = a vine ladder to climb it
impara-liana = a flowering vine to grab it
impara-lascia =
    to let go
    when the vine swings forward
impara-ancora = in midair to grab another vine
impara-attacca = to attack the enemy
impara-schiva =
    to dodge
    when a yellow star flashes on the enemy
impara-apertura =
    to strike with double force
    when a blue star flashes on the enemy
impara-potere-uno = to unleash your superpower { $potere }
impara-potere-due = to unleash your superpower { $potere }
impara-linfa = to drink Sap and heal
impara-parla = to talk to the person in front of you
impara-mappa = to open the map
impara-scheda = to see your hero and your quests
impara-meta =
    Click the golden marker up top:
    your hero will run to the next goal.
impara-visuale =
    to turn the camera,
    or hold Alt and drag
impara-altare = { $salva ->
    [no]
        The green light marks an Altar:
        it heals you and refills your vials of Sap.
   *[si]
        The green light marks an Altar: it heals you,
        refills your Sap, and saves the game.
}

## The same for those who play with their fingers, on phones and tablets. Before the words stands the picture of the button or of a hand, and
## the sentence is whole. A line has room for about 36 letters.

tocca-corri = Drag your thumb on the left to run
tocca-scala = Tap a vine ladder to climb it
tocca-liana = Tap a flowering vine to grab it
tocca-lascia =
    Tap to let go
    when the vine swings forward
tocca-ancora = Tap in midair to grab another vine
tocca-attacca = Tap to attack the enemy
tocca-schiva =
    Tap to dodge
    when a yellow star flashes on the enemy
tocca-apertura =
    Tap to strike with double force
    when a blue star flashes on the enemy
tocca-potere = Tap to unleash your superpower { $potere }
tocca-linfa = Tap to drink Sap and heal
tocca-parla = Tap to talk to the person in front of you
tocca-mappa = Tap to open the map
tocca-scheda = Tap to see your hero and your quests
tocca-visuale = Drag on the right to turn the camera
tocca-meta =
    Tap the golden marker up top:
    your hero will run to the next goal.

## Notices

scoperta = You discovered
nota-incarico = New quest
nota-concluso = Quest complete
nota-dono = You received a gift
salvataggio-corso = Saving…
salvataggio-fatto = Game saved
salvataggio-errore = Saving failed
avviso-imboscata = Ambush!
capo-mapinguari-inizio = The Mapinguari is awake!
capo-mapinguari-fine = The Mapinguari has fallen. The Lair breathes again.
capo-colosso_disboscatore-inizio = The Logging Colossus roars to life!
capo-colosso_disboscatore-fine = The Logging Colossus falls silent. The Yard stands still.
capo-re_della_fangaia-inizio = The King of the Mire demands his tribute!
capo-re_della_fangaia-fine = The King is mud once more. The Mire is free.
avviso-grado-due = Your superpowers grow stronger: rank II!
avviso-grado-tre = Your superpowers grow stronger: rank III!
