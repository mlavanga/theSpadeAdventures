# Schermate e menu (crates/ui)

## Caricamento

caricamento = La foresta si risveglia…
consiglio-slancio = In volo, quando leggi «Afferra la liana», premi { $azione }: non perderai lo slancio.
consiglio-armi = Ogni eroe porta due armi. Passa dall'una all'altra con i tasti { $arma_uno } e { $arma_due }.
consiglio-altari = Avvicinati a un Altare: cura le tue ferite, riempie le fiale di Linfa e salva la partita.
consiglio-energia = I superpoteri consumano Energia, che torna da sola un po' alla volta.
consiglio-schivata = Prima di colpire, ogni nemico si prepara. È il momento giusto per schivare con { $schiva }.
consiglio-stelle = Stella gialla sul nemico: schiva! Stella azzurra: colpisci!
consiglio-difficolta = Troppo facile? Troppo difficile? Puoi cambiare la difficoltà in ogni momento nelle Opzioni.
consiglio-bussola = Segui il segno dorato sulla bussola: ti porta alla prossima meta dell'incarico che hai scelto.
consiglio-slancio-tocco = In volo, quando il pulsante grande mostra una liana, toccalo: non perderai lo slancio.
consiglio-armi-tocco = Ogni eroe porta due armi. Passa dall'una all'altra con il pulsante che mostra quella a riposo.
consiglio-schivata-tocco = Prima di colpire, ogni nemico si prepara. È il momento giusto per toccare il pulsante della schivata.

## Titolo

titolo-motto = Il Cuore della Foresta si sta spegnendo
titolo-inizio = Premi INVIO per iniziare
titolo-tocca = Tocca per iniziare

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
scheda-doni-mai = Nessun dono: gli abitanti del villaggio se la sono cavata da soli.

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
mappa-viaggio-tocco = Tocca un punto: corri fin lì
mappa-dita = Un dito la sposta, due la ingrandiscono

## Opzioni

opzioni-titolo = Opzioni
opzioni-gioco = Gioco
opzioni-immagine = Immagine
opzioni-suono = Suono
opzioni-tasti = Tasti
opzioni-lingua = Lingua
opzione-difficolta = Difficoltà
opzione-difficolta-nota = Vale per i nemici che incontrerai da ora in poi.
opzione-lingua = Lingua · Language
opzione-lingua-nota = Di testi e conversazioni.
opzione-calma = Visuale calma
opzione-calma-nota = Per chi soffre di nausea: si muove piano e non trema.
opzione-testi = Testi
opzione-testi-nota = Parole più grandi, sulle pagine e durante il gioco.
opzione-testi-normali = Normali
opzione-testi-grandi = Grandi
opzione-consigli = Consigli dei primi minuti
opzione-consigli-nota = Ti spiegano i comandi mentre giochi.
opzione-consigli-ancora = Mostra di nuovo
opzione-consigli-attivi = Sono tutti attivi
opzione-qualita = Qualità grafica
opzione-qualita-nota = Automatica si adatta da sola alla velocità del tuo computer.
opzione-qualita-nota-tocco = Automatica si adatta da sola alla velocità del tuo dispositivo.
opzione-ritmo = Priorità
opzione-ritmo-nota = Fluidità: 60 immagini al secondo. Nitidezza: 30, ma più definite.
opzione-scossa = Tremolio della visuale
opzione-scossa-nota = Quanto trema la visuale quando i colpi sono forti.
opzione-scossa-calma = Con la visuale calma non trema mai.
opzione-schermo = Schermo intero
opzione-schermo-nota = Durante il gioco puoi usare anche il tasto { $schermo }.
opzione-schermo-nota-tocco = Nasconde le barre del browser e lascia più posto alla foresta.
opzione-volume = Volume generale
opzione-volume-nota = Vale per tutto quello che senti.
opzione-musica = Musica
opzione-musica-nota = Accompagna il viaggio, le lotte e i Signori.
opzione-foresta = Voci della foresta
opzione-foresta-nota = Vento, acqua, uccelli e insetti.
opzione-effetti = Effetti
opzione-effetti-nota = Passi, colpi e superpoteri.
opzione-fluidita = Fluidità
opzione-nitidezza = Nitidezza
opzione-si = Sì
opzione-no = No

# I tasti. I nomi degli altri comandi sono quelli della pagina «Comandi» e della pausa.
tasti-avanti = Avanti
tasti-indietro = Indietro
tasti-sinistra = A sinistra
tasti-destra = A destra
tasti-azione = Attacca, afferra, parla
tasti-arma-uno = Prima arma
tasti-arma-due = Seconda arma
tasti-cura = Bevi la Linfa
tasti-viaggio = Vai alla meta
tasti-nota = Scegli un comando, poi premi il suo nuovo tasto.
tasti-attesa = Premi un tasto…
tasti-scegli = Premi il nuovo tasto. Esc annulla.
tasti-scambiati = «{ $uno }» e «{ $altro }» si sono scambiati i tasti.
tasti-occupato = Questo tasto serve al browser o al sistema: scegline un altro.
tasti-ripristina = Ripristina i tasti

## Superpoteri

superpoteri-titolo = Superpoteri
superpoteri-costo = Consuma { $energia } di Energia
superpoteri-grado = Grado
superpoteri-livello = Dal livello
superpoteri-ricarica = Ricarica

# Che cosa migliora con i livelli. Davanti al valore, per esempio «Raggio  7 m».
grado-uno = I
grado-due = II
grado-tre = III
grado-danni = Danni
grado-danni-ondata = Danni di ogni ondata
grado-raggio = Raggio
grado-lunghezza = Distanza
grado-larghezza = Larghezza
grado-durata = Durata
grado-rallenta = Rallenta per
grado-stordisce = Stordisce per
grado-blocco = Blocca i Robot per
grado-richiamo = Attira i nemici entro
grado-cura = Vita recuperata
grado-sciami = Gruppi di lucciole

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
comando-lontano = Lontano, sulla bussola o sulla mappa: viaggio automatico
comando-azione = Attacca, afferra una liana, lasciati andare, raccogli un Seme, parla
comando-potere-uno = Primo superpotere
comando-potere-due = Secondo superpotere
comando-schiva = Schiva
comando-armi = Cambia arma
comando-muovi = Muoviti senza puntatore
comando-visuale = Gira la visuale. Con il touchpad vale anche Alt e trascina
comando-zoom = Avvicina o allontana la visuale
comando-linfa = Bevi la Linfa e cura le ferite
comando-viaggio = Viaggio automatico alla meta della bussola
comando-mappa = Apri la mappa o la scheda dell'eroe
comando-pausa = Pausa
comando-schermo = Schermo intero

## Comandi con le dita. Un pulsante si riconosce dal disegno che sta accanto alle parole.

tocco-corri = Trascina il pollice nella parte sinistra dello schermo: corri dove lo spingi
tocco-terreno = Tocca il terreno: corri fin lì. Tocca una scala di liane: sali fino in cima
tocco-liana = Tocca una liana: corri, salta e afferrala
tocco-nemico = Tocca un nemico per prenderlo di mira, una persona per parlarle
tocco-visuale = Trascina nella parte destra: giri la visuale
tocco-zoom = Allarga o avvicina due dita: la visuale si avvicina o si allontana
tocco-azione = Il pulsante grande: attacca, afferra una liana, lasciati andare, raccogli un Seme, parla
tocco-poteri = I tuoi due superpoteri. L'anello mostra quando sono di nuovo pronti
tocco-schiva = Schiva
tocco-armi = Cambia arma: il pulsante mostra quella a riposo
tocco-linfa = Bevi la Linfa e cura le ferite
tocco-pagine = In alto a destra: la mappa, la scheda dell'eroe e la pausa
tocco-viaggio = Tocca la bussola o un punto lontano: viaggio automatico

# Come si chiamano i pulsanti dentro una frase, per esempio «premi { $azione } e lasciati andare».
tocco-nome-azione = il pulsante grande
tocco-nome-schivata = il pulsante della schivata
tocco-nome-fiala = la fiala
tocco-nome-armi = il pulsante delle armi
tocco-nome-mappa = il pulsante della mappa
tocco-nome-scheda = il pulsante della scheda
tocco-nome-pausa = il pulsante della pausa

# Come in gioco.ftl, ma senza tasti
arma-arco-tocco = Colpisce da lontano. Tieni premuto il pulsante grande per tenderlo: il tiro carico trapassa i nemici.

## Riconoscimenti

riconoscimenti-titolo = Riconoscimenti
riconoscimenti-gioco = Il gioco
riconoscimenti-gioco-testo = Storia, foresta, nemici, suoni e musica sono stati creati apposta per questa avventura.
riconoscimenti-motore = Il motore
riconoscimenti-motore-testo = Scritto in Rust con Bevy (MIT, Apache 2.0). Tutte le licenze: cartella «licenze».
riconoscimenti-motore-app = Scritto in Rust con Bevy (MIT, Apache 2.0). Tutte le licenze sono nel file dell'app, cartella «assets/licenze».
riconoscimenti-superfici = Superfici e foglie della foresta
riconoscimenti-superfici-testo = Fotografie di Poly Haven (CC0 1.0).
riconoscimenti-corpi = Corpi e movimenti degli eroi
riconoscimenti-corpi-testo = Universal Base Characters e Universal Animation Library di Quaternius (CC0 1.0).
riconoscimenti-lettere = Caratteri
riconoscimenti-lettere-testo = Cantarell, di The Cantarell Authors (SIL Open Font License 1.1).
riconoscimenti-privacy = I tuoi dati
riconoscimenti-privacy-testo = Il gioco non raccoglie dati e non ne invia a nessuno. La partita resta sul tuo dispositivo o, nel browser, sul computer che ospita il gioco.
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
guasto-telefono =
    Il gioco si è fermato. La partita salvata non è andata persa: riapri il gioco e tocca Continua.

    Se succede ogni volta, installa gli aggiornamenti di Android e riprova. Se non basta, apri il gioco nel browser o su un altro dispositivo.

    Dettaglio tecnico: { $motivo }
guasto-telefono-vecchio =
    Questo dispositivo è troppo vecchio per il gioco: il suo chip grafico non conosce Vulkan. Apri il gioco nel browser o su un altro dispositivo.

    Dettaglio tecnico: { $motivo }
guasto-iphone =
    Il gioco si è fermato. La partita salvata non è andata persa: chiudi il gioco, riaprilo e tocca Continua.

    Se succede ogni volta, installa gli aggiornamenti del dispositivo e riprova. Se non basta, apri il gioco nel browser o su un altro dispositivo.

    Dettaglio tecnico: { $motivo }
guasto-chiudi = Chiudi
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
