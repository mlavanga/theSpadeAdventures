# What is shown during the game (crates/hud)

## What Enter does at this moment

invio-attacca = Atacar
invio-afferra = Agarrar la liana
invio-sali = Subir
invio-scendi = Bajar
invio-lascia = Soltarse
invio-seme = Recoger la Semilla Antigua
invio-cuore = Reavivar el Corazón de la Selva
invio-parla = Hablar con { $nome }

## Compass and goal. People and places have their names in gioco.ftl.

bussola-nord = N
bussola-est = E
bussola-sud = S
bussola-ovest = O
meta-seme = Semilla Antigua
meta-cuore = La Gran Ceiba
meta-scala = La escalera de lianas
meta-liana = Una liana en flor
meta-altare = Un Altar

## The line below the compass, while the hero is on the way to a distant goal without help

viaggio-cerca = Buscando el camino…
viaggio-verso = En camino · { $metri } m

## Hints of the first minutes, one at a time. The drawing of the key stands in front of the words and is part of the sentence:
## «Clic en el suelo para correr». In front of the goal and of the Altar stands their sign instead. A line has room for about
## 45 letters: longer sentences break where the reader pauses.

impara-corri = en el suelo para correr hasta allí
impara-scala = en una escalera de lianas para subir
impara-liana = en una liana en flor para agarrarla
impara-lascia =
    para soltarte,
    cuando la liana te lleve hacia adelante
impara-ancora = en vuelo para agarrar otra liana
impara-attacca = para atacar al enemigo
impara-schiva =
    para esquivar al enemigo,
    cuando brille sobre él una estrella amarilla
impara-apertura =
    para golpear al enemigo con doble fuerza,
    cuando brille sobre él una estrella azul
impara-potere-uno = para el superpoder { $potere }
impara-potere-due = para el superpoder { $potere }
impara-linfa = para beber Savia y curarte
impara-parla = para hablar con quien esté cerca
impara-mappa = para abrir el mapa
impara-scheda = para ver a tu héroe y las misiones
impara-meta =
    Clic en la señal dorada de arriba:
    el héroe va por su cuenta al próximo destino.
impara-visuale =
    para girar la cámara,
    o bien Alt y arrastra
impara-altare = { $salva ->
    [no]
        La luz verde señala un Altar:
        te cura y llena los frascos de Savia.
   *[si]
        La luz verde señala un Altar: te cura,
        llena los frascos de Savia y guarda la partida.
}

## The same sentences for whoever plays with the fingers, on phones and tablets. In front stands the drawing of the button or of a hand,
## and the sentence is complete. A line has room for about 36 letters.

tocca-corri = Arrastra el pulgar izquierdo para correr
tocca-scala = Toca una escalera de lianas para subir
tocca-liana = Toca una liana en flor para agarrarla
tocca-lascia =
    Toca para soltarte,
    cuando la liana te lleve hacia adelante
tocca-ancora = Toca en vuelo para agarrar otra liana
tocca-attacca = Toca para atacar al enemigo
tocca-schiva =
    Toca para esquivar al enemigo,
    cuando brille sobre él una estrella amarilla
tocca-apertura =
    Toca para golpear con doble fuerza,
    cuando brille sobre el enemigo una estrella azul
tocca-potere = Toca para usar el superpoder { $potere }
tocca-linfa = Toca para beber Savia y curarte
tocca-parla = Toca para hablar con quien esté cerca
tocca-mappa = Toca para abrir el mapa
tocca-scheda = Toca para ver a tu héroe y las misiones
tocca-visuale = Arrastra el pulgar derecho para girar la cámara
tocca-meta =
    Toca la señal dorada de arriba:
    el héroe irá al próximo destino.

## Notices

scoperta = Has descubierto
nota-incarico = Nueva misión
nota-concluso = Misión cumplida
nota-dono = Has recibido un regalo
salvataggio-corso = Guardando…
salvataggio-fatto = Partida guardada
salvataggio-errore = No se pudo guardar
avviso-imboscata = ¡Emboscada!
capo-mapinguari-inizio = ¡El Mapinguari ha despertado!
capo-mapinguari-fine = Cayó el Mapinguari. La Guarida vuelve a respirar.
capo-colosso_disboscatore-inizio = ¡El Coloso Talador se pone en marcha!
capo-colosso_disboscatore-fine = El Coloso calla. El Campamento se ha detenido.
capo-re_della_fangaia-inizio = ¡El Rey del Fangal exige su tributo!
capo-re_della_fangaia-fine = El Rey ha vuelto a ser barro. El Fangal es libre.
avviso-grado-due = Tus superpoderes crecen: ¡grado II!
avviso-grado-tre = Tus superpoderes crecen: ¡grado III!
