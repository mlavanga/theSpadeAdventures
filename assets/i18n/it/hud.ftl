# Informazioni durante il gioco (crates/hud)

## Che cosa fa Invio in questo momento

invio-attacca = Attacca
invio-afferra = Afferra la liana
invio-sali = Sali
invio-scendi = Scendi
invio-lascia = Lasciati andare
invio-seme = Raccogli il Seme Antico
invio-cuore = Riaccendi il Cuore della Foresta
invio-parla = Parla con { $nome }

## Bussola e meta. Le persone e i luoghi hanno già il loro nome in gioco.ftl.

bussola-nord = N
bussola-est = E
bussola-sud = S
bussola-ovest = O
meta-seme = Seme Antico
meta-cuore = La Grande Ceiba
meta-scala = La scala di liane
meta-liana = Una liana fiorita
meta-altare = Un Altare

## La riga sotto la bussola, mentre l'eroe va da solo verso una meta lontana

viaggio-cerca = Cerco la strada…
viaggio-verso = In viaggio · { $metri } m

## Suggerimenti dei primi minuti, uno alla volta. Il disegno del tasto sta davanti alle parole e fa parte della frase:
## «Clic sul terreno per correre». Davanti alla meta e all'Altare c'è invece il loro simbolo. Una riga ha posto per circa
## 45 lettere: le frasi più lunghe vanno a capo dove chi legge fa una pausa.

impara-corri = sul terreno per correre fin lì
impara-scala = su una scala di liane per salire
impara-liana = su una liana fiorita per afferrarla
impara-lascia =
    per lasciarti andare,
    quando la liana ti porta in avanti
impara-ancora = in volo per afferrare un'altra liana
impara-attacca = per attaccare il nemico
impara-schiva =
    per schivare,
    quando sul nemico brilla una stella gialla
impara-apertura =
    per colpire con forza doppia,
    quando sul nemico brilla una stella azzurra
impara-potere-uno = per il superpotere { $potere }
impara-potere-due = per il superpotere { $potere }
impara-linfa = per bere la Linfa e curarti
impara-parla = per parlare con chi ti sta davanti
impara-mappa = per aprire la mappa
impara-scheda = per vedere il tuo eroe e gli incarichi
impara-meta =
    Clic sul segno dorato in alto:
    l'eroe va da solo alla prossima meta.
impara-visuale =
    per girare la visuale,
    oppure Alt e trascina
impara-altare = { $salva ->
    [no]
        La luce verde segnala un Altare:
        ti cura e riempie le fiale di Linfa.
   *[si]
        La luce verde segnala un Altare: ti cura,
        riempie le fiale di Linfa e salva la partita.
}

## Le stesse frasi per chi gioca con le dita, su telefono e tablet. Davanti c'è il disegno del pulsante o di una mano, e la frase è intera.
## Una riga ha posto per circa 36 lettere.

tocca-corri = Trascina il pollice a sinistra per correre
tocca-scala = Tocca una scala di liane per salire
tocca-liana = Tocca una liana fiorita per afferrarla
tocca-lascia =
    Tocca per lasciarti andare,
    quando la liana ti porta in avanti
tocca-ancora = Tocca in volo per afferrare un'altra liana
tocca-attacca = Tocca per attaccare il nemico
tocca-schiva =
    Tocca per schivare,
    quando sul nemico brilla una stella gialla
tocca-apertura =
    Tocca per colpire con forza doppia,
    quando sul nemico brilla una stella azzurra
tocca-potere = Tocca per il superpotere { $potere }
tocca-linfa = Tocca per bere la Linfa e curarti
tocca-parla = Tocca per parlare con chi ti sta davanti
tocca-mappa = Tocca per aprire la mappa
tocca-scheda = Tocca per vedere il tuo eroe e gli incarichi
tocca-visuale = Trascina a destra per girare la visuale
tocca-meta =
    Tocca il segno dorato in alto:
    l'eroe va da solo alla prossima meta.

## Avvisi

scoperta = Hai scoperto
nota-incarico = Nuovo incarico
nota-concluso = Incarico concluso
nota-dono = Hai ricevuto un dono
salvataggio-corso = Salvataggio in corso…
salvataggio-fatto = Partita salvata
salvataggio-errore = Salvataggio non riuscito
avviso-imboscata = Imboscata!
capo-mapinguari-inizio = Il Mapinguari si è svegliato!
capo-mapinguari-fine = Il Mapinguari è caduto. La Tana respira di nuovo.
capo-colosso_disboscatore-inizio = Il Colosso Disboscatore si mette in moto!
capo-colosso_disboscatore-fine = Il Colosso Disboscatore tace. Il Cantiere è fermo.
capo-re_della_fangaia-inizio = Il Re della Fangaia esige il suo tributo!
capo-re_della_fangaia-fine = Il Re è tornato fango. La Fangaia è libera.
avviso-grado-due = I tuoi superpoteri crescono: grado II!
avviso-grado-tre = I tuoi superpoteri crescono: grado III!
