# Schermate e menu (crates/ui)

## Caricamento

caricamento = La foresta si risveglia…
consiglio-slancio = In volo, quando leggi «Afferra la liana», premi Invio: non perderai lo slancio.
consiglio-armi = Ogni eroe porta due armi. Passa dall'una all'altra con i tasti 1 e 2.
consiglio-altari = Avvicinati a un Altare: cura le tue ferite e salva la partita.
consiglio-energia = I superpoteri consumano Energia, che torna da sola un po' alla volta.
consiglio-schivata = Prima di colpire, ogni nemico si prepara. È il momento giusto per schivare con Spazio.
consiglio-difficolta = Troppo facile? Troppo difficile? Puoi cambiare la difficoltà in ogni momento nelle Opzioni.
consiglio-bussola = Segui il segno dorato sulla bussola: ti porta al prossimo Seme Antico.

## Titolo

titolo-motto = Il Cuore della Foresta si sta spegnendo
titolo-inizio = Premi INVIO per iniziare

## Menu principale

menu-continua = Continua
menu-nuova = Nuova partita
menu-opzioni = Opzioni
menu-superpoteri = Superpoteri
menu-comandi = Comandi
menu-riconoscimenti = Riconoscimenti
menu-esci = Esci

partita-titolo = La tua partita
partita-eroe = { $nome }, { $ruolo }
partita-livello = Livello { $livello }
partita-difficolta = Difficoltà: { $difficolta }
partita-semi = Semi Antichi: { $semi } su { $tutti }
partita-nemici = Nemici sconfitti: { $nemici }
partita-tempo = Tempo di gioco: { $ore ->
    [0] { $minuti } min
   *[altre] { $ore } h { $minuti } min
}
partita-copia = L'ultimo salvataggio era rovinato: questa è la copia precedente. Forse mancano gli ultimi minuti.
partita-senza = Questa partita non è salvata: se chiudi il gioco, andrà persa.
partita-rovinata = La partita salvata è rovinata
partita-rovinata-testo = Non si può più leggere. Scegli «Nuova partita» per ricominciare: verrà salvata come sempre.
partita-recente = La partita salvata è di una versione più recente
partita-recente-testo = Non è andata persa: per continuarla, apri la versione più recente del gioco. Questa versione non può leggerla e, per non rovinarla, non salva altre partite.

## Scelta dell'eroe e della difficoltà

eroi-titolo = Scegli il tuo eroe
eroi-vita = Vita
eroi-energia = Energia
eroi-armi = Le sue armi
eroi-superpoteri = I suoi superpoteri
prova-titolo = Scegli la difficoltà
prova-nota = Potrai cambiarla in ogni momento nelle Opzioni.

## In basso su ogni schermata

aiuto-scegli = Scegli
aiuto-conferma = Conferma
aiuto-indietro = Indietro
aiuto-cambia = Cambia
aiuto-riprendi = Riprendi
aiuto-salta = Salta

## Pausa

pausa-titolo = Pausa
pausa-riprendi = Riprendi
pausa-salva = Salva
pausa-scheda = Eroe e incarichi
pausa-mappa = Mappa
pausa-menu = Torna al menu
pausa-nota = Quando esci, la partita viene salvata.

## Dialogo. Le parole del villaggio e le risposte sono nei testi dei dialoghi.

## Scheda dell'eroe

scheda-titolo = Il tuo eroe
scheda-esperienza = Esperienza
scheda-misura = { $ora } su { $tutta }
scheda-linfa = Fiale di Linfa: { $piene } su { $tutte }
scheda-incarichi = Incarichi
scheda-seguito = Indicato dalla bussola
scheda-doni = Doni
scheda-senza-doni = Ancora nessun dono: al villaggio qualcuno ha bisogno di te.

## Mappa

mappa-titolo = La mappa
mappa-tu = Sei qui
mappa-meta = La tua meta
mappa-altare = Altare
mappa-persone = Abitanti del villaggio
mappa-ignoto = Luogo sconosciuto
mappa-ignoto-segno = ?
mappa-trovati = Luoghi scoperti: { $trovati } su { $tutti }
mappa-viaggio = Fai clic su un punto: corri fin lì

## Opzioni

opzioni-titolo = Opzioni
opzione-difficolta = Difficoltà
opzione-difficolta-nota = Vale per i nemici che incontrerai da ora in poi.
opzione-qualita = Qualità grafica
opzione-qualita-nota = Automatica si adatta da sola alla velocità del tuo computer.
opzione-ritmo = Priorità
opzione-ritmo-nota = Fluidità: 60 immagini al secondo. Nitidezza: 30, ma più definite.
opzione-volume = Volume
opzione-volume-nota = Musica, voci della foresta ed effetti.
opzione-scossa = Tremolio della visuale
opzione-scossa-nota = Quanto trema la visuale quando i colpi sono forti.
opzione-schermo = Schermo intero
opzione-schermo-nota = Durante il gioco puoi usare anche il tasto F.
opzione-fluidita = Fluidità
opzione-nitidezza = Nitidezza
opzione-si = Sì
opzione-no = No

## Superpoteri

superpoteri-titolo = Superpoteri
superpoteri-eroe = Eroe
superpoteri-tasto = Tasto
superpoteri-nome = Superpotere
superpoteri-effetto = Effetto
superpoteri-energia = Energia
superpoteri-ricarica = Ricarica

## Comandi

comandi-titolo = Comandi
comandi-clic = Clic
comandi-clic-destro = Clic destro
comandi-rotella = Due dita o rotella
comandi-trascina = Clic destro e trascina
comandi-frecce = Frecce
comando-corri = Sul terreno: corri fin lì. Se tieni premuto, segui il puntatore
comando-bersaglio = Su un nemico: lo prendi di mira e, se serve, corri fino a lui
comando-salta = Su una liana: corri, salta e afferrala
comando-scala = Su una scala di liane: corri e sali fino in cima
comando-persona = Su una persona: corri da lei. Con un altro clic le parli
comando-azione = Attacca, afferra una liana, lasciati andare, raccogli un seme, parla
comando-potere-uno = Primo superpotere
comando-potere-due = Secondo superpotere
comando-schiva = Schiva
comando-armi = Cambia arma
comando-muovi = Muoviti senza puntatore
comando-visuale = Gira la visuale. Con il touchpad vale anche Alt e trascina
comando-zoom = Avvicina o allontana la visuale
comando-linfa = Bevi la Linfa e cura le ferite
comando-mappa = Apri la mappa o la scheda dell'eroe
comando-pausa = Pausa
comando-schermo = Schermo intero

## Riconoscimenti

riconoscimenti-titolo = Riconoscimenti
riconoscimenti-gioco = Il gioco
riconoscimenti-gioco-testo = Storia, foresta, nemici, suoni e musica sono stati creati apposta per questa avventura.
riconoscimenti-motore = Il motore
riconoscimenti-motore-testo = Scritto in Rust con Bevy, un motore libero e aperto (licenze MIT e Apache 2.0).
riconoscimenti-superfici = Superfici e foglie della foresta
riconoscimenti-superfici-testo = Fotografie di Poly Haven (CC0 1.0).
riconoscimenti-corpi = Corpi e movimenti degli eroi
riconoscimenti-corpi-testo = Universal Base Characters e Universal Animation Library di Quaternius (CC0 1.0).
riconoscimenti-lettere = Caratteri
riconoscimenti-lettere-testo = Cantarell, di The Cantarell Authors (SIL Open Font License 1.1).
riconoscimenti-grazie = Grazie per aver ascoltato la foresta.

## Domande

domanda-nuova = Sovrascrivere il salvataggio esistente?
domanda-nuova-testo = Puoi conservare una sola partita. Se ne inizi un'altra, questa andrà persa.
domanda-nuova-si = Sì, inizia da capo
domanda-nuova-no = No, torna indietro
domanda-senza = Vuoi giocare senza salvare?
domanda-senza-testo = Qui c'è una partita salvata con una versione più recente del gioco. Per non rovinarla, questa versione non salverà la tua nuova partita.
domanda-senza-si = Sì, gioca lo stesso
domanda-altra = Vuoi iniziare un'altra partita?
domanda-altra-testo = Questa partita non è salvata: se ne inizi un'altra, andrà persa. Nemmeno la nuova verrà salvata, per non rovinare quella della versione più recente.
conflitto = Un altro dispositivo ha salvato una partita
conflitto-testo = Mentre giocavi, qualcuno ha salvato da un altro dispositivo. Puoi conservare una sola partita: vuoi sostituire l'altra con la tua?
conflitto-altra = L'altra partita
conflitto-si = Sì, tieni la mia
conflitto-no = No, torna al menu

## Guasto del programma

guasto-finestra =
    Il gioco si è fermato. La partita salvata non è andata persa.

    Quasi sempre dipende dalla scheda grafica: aggiorna il suo driver e il sistema operativo, poi riavvia il computer. Se non basta, gioca nel browser: il programma si chiama thespade-server ed è nella stessa cartella.

    Dettaglio tecnico: { $motivo }
guasto-cartella =
    Il gioco non trova la cartella «assets», che deve stare accanto al programma.

    Se la cartella del gioco è ancora dentro un archivio ZIP, estrai prima tutto l'archivio. Se hai copiato solo il programma, copia l'intera cartella.
guasto-lento =
    Questo computer disegna con il processore invece che con la scheda grafica, e il gioco sarà lentissimo.

    Installa o aggiorna il driver della scheda grafica, poi riavvia il computer. Se non basta, questo computer non ha una scheda grafica adatta: apri il gioco da un altro computer di casa.

## Sconfitta

caduta-titolo = { $eroe ->
    [ambra] Sei caduta
    [iara] Sei caduta
   *[altri] Sei caduto
}
caduta-testo =
    Ma la foresta non ti abbandona.
    Livello, esperienza e Semi Antichi restano con te.
caduta-avanti = Continua dall'ultimo Altare

## Finale

fine-titolo = Il Cuore della Foresta arde di nuovo
fine-radici =
    I tre Semi Antichi sono tornati alla Grande Ceiba.
    La linfa scorre fino ai rami più alti e la foresta respira.
fine-pace = Le macchine tacciono, il fango si ritira, i ragni tornano nelle loro tane.
fine-grazie = La Compagnia delle Spade ha mantenuto la promessa. Grazie, { $nome }.
fine-resta = Resta nella foresta
