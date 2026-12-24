# Dialoghi del villaggio, risposte, incarichi e doni (crates/quests).
# Chi dice che cosa, e quando, sta in assets/data/people.ron; gli incarichi e i loro doni stanno in assets/data/quests.ron.
#
# Una battuta conta al massimo 160 caratteri: tanti ne entrano nelle tre righe della finestra.
# Ogni testo può usare { $nome } (dell'eroe) e i tasti scelti da chi gioca: { $azione }, { $potere_uno }, { $potere_due }, { $schiva },
# { $cura } e così via (i nomi sono quelli di ts_core::Control).
# Nessuna parola dipende dal fatto che l'eroe sia una donna o un uomo.

## Risposte. Le prime due stanno sotto ogni battuta senza scelta: «Avanti», e alla fine «A presto».

risposta-avanti = Avanti
risposta-ciao = A presto
risposta-salgo = Va bene, salgo
risposta-so-gia = So già cavarmela
risposta-accetto = Ci penso io
risposta-dopo = Più tardi

## Mirta, la Custode dei Semi: asciutta, affettuosa, nemica della fretta

dialogo-mirta-inizio-1 = Eccoti, { $nome }. Il bosco trattiene il respiro, lo senti? Il Cuore della Foresta batte sempre più piano.
dialogo-mirta-inizio-2 = Tre Semi Antichi lo tenevano in vita. Uno è finito nel fango dei Troll, uno tra le macchine del Cantiere, uno tra le ragnatele della Tana.
dialogo-mirta-inizio-3 = Un Seme si fida di una mano sola: per questo parti tu, mentre gli altri della Compagnia delle Spade difendono il villaggio.
dialogo-mirta-inizio-4 = Prima, però, fammi vedere come ti muovi tra i rami. Sali sulla nostra piattaforma: la scala di liane pende dal tronco grande.
dialogo-mirta-scala = La scala di liane pende dal tronco grande. Basta un clic: al resto pensano le mani.
dialogo-mirta-liana = Dalla piattaforma, un clic su una liana fiorita. Quando ti porta in avanti, premi { $azione } e lasciati andare.
dialogo-mirta-magia = Adesso i tuoi superpoteri: { $potere_uno } per il primo, { $potere_due } per il secondo. Qui non fai male a nessuno.
dialogo-mirta-pronto = Ho visto abbastanza: le liane si fidano di te. Prendi questa.
dialogo-mirta-salta = Testa dura, come tutti nella Compagnia. Allora prendi almeno questa.
dialogo-mirta-linfa = È Linfa della Grande Ceiba. Quando ti mancano le forze, premi { $cura } e bevi. Ogni Altare ti riempie di nuovo le fiale.
dialogo-mirta-parti = Segui il segno dorato: ti porta al primo Seme. Ma prima di partire ascolta i tuoi compagni: ognuno di loro ha un peso sul cuore.
dialogo-mirta-cerca = Il primo Seme dorme nella Fangaia. I Troll sono lenti, ma non farti chiudere in mezzo.
dialogo-mirta-un-seme = Un Seme è di nuovo in buone mani. Stanotte ho sentito le radici muoversi sotto i miei piedi.
dialogo-mirta-due-semi = Due Semi! Le foglie della Grande Ceiba hanno ripreso colore. Manca solo l'ultimo: niente fretta, la fretta fa rumore.
dialogo-mirta-tre-semi = Tutti e tre i Semi! Adesso sì che puoi correre: piantali tra le radici della Grande Ceiba. Noi ascolteremo da qui.
dialogo-mirta-fine-1 = Lo senti? Batte di nuovo. Erano anni che non dormivo così bene. Grazie, { $nome }.
dialogo-mirta-fine-2 = Resta quanto vuoi: qui c'è sempre una zuppa calda, e una storia da finire.

## Ambra, la Cacciatrice: poche parole, un po' di scherno, orecchie aperte

dialogo-ambra-offerta-1 = Un attimo di silenzio… Ascolta. Qualche grillo, e poi più niente: nessuno canta.
dialogo-ambra-offerta-2 = I Mostri hanno teso le loro tele fin tra le chiome, e gli uccelli se ne sono andati. Senza il loro canto non so più da dove arriva il pericolo.
dialogo-ambra-offerta-3 = Scaccia tre Mostri, poi vola su tre liane di fila senza toccare terra. Gli uccelli devono vedere che lassù si può tornare.
dialogo-ambra-rinvio = Va bene. Il silenzio non scappa.
dialogo-ambra-mostri = I ragni saltano? Aspetta che atterrino: per un istante restano immobili.
dialogo-ambra-liane = I Mostri hanno capito. Adesso le liane: tre di fila. Le piattaforme vanno bene, la terra no.
dialogo-ambra-grazie-1 = Li senti? Il primo tucano dopo un mese! Fa un baccano terribile. È bellissimo.
dialogo-ambra-grazie-2 = Tieni questa piuma di falco: i tuoi superpoteri torneranno più in fretta.
dialogo-ambra-dopo = Se gli uccelli tacciono all'improvviso, fermati. È il loro modo di gridare.
dialogo-ambra-fine = Domani ti sfido: da qui alla Grande Ceiba, solo liane. Chi tocca terra cucina.

## Toro, il Guardiano: un gigante gentile che si vergogna di commuoversi

dialogo-toro-offerta-1 = Guarda lì, { $nome }: la trave c'è, la corda c'è. La campana no.
dialogo-toro-offerta-2 = L'hanno presa i Troll, di notte. A loro piace il rumore, credo. Ma era lei ad avvisarci dei pericoli: da allora qui si dorme con un occhio solo.
dialogo-toro-offerta-3 = Io non posso lasciare il villaggio. Ferma due Troll: uno di loro l'avrà con sé.
dialogo-toro-rinvio = Quando vuoi. Io da qui non mi muovo.
dialogo-toro-troll = Un Troll alza i pugni prima di colpire. In quel momento rotola via con { $schiva }, poi picchia forte.
dialogo-toro-grazie-1 = Senti come canta! È un po' ammaccata. Come me.
dialogo-toro-grazie-2 = Adesso nessuno ci coglie più di sorpresa. Questo è per te, un nodo della mia quercia: ti farà la scorza più dura.
dialogo-toro-dopo = La campana suona ogni volta che torni a casa. Gliel'ho chiesto io.
dialogo-toro-fine = Ho pianto un pochino. Ma non dirlo agli altri.

## Iara, la Sciamana delle Acque: parla per immagini e non ha mai fretta

dialogo-iara-offerta-1 = L'acqua ricorda tutto, { $nome }. Ricorda anche chi l'ha dimenticata.
dialogo-iara-offerta-2 = Gli Altari sono nati dalle sorgenti. Ora la loro luce è debole, perché nessuno si ferma più ad ascoltarli.
dialogo-iara-offerta-3 = Fermati a tre Altari diversi. Basta un momento: l'acqua riconosce chi sa aspettare.
dialogo-iara-rinvio = L'acqua ha pazienza. Anch'io.
dialogo-iara-altari = Cerca le luci verdi tra gli alberi. Ogni Altare ha una voce, e tre voci fanno un canto.
dialogo-iara-grazie-1 = Sì… adesso cantano insieme. Lo senti anche tu, sotto i piedi?
dialogo-iara-grazie-2 = Questa conchiglia contiene più Linfa di quanto sembri. Portala con te.
dialogo-iara-dopo = Quando non sai dove andare, segui l'acqua. Quando non sai chi sei, fermati accanto a lei.
dialogo-iara-fine = Stamattina il fiume ha cambiato voce. Rideva.

## Zeno, l'Inventore: parla prima con le macchine, poi con le persone

dialogo-zeno-offerta-1 = Alt! Non tu: la vite. Stava per cadere di sotto.
dialogo-zeno-offerta-2 = Allora: ogni Robot ha un cuore di rame che gira da solo. Con tre di quelli accendo una lucina su ogni scala della foresta.
dialogo-zeno-offerta-3 = Abbatti tre Robot, poi passa dal Cantiere d'Acciaio: voglio sapere se il loro generatore gira ancora.
dialogo-zeno-rinvio = Nessuna fretta. Io intanto litigo con questa molla.
dialogo-zeno-robot = I droni si tuffano sempre dritti. Un passo di lato, e sono tuoi. Elegante, no?
dialogo-zeno-cantiere = I cuori di rame ci sono! Manca solo un'occhiata al Cantiere d'Acciaio.
dialogo-zeno-grazie-1 = Gira ancora, dici? Non per molto: conosco la sua frequenza. Tre, due, uno… Silenzio!
dialogo-zeno-grazie-2 = Da oggi ogni scala di liane ha la sua lucina. E questo cuore di rame è per te: tiene da parte un po' di energia.
dialogo-zeno-dopo = Le lucine sfarfallano? È normale. Quasi sempre.
dialogo-zeno-fine = Le macchine si sono fermate tutte insieme! Ne ho già in mente una che suona il flauto.

## Incarichi: il titolo, e che cosa c'è da fare adesso. { $fatti } e { $tutti } dicono a che punto si è.

incarico-semi = I tre Semi Antichi
incarico-semi-trova = Trova i Semi Antichi: { $fatti } su { $tutti }
incarico-semi-pianta = Pianta i Semi tra le radici della Grande Ceiba

incarico-passi = Primi passi
incarico-passi-parla = Parla con Mirta
incarico-passi-sali = Sali sulla piattaforma
incarico-passi-vola = Lanciati con una liana
incarico-passi-primo = Usa il primo superpotere: { $potere_uno }
incarico-passi-secondo = Usa il secondo superpotere: { $potere_due }
incarico-passi-torna = Torna da Mirta

incarico-rami = Voci tra i rami
incarico-rami-mostri = Scaccia i Mostri: { $fatti } su { $tutti }
incarico-rami-liane = Vola di liana in liana senza toccare terra: { $fatti } su { $tutti }
incarico-rami-torna = Torna da Ambra

incarico-campana = La campana rubata
incarico-campana-troll = Ferma i Troll: { $fatti } su { $tutti }
incarico-campana-torna = Riporta la campana a Toro

incarico-acque = L'acqua ricorda
incarico-acque-altari = Fermati ad Altari diversi: { $fatti } su { $tutti }
incarico-acque-torna = Torna da Iara

incarico-ferri = Cuori di rame
incarico-ferri-robot = Abbatti i Robot: { $fatti } su { $tutti }
incarico-ferri-cantiere = Raggiungi il Cantiere d'Acciaio
incarico-ferri-torna = Torna da Zeno

## Doni: il nome, e che cosa danno per sempre. { $parte } e { $fiale } vengono da assets/data/rules.ron.

dono-piuma = Piuma di Falco
dono-piuma-effetto = La Ricarica dei superpoteri dura il { $parte }% in meno.
dono-nodo = Nodo di Quercia
dono-nodo-effetto = Hai il { $parte }% di Vita in più.
dono-conchiglia = Conchiglia del Fiume
dono-conchiglia-effetto = Porti con te { $fiale } fiale di Linfa in più.
dono-cuore = Cuore di Rame
dono-cuore-effetto = Hai il { $parte }% di Energia in più.
