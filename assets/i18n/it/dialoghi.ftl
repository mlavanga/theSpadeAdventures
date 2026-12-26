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
risposta-mapinguari = Parlami del Mapinguari
risposta-colosso = Parlami del Colosso
risposta-re = Parlami del Re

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

# I tre Signori. La richiesta comincia dopo le battute sui Semi, o dopo quelle della fine. Queste battute contano al massimo 140 caratteri.
dialogo-mirta-signori-1 = C'è dell'altro. Tre Signori si sono presi le terre più buie della foresta, e non le lasciano a nessuno.
dialogo-mirta-signori-2 = Il Mapinguari sta nella Radura delle Ossa, il Colosso Disboscatore nel Piazzale dei Ceppi, il Re della Fangaia sul Trono di Fango.
dialogo-mirta-signori-3 = Nessuno ti obbliga: il Cuore si riaccenderà anche se li lasci stare. Ma finché restano lì, la foresta dormirà sempre male.
dialogo-mirta-signori-ancora = Il Cuore batte anche con loro in giro. Ma un Cuore che batte merita una foresta senza padroni.
dialogo-mirta-signori-rinvio = Saggia risposta. Quelli non scappano: torna quando ti sentirai più forte.
dialogo-mirta-signori-attesa = Un Signore non barcolla e non scappa. Ma prima di ogni colpo si prepara, e quel momento è tuo. Di chi vuoi sapere?
dialogo-mirta-signori-da-te = Volevo chiederti di affrontare i tre Signori della foresta… e tu li hai già battuti, senza dire niente a nessuno!
dialogo-mirta-signori-grazie-1 = Tutti e tre. E tu sei ancora qui! La racconteremo per cent'anni, e a ogni racconto saranno un po' più alti.
dialogo-mirta-signori-grazie-2 = La foresta respira fin nei suoi angoli più bui. Stasera si balla, e non accetto scuse.
dialogo-mirta-mapinguari-1 = Un occhio solo, due bocche, e un odore che arriva prima di lui. Fa salti lunghissimi, e dopo ognuno gli serve un attimo per riprendersi.
dialogo-mirta-mapinguari-2 = Quando è ferito, la bocca sul ventre soffia veleno: spostati di lato, e colpiscilo mentre riprende fiato.
dialogo-mirta-mapinguari-dopo-1 = Il Mapinguari è caduto! Stanotte il vento veniva dalla Tana, e per la prima volta non puzzava.
dialogo-mirta-mapinguari-dopo-2 = Da bambina mi dicevano di non guardarlo mai nell'occhio. A te, vedo, non l'ha detto nessuno.
dialogo-mirta-colosso-1 = Una macchina alta come una casa, con una sega al posto di una mano. Ha un difetto solo: non sa frenare.
dialogo-mirta-colosso-2 = Mettiti davanti a un tronco, aspetta che carichi e scansati: il Colosso andrà a sbattere, e resterà stordito.
dialogo-mirta-colosso-dopo-1 = Il Colosso è fermo: l'ho capito dal silenzio. Non sentivo crescere l'erba da anni.
dialogo-mirta-colosso-dopo-2 = Nel Piazzale ci sono ceppi più vecchi di me. Andrò a salutarli, uno per uno.
dialogo-mirta-re-1 = Il Re della Fangaia si crede il padrone di ogni pozzanghera. Quando alza le braccia la terra trema: tieniti a distanza.
dialogo-mirta-re-2 = Dopo il colpo resta senza difese per un momento: corri da lui. E se il fango ribolle sotto i tuoi piedi, spostati subito.
dialogo-mirta-re-dopo-1 = Il Re senza corona… Le rane hanno fatto festa tutta la notte. Non ho chiuso occhio, e per una volta non mi lamento.
dialogo-mirta-re-dopo-2 = Togliti il fango di dosso, però. Qui abbiamo appena spazzato.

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

incarico-signori = I tre Signori
incarico-signori-sfida = Sconfiggi i Signori della foresta: { $fatti } su { $tutti }
incarico-signori-torna = Torna da Mirta

## Doni: il nome, e che cosa danno per sempre. { $parte } e { $fiale } vengono da assets/data/rules.ron.

dono-piuma = Piuma di Falco
dono-piuma-effetto = La Ricarica dei superpoteri dura il { $parte }% in meno.
dono-nodo = Nodo di Quercia
dono-nodo-effetto = Hai il { $parte }% di Vita in più.
dono-conchiglia = Conchiglia del Fiume
dono-conchiglia-effetto = Porti con te { $fiale } fiale di Linfa in più.
dono-cuore = Cuore di Rame
dono-cuore-effetto = Hai il { $parte }% di Energia in più.
