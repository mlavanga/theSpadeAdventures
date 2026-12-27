# Nomi che compaiono in più schermate: eroi, armi, superpoteri, nemici, luoghi, livelli di difficoltà, tasti.
# Glossario: Vita, Energia, Ricarica, Superpotere, Liana, Altare, Salvataggio, Seme Antico. Si dà del tu al giocatore.

titolo = TheSpade Adventures

## Eroi: nome, ruolo, storia

eroe-ambra = Ambra
eroe-ambra-ruolo = la Cacciatrice
eroe-ambra-storia = Agile e silenziosa, conosce ogni ramo della foresta. Colpisce da lontano e sparisce prima della risposta.

eroe-toro = Toro
eroe-toro-ruolo = il Guardiano
eroe-toro-storia = Robusto come un albero secolare. È lento, ma ogni suo colpo fa tremare la terra.

eroe-iara = Iara
eroe-iara-ruolo = la Sciamana delle Acque
eroe-iara-storia = I fiumi le parlano e lei risponde. Cura le ferite e scaglia la forza della corrente contro i nemici.

eroe-zeno = Zeno
eroe-zeno-ruolo = l'Inventore
eroe-zeno-storia = Smonta le macchine degli invasori e ne fa meraviglie. Nessun Robot è al sicuro vicino a lui.

## Chi vive nel villaggio. I guardiani hanno i nomi degli eroi.

persona-mirta = Mirta
persona-mirta-ruolo = la Custode dei Semi

## Armi: nome e uso

arma-arco_di_ossidiana = Arco di Ossidiana
arma-arco_di_ossidiana-uso = Colpisce da lontano. Tieni premuto { $azione } per tenderlo: il tiro carico trapassa i nemici.
arma-lame_gemelle = Lame Gemelle
arma-lame_gemelle-uso = Tre colpi rapidi, uno dopo l'altro. Perfette da vicino.
arma-martello_sismico = Martello Sismico
arma-martello_sismico-uso = Lento e devastante: colpisce davanti e di lato, respinge e stordisce.
arma-ascia_bipenne = Ascia Bipenne
arma-ascia_bipenne-uso = Due larghi fendenti, ideali contro più nemici insieme.
arma-bastone_delle_maree = Bastone delle Maree
arma-bastone_delle_maree-uso = Lancia sfere d'acqua che inseguono il bersaglio e bagnano chi gli sta accanto.
arma-falce_di_luna = Falce di Luna
arma-falce_di_luna-uso = Ampi colpi a media distanza. Il terzo è un giro completo.
arma-guanto_voltaico = Guanto Voltaico
arma-guanto_voltaico-uso = Pugni elettrici: la scarica salta sul nemico più vicino.
arma-balestra_a_rampino = Balestra a Rampino
arma-balestra_a_rampino-uso = Un dardo potente, con un rampino che trascina verso di te i nemici leggeri.

## Superpoteri: nome ed effetto. I numeri vengono da assets/data/powers.ron.
## Tra un numero e la sua misura c'è uno spazio unificatore (U+00A0), che non va mai a capo.

potere-pioggia_di_spine = Pioggia di Spine
potere-pioggia_di_spine-effetto = Una raffica di spine cade nel raggio di { $raggio } m: ferisce i nemici e li rallenta.
potere-balzo_del_giaguaro = Balzo del Giaguaro
potere-balzo_del_giaguaro-effetto = Uno scatto di { $lunghezza } m attraverso i nemici. Sei intoccabile e il colpo successivo è critico.
potere-scossa_tellurica = Scossa Tellurica
potere-scossa_tellurica-effetto = Un'onda d'urto nel raggio di { $raggio } m: ferisce i nemici e li stordisce per { $stordimento } s.
potere-corteccia_di_ferro = Corteccia di Ferro
potere-corteccia_di_ferro-effetto = Per { $durata } s subisci il { $riparo }% di danni in meno e attiri su di te i nemici vicini.
potere-marea_curativa = Marea Curativa
potere-marea_curativa-effetto = Recuperi il { $cura }% della Vita in { $durata } s e ogni effetto nocivo svanisce.
potere-spirito_dell_anaconda = Spirito dell'Anaconda
potere-spirito_dell_anaconda-effetto = Un serpente d'acqua avanza per { $lunghezza } m in linea retta: ferisce i nemici e li respinge.
potere-impulso_emp = Impulso EMP
potere-impulso_emp-effetto = Una scarica nel raggio di { $raggio } m: blocca i Robot per { $blocco } s e raddoppia i danni che subiscono. Gli altri prendono la scossa.
potere-sciame_di_lucciole = Sciame di Lucciole
potere-sciame_di_lucciole-effetto = Per { $durata } s uno sciame di lucciole meccaniche distrae i nemici e li logora.

## Nemici

nemico-ragno_tessitore = Ragno Tessitore
nemico-drone_segatore = Drone Segatore
nemico-troll_di_fango = Troll di Fango
nemico-giaguaro_d_ombra = Giaguaro d'Ombra
nemico-sentinella_trivella = Sentinella Trivella
nemico-troll_delle_radici = Troll delle Radici
nemico-pianta_carnivora = Pianta Carnivora
nemico-torretta_laser = Torretta Laser
nemico-troll_di_pietra = Troll di Pietra
nemico-mapinguari = Mapinguari
nemico-colosso_disboscatore = Colosso Disboscatore
nemico-re_della_fangaia = Re della Fangaia

## Luoghi. I nomi delle chiavi sono in assets/data/world.ron

luogo-villaggio = Il Villaggio Sospeso
luogo-fangaia = La Fangaia
luogo-cantiere = Il Cantiere d'Acciaio
luogo-tana = La Tana Profonda
luogo-ceiba = La Grande Ceiba
luogo-ninfee = Lo Stagno delle Ninfee
luogo-funghi = Il Cerchio dei Funghi
luogo-giunchi = Le Palafitte dei Giunchi
luogo-isola = L'Isola Sommersa
luogo-trono = Il Trono di Fango
luogo-sommerso = Il Bosco Sommerso
luogo-porta = La Porta di Ferro
luogo-gru = La Gru Spezzata
luogo-piazzale = Il Piazzale dei Ceppi
luogo-deposito = Il Deposito dei Tronchi
luogo-arco = L'Arco delle Radici
luogo-nido = Il Nido
luogo-radura = La Radura delle Ossa
luogo-bozzoli = La Galleria dei Bozzoli
luogo-pietre = Il Cerchio delle Pietre
luogo-sorgente = La Sorgente Nascosta
luogo-guado = Il Guado
luogo-gigante = Il Gigante Caduto
luogo-lucciole = La Conca delle Lucciole
luogo-torre = La Torre di Guardia

## Viaggi: perché l'eroe si ferma prima della meta

viaggio-interrotto = Viaggio interrotto: nemici vicini.
viaggio-fermo = Di qui non si passa.

## Difficoltà

difficolta-facile = Facile
difficolta-facile-nota = Per goderti la foresta. I nemici sono pochi e colpiscono piano, le cadute non fanno male e la Vita torna in fretta.
difficolta-medio = Medio
difficolta-medio-nota = Una vera sfida. Gruppi più numerosi, colpi più duri e cadute che lasciano il segno.
difficolta-difficile = Difficile
difficolta-difficile-nota = Solo per i più coraggiosi. Nemici forti e numerosi, e la Vita non torna mai da sola.

## Qualità grafica

qualita-auto = Automatica
qualita-basso = Bassa
qualita-medio = Media
qualita-alto = Alta
qualita-ultra = Ultra

## Lingue. Ognuna porta il suo nome in tutte le lingue: chi finisce in una che non capisce trova la strada per tornare

lingua-it = Italiano
lingua-en = English
lingua-es = Español

## Tasti, come sono scritti sulle tastiere italiane

tasto-invio = Invio
tasto-tab = Tab
tasto-maiusc = Maiusc
tasto-esc = Esc
tasto-spazio = Spazio
tasto-freccia-su = Freccia su
tasto-freccia-giu = Freccia giù
tasto-freccia-sinistra = Freccia sinistra
tasto-freccia-destra = Freccia destra
tasto-backspace = Backspace
tasto-canc = Canc
tasto-ins = Ins
tasto-inizio = Inizio
tasto-fine = Fine
tasto-pagina-su = Pag su
tasto-pagina-giu = Pag giù

## Misure

misura-secondi = { $secondi } s
misura-metri = { $metri } m
misura-percento = { $parte }%
