# Pages and menus (crates/ui)

## Loading

caricamento = The forest is waking up…
consiglio-slancio = In midair, press { $azione } when you see “Grab the vine”: you'll keep your momentum.
consiglio-armi = Every hero carries two weapons. Switch between them with { $arma_uno } and { $arma_due }.
consiglio-altari = Walk up to an Altar: it heals your wounds, refills your vials of Sap, and saves the game.
consiglio-energia = Superpowers use up Energy, which comes back on its own, little by little.
consiglio-schivata = Every enemy winds up before it strikes. That's the moment to dodge with { $schiva }.
consiglio-stelle = Yellow star on an enemy: dodge! Blue star: strike!
consiglio-difficolta = Too easy? Too hard? You can change the difficulty at any time in Options.
consiglio-bussola = Follow the golden marker on the compass: it leads to the next goal of the quest you've chosen.
consiglio-slancio-tocco = In midair, tap the big button when it shows a vine: you'll keep your momentum.
consiglio-armi-tocco = Every hero carries two weapons. To switch, tap the button that shows the other one.
consiglio-schivata-tocco = Every enemy winds up before it strikes. That's the moment to tap the dodge button.

## Title

titolo-motto = The Heart of the Forest is fading
titolo-inizio = Press ENTER to start
titolo-tocca = Tap to start

## Main menu

menu-continua = Continue
menu-nuova = New Game
menu-opzioni = Options
menu-superpoteri = Superpowers
menu-comandi = Controls
menu-riconoscimenti = Credits
menu-esci = Quit

partita-titolo = Your Game
partita-eroe = { $nome }, { $ruolo }
partita-livello = Level { $livello }
partita-difficolta = Difficulty: { $difficolta }
partita-semi = Ancient Seeds: { $semi } of { $tutti }
partita-nemici = Enemies defeated: { $nemici }
partita-tempo = Time played: { $ore ->
    [0] { $minuti } min
   *[altre] { $ore } h { $minuti } min
}
partita-copia = Your last saved game was damaged, so this is the one before it. The last few minutes may be missing.
partita-senza = This game isn't being saved: if you quit, it will be lost.
partita-rovinata = Your saved game is damaged
partita-rovinata-testo = It can't be read anymore. Choose “New Game” to start over: the new one will be saved as usual.
partita-recente = Your saved game is from a newer version
partita-recente-testo = It isn't lost: to continue it, open the newer version of the game. This version can't read it and, to keep it safe, won't save any other games.

## Choosing hero and difficulty

eroi-titolo = Pick Your Hero
eroi-vita = Health
eroi-energia = Energy
eroi-armi = Weapons
eroi-superpoteri = Superpowers
prova-titolo = Pick a Difficulty
prova-nota = You can change it at any time in Options.

## At the lower edge of every page

aiuto-scegli = Select
aiuto-conferma = Confirm
aiuto-indietro = Back
aiuto-cambia = Change
aiuto-riprendi = Resume
aiuto-salta = Skip

## Pause

pausa-titolo = Paused
pausa-riprendi = Resume
pausa-salva = Save
pausa-scheda = Hero and Quests
pausa-mappa = Map
pausa-menu = Main Menu
pausa-nota = Your game is saved when you leave.

## Conversation. The words of the village and the answers are among the texts of the conversations.

## Hero sheet

scheda-titolo = Your Hero
scheda-esperienza = Experience
scheda-misura = { $ora } of { $tutta }
scheda-linfa = Vials of Sap: { $piene } of { $tutte }
scheda-incarichi = Quests
scheda-seguito = On the compass
scheda-doni = Gifts
scheda-senza-doni = No gifts yet: someone in the village needs your help.
scheda-doni-mai = No gifts: the villagers managed on their own.

## Map

mappa-titolo = The Map
mappa-tu = You are here
mappa-meta = Your goal
mappa-altare = Altar
mappa-persone = Villagers
mappa-ignoto = Unknown place
mappa-ignoto-segno = ?
mappa-trovati = Places discovered: { $trovati } of { $tutti }
mappa-viaggio = Click a spot to run there
mappa-viaggio-tocco = Tap a spot to run there
mappa-dita = Move it with one finger, zoom with two

## Options

opzioni-titolo = Options
opzioni-gioco = Game
opzioni-immagine = Graphics
opzioni-suono = Sound
opzioni-tasti = Keys
opzioni-lingua = Language
opzione-difficolta = Difficulty
opzione-difficolta-nota = Applies to the enemies you meet from now on.
opzione-lingua = Language
opzione-lingua-nota = For all texts and conversations.
opzione-calma = Calm Camera
opzione-calma-nota = If you get motion sick: it moves gently and never shakes.
opzione-testi = Text Size
opzione-testi-nota = Larger text in the menus and during the game.
opzione-testi-normali = Normal
opzione-testi-grandi = Large
opzione-consigli = Beginner Tips
opzione-consigli-nota = They explain the controls while you play.
opzione-consigli-ancora = Show again
opzione-consigli-attivi = All active
opzione-qualita = Graphics Quality
opzione-qualita-nota = Automatic adapts itself to the speed of your computer.
opzione-qualita-nota-tocco = Automatic adapts itself to the speed of your device.
opzione-ritmo = Priority
opzione-ritmo-nota = Smoothness: 60 frames per second. Sharpness: 30, but crisper.
opzione-scossa = Camera Shake
opzione-scossa-nota = How much the camera shakes on heavy hits.
opzione-scossa-calma = It never shakes while Calm Camera is on.
opzione-schermo = Full Screen
opzione-schermo-nota = During the game, you can also press { $schermo }.
opzione-schermo-nota-tocco = Hides the browser bars and leaves more room for the forest.
opzione-volume = Master Volume
opzione-volume-nota = Applies to everything you hear.
opzione-musica = Music
opzione-musica-nota = For the journey, the fights, and the Lords.
opzione-foresta = Voices of the Forest
opzione-foresta-nota = Wind, water, birds, and insects.
opzione-effetti = Effects
opzione-effetti-nota = Footsteps, hits, and superpowers.
opzione-fluidita = Smoothness
opzione-nitidezza = Sharpness
opzione-si = On
opzione-no = Off

# The keys. The other commands have the names of the "Controls" page and of the pause menu.
tasti-avanti = Forward
tasti-indietro = Backward
tasti-sinistra = Left
tasti-destra = Right
tasti-azione = Attack, grab, talk
tasti-arma-uno = First weapon
tasti-arma-due = Second weapon
tasti-cura = Drink Sap
tasti-viaggio = Go to your goal
tasti-nota = Choose a command, then press its new key.
tasti-attesa = Press a key…
tasti-scegli = Press the new key. Esc cancels.
tasti-scambiati = “{ $uno }” and “{ $altro }” have swapped keys.
tasti-occupato = The browser or the system needs this key: choose another one.
tasti-ripristina = Reset Keys

## Superpowers

superpoteri-titolo = Superpowers
superpoteri-costo = Uses { $energia } Energy
superpoteri-grado = Rank
superpoteri-livello = From level
superpoteri-ricarica = Cooldown

# What gets better with the levels. Stands before the value, for example "Radius  7 m".
grado-uno = I
grado-due = II
grado-tre = III
grado-danni = Damage
grado-danni-ondata = Damage per wave
grado-raggio = Radius
grado-lunghezza = Distance
grado-larghezza = Width
grado-durata = Duration
grado-rallenta = Slows for
grado-stordisce = Stuns for
grado-blocco = Shuts Robots down for
grado-richiamo = Draws enemies within
grado-cura = Health restored
grado-sciami = Groups of fireflies

## Controls

comandi-titolo = Controls
comandi-clic = Click
comandi-clic-destro = Right-click
comandi-rotella = Two fingers or wheel
comandi-trascina = Right-click and drag
comandi-frecce = Arrows
comando-corri = On the ground: run there. Hold to follow the pointer
comando-bersaglio = On an enemy: target it and, if needed, run up to it
comando-salta = On a vine: run, jump, and grab it
comando-scala = On a vine ladder: run over and climb to the top
comando-persona = On a person: run up to them. Click again to talk
comando-lontano = Far away, on the compass or on the map: your hero finds the way alone
comando-azione = Attack, grab a vine, let go, pick up a Seed, talk
comando-potere-uno = First superpower
comando-potere-due = Second superpower
comando-schiva = Dodge
comando-armi = Switch weapons
comando-muovi = Move without the pointer
comando-visuale = Turn the camera. On a touchpad, Alt and drag works too
comando-zoom = Zoom in or out
comando-linfa = Drink Sap and heal your wounds
comando-viaggio = Send your hero to the goal on the compass
comando-mappa = Open the map or the hero sheet
comando-pausa = Pause
comando-schermo = Full screen

## Controls for fingers. A button is recognized by the picture that stands beside the words.

tocco-corri = Drag your thumb on the left side of the screen: you run wherever you push it
tocco-terreno = Tap the ground to run there. Tap a vine ladder to climb to the top
tocco-liana = Tap a vine: you run, jump, and grab it
tocco-nemico = Tap an enemy to target it, or a person to talk to them
tocco-visuale = Drag on the right side to turn the camera
tocco-zoom = Spread or pinch two fingers to zoom in or out
tocco-azione = The big button: attack, grab a vine, let go, pick up a Seed, talk
tocco-poteri = Your two superpowers. The ring shows when they are ready again
tocco-schiva = Dodge
tocco-armi = Switch weapons: the button shows the other one
tocco-linfa = Drink Sap and heal your wounds
tocco-pagine = At the top right: map, hero sheet, and pause
tocco-viaggio = Tap the compass or a faraway spot: your hero finds the way alone

# What the buttons are called inside a sentence, for example "press { $azione } and let go".
tocco-nome-azione = the big button
tocco-nome-schivata = the dodge button
tocco-nome-fiala = the vial
tocco-nome-armi = the weapon button
tocco-nome-mappa = the map button
tocco-nome-scheda = the hero sheet button
tocco-nome-pausa = the pause button

# As in gioco.ftl, but without keys
arma-arco-tocco = Strikes from afar. Hold the big button to draw it: a charged shot goes right through your enemies.

## Credits

riconoscimenti-titolo = Credits
riconoscimenti-gioco = The Game
riconoscimenti-gioco-testo = Story, forest, enemies, sounds, and music were all created just for this adventure.
riconoscimenti-motore = The Engine
riconoscimenti-motore-testo = Written in Rust with Bevy (MIT, Apache 2.0). All licenses: “licenze” folder.
riconoscimenti-motore-app = Written in Rust with Bevy (MIT, Apache 2.0). All licenses are inside the app file: “assets/licenze” folder.
riconoscimenti-superfici = Surfaces and Leaves of the Forest
riconoscimenti-superfici-testo = Photographs by Poly Haven (CC0 1.0).
riconoscimenti-corpi = Bodies and Movements of the Heroes
riconoscimenti-corpi-testo = Universal Base Characters and Universal Animation Library by Quaternius (CC0 1.0).
riconoscimenti-lettere = Font
riconoscimenti-lettere-testo = Cantarell, by The Cantarell Authors (SIL Open Font License 1.1).
riconoscimenti-privacy = Privacy
riconoscimenti-privacy-testo = The game collects no data and sends none to anyone. Your saved game stays on your device or, if you play in the browser, on the computer that hosts the game.
riconoscimenti-grazie = Thank you for listening to the forest.

## Questions

domanda-nuova = Overwrite your saved game?
domanda-nuova-testo = You can keep only one game. If you start another, this one will be lost.
domanda-nuova-si = Yes, start over
domanda-nuova-no = No, go back
domanda-senza = Play without saving?
domanda-senza-testo = There is a saved game here from a newer version of the game. To keep it safe, this version won't save your new game.
domanda-senza-si = Yes, play anyway
domanda-altra = Start another game?
domanda-altra-testo = This game isn't saved: if you start another, it will be lost. The new one won't be saved either, to protect the one from the newer version.
conflitto = Another device has saved a game
conflitto-testo = While you were playing, someone saved from another device. You can keep only one game: do you want to replace the other one with yours?
conflitto-altra = The Other Game
conflitto-si = Yes, keep mine
conflitto-no = No, back to the menu

## Failure of the program

guasto-finestra =
    The game has stopped. Your saved game is not lost.

    The cause is almost always the graphics card: update its driver and the operating system, then restart the computer. If that doesn't help, play in the browser: the program is called thespade-server and is in the same folder.

    Technical detail: { $motivo }
guasto-telefono =
    The game has stopped. Your saved game is not lost: open the game again and tap Continue.

    If it happens every time, install the latest Android updates and try again. If that doesn't help, open the game in the browser or on another device.

    Technical detail: { $motivo }
guasto-telefono-vecchio =
    This device is too old for the game: its graphics chip doesn't support Vulkan. Open the game in the browser or on another device.

    Technical detail: { $motivo }
guasto-iphone =
    The game has stopped. Your saved game is not lost: close the game, open it again, and tap Continue.

    If it happens every time, install the latest updates for your device and try again. If that doesn't help, open the game in the browser or on another device.

    Technical detail: { $motivo }
guasto-chiudi = Close
guasto-cartella =
    The game can't find the “assets” folder, which has to be next to the program.

    If the game folder is still inside a ZIP archive, extract the whole archive first. If you copied only the program, copy the entire folder.
guasto-lento =
    This computer is drawing with its processor instead of its graphics card, so the game will be extremely slow.

    Install or update the graphics card driver, then restart the computer. If that doesn't help, this computer has no suitable graphics card: open the game from another computer at home.

## Defeat

caduta-titolo = You have fallen
caduta-testo =
    But the forest won't abandon you.
    Your level, experience, and Ancient Seeds stay with you.
caduta-avanti = Continue from the Last Altar

## Ending

fine-titolo = The Heart of the Forest burns again
fine-radici =
    The three Ancient Seeds are back in the Great Ceiba.
    Sap flows up to the highest branches, and the forest breathes.
fine-pace = The machines are silent, the mud draws back, the spiders return to their lairs.
fine-grazie = The Company of the Spade has kept its promise. Thank you, { $nome }.
fine-resta = Stay in the Forest
