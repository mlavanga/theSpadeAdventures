# Names that appear on more than one page: heroes, weapons, superpowers, enemies, places, difficulty, keys.
# Glossary: Health, Energy, Cooldown, superpower, vine, Altar, saved game, Ancient Seed. American spelling; the player is "you".

titolo = TheSpade Adventures

## Heroes: name, role, story

eroe-ambra = Ambra
eroe-ambra-ruolo = the Huntress
eroe-ambra-storia = Quick and quiet, she knows every branch in the forest. She strikes from afar and is gone in a heartbeat.

eroe-toro = Toro
eroe-toro-ruolo = the Guardian
eroe-toro-storia = Sturdy as an ancient oak. He's slow, but the earth shakes with every blow he lands.

eroe-iara = Iara
eroe-iara-ruolo = the Water Shaman
eroe-iara-storia = Rivers speak to her, and she answers. She heals wounds and hurls the current at her enemies.

eroe-zeno = Zeno
eroe-zeno-ruolo = the Inventor
eroe-zeno-storia = He takes the invaders' machines apart and turns them into marvels. No Robot is safe around him.

## Who lives in the village. The guardians have the names of the heroes.

persona-mirta = Mirta
persona-mirta-ruolo = the Seed Keeper

## Weapons: name and use

arma-arco_di_ossidiana = Obsidian Bow
arma-arco_di_ossidiana-uso = Strikes from afar. Hold { $azione } to draw it: a charged shot goes right through your enemies.
arma-lame_gemelle = Twin Blades
arma-lame_gemelle-uso = Three quick cuts, one after another. Perfect up close.
arma-martello_sismico = Seismic Hammer
arma-martello_sismico-uso = Slow and devastating: hits in front and to the sides, knocks enemies back, and stuns them.
arma-ascia_bipenne = Double Axe
arma-ascia_bipenne-uso = Two wide swings, ideal against several enemies at once.
arma-bastone_delle_maree = Staff of Tides
arma-bastone_delle_maree-uso = Casts orbs of water that chase their target and drench anyone standing next to it.
arma-falce_di_luna = Moon Sickle
arma-falce_di_luna-uso = Sweeping cuts at medium range. The third is a full spin.
arma-guanto_voltaico = Voltaic Gauntlet
arma-guanto_voltaico-uso = Electric punches: sparks jump to the nearest enemy.
arma-balestra_a_rampino = Grapple Crossbow
arma-balestra_a_rampino-uso = A powerful bolt, with a grapple that drags light enemies toward you.

## Superpowers: name and effect. The numbers come from assets/data/powers.ron.
## Between a number and its unit stands a no-break space (U+00A0), so that they never part.

potere-pioggia_di_spine = Rain of Thorns
potere-pioggia_di_spine-effetto = A hail of thorns falls within { $raggio } m, wounding enemies and slowing them down.
potere-balzo_del_giaguaro = Jaguar Leap
potere-balzo_del_giaguaro-effetto = Dash { $lunghezza } m straight through your enemies, untouchable. Your next hit is critical.
potere-scossa_tellurica = Telluric Shock
potere-scossa_tellurica-effetto = A shock wave wounds every enemy within { $raggio } m and stuns them for { $stordimento } s.
potere-corteccia_di_ferro = Shield of Bark
potere-corteccia_di_ferro-effetto = For { $durata } s you take { $riparo }% less damage, and every nearby enemy comes after you.
potere-marea_curativa = Restoring Waters
potere-marea_curativa-effetto = Restores { $cura }% of your Health in { $durata } s and washes away every harmful effect.
potere-spirito_dell_anaconda = Anaconda Spirit
potere-spirito_dell_anaconda-effetto = A serpent of water surges { $lunghezza } m straight ahead, wounding enemies and pushing them back.
potere-impulso_emp = EMP Pulse
potere-impulso_emp-effetto = Robots within { $raggio } m shut down for { $blocco } s and take double damage. Everyone else gets a shock.
potere-sciame_di_lucciole = Firefly Swarm
potere-sciame_di_lucciole-effetto = For { $durata } s a swarm of mechanical fireflies distracts enemies and wears them down.

## Enemies

nemico-ragno_tessitore = Weaver Spider
nemico-drone_segatore = Saw Drone
nemico-troll_di_fango = Mud Troll
nemico-giaguaro_d_ombra = Shadow Jaguar
nemico-sentinella_trivella = Drill Sentinel
nemico-troll_delle_radici = Root Troll
nemico-pianta_carnivora = Carnivorous Plant
nemico-torretta_laser = Laser Turret
nemico-troll_di_pietra = Stone Troll
nemico-mapinguari = Mapinguari
nemico-colosso_disboscatore = Logging Colossus
nemico-re_della_fangaia = King of the Mire

## Places. The names of the keys are in assets/data/world.ron

luogo-villaggio = The Hanging Village
luogo-fangaia = The Mire
luogo-cantiere = The Steel Yard
luogo-tana = The Deep Lair
luogo-ceiba = The Great Ceiba
luogo-ninfee = The Water Lily Pond
luogo-funghi = The Mushroom Ring
luogo-giunchi = The Stilt Huts
luogo-isola = The Sunken Island
luogo-trono = The Mud Throne
luogo-sommerso = The Drowned Wood
luogo-porta = The Iron Gate
luogo-gru = The Broken Crane
luogo-piazzale = The Field of Stumps
luogo-deposito = The Log Depot
luogo-arco = The Root Arch
luogo-nido = The Nest
luogo-radura = The Glade of Bones
luogo-bozzoli = The Cocoon Gallery
luogo-pietre = The Stone Circle
luogo-sorgente = The Hidden Spring
luogo-guado = The Ford
luogo-gigante = The Fallen Giant
luogo-lucciole = The Firefly Hollow
luogo-torre = The Watchtower

## Journeys: why the hero stops before the goal

viaggio-interrotto = Journey interrupted: enemies nearby.
viaggio-fermo = There's no way through here.

## Difficulty

difficolta-facile = Easy
difficolta-facile-nota = Relax and enjoy the forest. Enemies are few and hit softly, falls don't hurt, and Health comes back fast.
difficolta-medio = Normal
difficolta-medio-nota = A real challenge. Bigger groups, harder hits, and falls that leave a mark.
difficolta-difficile = Hard
difficolta-difficile-nota = Only for the bravest. Strong enemies, lots of them, and Health never comes back on its own.

## Graphics quality

qualita-auto = Automatic
qualita-basso = Low
qualita-medio = Medium
qualita-alto = High
qualita-ultra = Ultra

## Languages. Each has its own name in every language, so that whoever ends up in one he does not understand finds the way back

lingua-it = Italiano
lingua-en = English
lingua-es = Español

## Keys, as they are written on American keyboards

tasto-invio = Enter
tasto-tab = Tab
tasto-maiusc = Shift
tasto-esc = Esc
tasto-spazio = Space
tasto-freccia-su = Up arrow
tasto-freccia-giu = Down arrow
tasto-freccia-sinistra = Left arrow
tasto-freccia-destra = Right arrow
tasto-backspace = Backspace
tasto-canc = Del
tasto-ins = Ins
tasto-inizio = Home
tasto-fine = End
tasto-pagina-su = PgUp
tasto-pagina-giu = PgDn

## Units

misura-secondi = { $secondi } s
misura-metri = { $metri } m
misura-percento = { $parte }%
