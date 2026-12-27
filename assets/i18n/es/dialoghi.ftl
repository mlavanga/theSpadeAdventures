# Conversations of the village, answers, quests and gifts (crates/quests).
# assets/data/people.ron says who says what, and when; the quests and their gifts are in assets/data/quests.ron.
#
# A line has at most 160 characters: so many fit into the three lines of the window.
# Every text may use { $nome } (of the hero) and the keys that the player has chosen: { $azione }, { $potere_uno }, { $potere_due },
# { $schiva }, { $cura } and so on (the names are those of ts_core::Control). With fingers they are the names of buttons or of superpowers.
# No word depends on whether the hero is a woman or a man.

## Answers. The first two stand below every line without a choice: «Seguir», and at the end «Nos vemos».

risposta-avanti = Seguir
risposta-ciao = Nos vemos
risposta-salgo = De acuerdo, subo
risposta-so-gia = Ya sé arreglármelas
risposta-accetto = Yo me encargo
risposta-dopo = Más tarde
risposta-mapinguari = Háblame del Mapinguari
risposta-colosso = Háblame del Coloso
risposta-re = Háblame del Rey

## Mirta, the Seed Keeper: dry, warm, an enemy of haste

dialogo-mirta-inizio-1 = Aquí estás, { $nome }. Los árboles contienen el aliento, ¿lo notas? El Corazón de la Selva late cada vez más despacio.
dialogo-mirta-inizio-2 = Tres Semillas Antiguas le daban vida. Una acabó en el barro de los Troles, otra entre las máquinas del Campamento, otra en las telarañas de la Guarida.
dialogo-mirta-inizio-3 = Una Semilla confía en una sola mano: por eso vas tú, mientras el resto de la Compañía de las Espadas defiende la aldea.
dialogo-mirta-inizio-4 = Pero antes, muéstrame cómo te mueves entre las ramas. Sube a nuestra plataforma: la escalera de lianas cuelga del tronco grande.
dialogo-mirta-scala = La escalera de lianas cuelga del tronco grande. Basta con señalarla: del resto se encargan las manos.
dialogo-mirta-liana = Desde la plataforma, señala una liana en flor. Cuando te lleve hacia adelante, pulsa { $azione } y suéltate.
dialogo-mirta-magia = Ahora, tus superpoderes: primero { $potere_uno } y después { $potere_due }. Sin miedo: aquí no le harás daño a nadie.
dialogo-mirta-pronto = Ya he visto bastante: las lianas confían en ti. Toma esto.
dialogo-mirta-salta = Cabeza dura, como todos en la Compañía. Al menos llévate esto.
dialogo-mirta-linfa = Es Savia de la Gran Ceiba. Cuando te falten las fuerzas, pulsa { $cura } y bebe. Cada Altar vuelve a llenarte los frascos.
dialogo-mirta-parti = Sigue la señal dorada: te lleva a la primera Semilla. Pero antes de irte, escucha a los tuyos: cada uno carga con un peso en el corazón.
dialogo-mirta-cerca = La primera Semilla duerme en el Fangal. Los Troles son lentos, pero no dejes que te rodeen.
dialogo-mirta-un-seme = Una Semilla vuelve a estar en buenas manos. Anoche sentí moverse las raíces bajo mis pies.
dialogo-mirta-due-semi = ¡Dos Semillas! Las hojas de la Gran Ceiba han recuperado el color. Solo falta la última. Sin prisa: la prisa hace ruido.
dialogo-mirta-tre-semi = ¡Las tres Semillas! Ahora sí que puedes correr: plántalas entre las raíces de la Gran Ceiba. Nosotros escucharemos desde aquí.
dialogo-mirta-fine-1 = ¿Lo oyes? Vuelve a latir. Hacía años que no dormía tan bien. Gracias, { $nome }.
dialogo-mirta-fine-2 = Quédate cuanto quieras: aquí siempre hay sopa caliente y una historia sin terminar.

# The three Lords. The request follows the lines about the Seeds, or those of the ending. These lines have at most 140 characters.
dialogo-mirta-signori-1 = Hay algo más. Tres Señores se han quedado con las tierras más oscuras de la selva, y no las sueltan.
dialogo-mirta-signori-2 = El Mapinguari está en el Claro de los Huesos, el Coloso Talador en la Explanada de los Tocones, el Rey del Fangal en el Trono de Barro.
dialogo-mirta-signori-3 = Nadie te obliga: el Corazón volverá a arder aunque los dejes en paz. Pero mientras sigan ahí, la selva dormirá mal.
dialogo-mirta-signori-ancora = El Corazón late aunque ellos anden sueltos. Pero un Corazón que late merece una selva sin amos.
dialogo-mirta-signori-rinvio = Sabia respuesta. Esos no se escapan: vuelve cuando te sientas más fuerte.
dialogo-mirta-signori-attesa = Un Señor no se tambalea ni huye. Pero antes de cada golpe se prepara, y ese momento es tuyo. ¿De cuál te hablo?
dialogo-mirta-signori-da-te = Esperaba que te enfrentaras a los tres Señores de la selva… ¡y ya los has vencido, sin decirle nada a nadie!
dialogo-mirta-signori-grazie-1 = Los tres. ¡Y tú sigues aquí! Lo contaremos durante cien años, y cada vez serán un poco más altos.
dialogo-mirta-signori-grazie-2 = La selva respira hasta en sus rincones más oscuros. Esta noche se baila, y no acepto excusas.
dialogo-mirta-mapinguari-1 = Un solo ojo, dos bocas y un olor que llega antes que él. Da saltos larguísimos, y tras cada uno necesita un momento para recuperarse.
dialogo-mirta-mapinguari-2 = Cuando está herido, la boca del vientre escupe veneno: hazte a un lado y golpéalo mientras recupera el aliento.
dialogo-mirta-mapinguari-dopo-1 = ¡El Mapinguari ha caído! Anoche el viento venía de la Guarida y, por primera vez, no apestaba.
dialogo-mirta-mapinguari-dopo-2 = De niña me decían que nunca lo mirara al ojo. A ti, por lo que veo, no te lo dijo nadie.
dialogo-mirta-colosso-1 = Una máquina alta como una casa, con una sierra en lugar de mano. Solo tiene un defecto: no sabe frenar.
dialogo-mirta-colosso-2 = Ponte delante de un tronco, espera a que embista y apártate: el Coloso se estrellará y quedará aturdido.
dialogo-mirta-colosso-dopo-1 = El Coloso se ha detenido: me lo dijo el silencio. Hacía años que no oía crecer la hierba.
dialogo-mirta-colosso-dopo-2 = En la Explanada hay tocones más viejos que yo. Iré a saludarlos, uno por uno.
dialogo-mirta-re-1 = El Rey del Fangal se cree dueño de cada charco. Cuando levanta los brazos, la tierra tiembla: mantén la distancia.
dialogo-mirta-re-2 = Después del golpe queda indefenso un momento: corre hacia él. Y si el barro burbujea bajo tus pies, apártate enseguida.
dialogo-mirta-re-dopo-1 = El Rey, sin corona… Las ranas estuvieron de fiesta toda la noche. No pegué ojo y, por una vez, no me quejo.
dialogo-mirta-re-dopo-2 = Eso sí, quítate ese barro de encima. Aquí acabamos de barrer.

## Ambra, the Huntress: few words, a little mockery, open ears

dialogo-ambra-offerta-1 = Silencio un momento… Escucha. Silbidos, trinos, algún grillo. Pero ni un tucán.
dialogo-ambra-offerta-2 = Los Monstruos han tejido sus telas hasta en las copas, y los tucanes se han ido. Eran mis centinelas: ahora ya no sé por dónde llega el peligro.
dialogo-ambra-offerta-3 = Ahuyenta a tres Monstruos y luego vuela en tres lianas seguidas sin tocar el suelo. Que los tucanes vean que ya pueden volver.
dialogo-ambra-rinvio = Está bien. Los tucanes no se escapan: ya se han escapado.
dialogo-ambra-mostri = ¿Las arañas saltan? Espera a que aterricen: por un instante se quedan quietas.
dialogo-ambra-liane = Los Monstruos ya lo han entendido. Ahora las lianas: tres seguidas. Las plataformas valen, el suelo no.
dialogo-ambra-grazie-1 = ¿Lo oyes? ¡El primer tucán en un mes! Arma un escándalo terrible. Es precioso.
dialogo-ambra-grazie-2 = Toma esta pluma de halcón: tus superpoderes volverán más rápido.
dialogo-ambra-dopo = Si los pájaros callan de golpe, detente. Es su manera de gritar.
dialogo-ambra-fine = Mañana te reto: de aquí a la Gran Ceiba, solo lianas. Quien toque el suelo, cocina.

## Toro, the Guardian: a gentle giant who is ashamed of being moved

dialogo-toro-offerta-1 = Aquí falta algo, { $nome }: la campana de la aldea.
dialogo-toro-offerta-2 = Se la llevaron los Troles, de noche. Les gusta el ruido, creo. Pero era ella quien nos avisaba del peligro: desde entonces dormimos con un ojo abierto.
dialogo-toro-offerta-3 = Yo no puedo dejar la aldea. Detén a dos Troles: uno de ellos la llevará encima.
dialogo-toro-rinvio = Cuando quieras. Yo de aquí no me muevo.
dialogo-toro-troll = Un Trol levanta los puños antes de golpear. En ese momento rueda con { $schiva }, y luego pega fuerte.
dialogo-toro-grazie-1 = ¡Oye cómo canta! Está un poco abollada. Como yo.
dialogo-toro-grazie-2 = Ya nadie nos tomará por sorpresa. Esto es para ti, un nudo de mi roble: te endurecerá la corteza.
dialogo-toro-dopo = La campana suena cada vez que vuelves a casa. Se lo pedí yo.
dialogo-toro-fine = He llorado un poquito. Pero no se lo digas a los demás.

## Iara, the Water Shaman: speaks in pictures and is never in a hurry

dialogo-iara-offerta-1 = El agua lo recuerda todo, { $nome }. Incluso a quien la ha olvidado.
dialogo-iara-offerta-2 = Los Altares nacieron de los manantiales. Ahora su luz es débil, porque ya nadie se detiene a escucharlos.
dialogo-iara-offerta-3 = Detente en tres Altares distintos. Basta un momento: el agua reconoce a quien sabe esperar.
dialogo-iara-rinvio = El agua tiene paciencia. Yo también.
dialogo-iara-altari = Busca las luces verdes entre los árboles. Cada Altar tiene una voz, y tres voces hacen un canto.
dialogo-iara-grazie-1 = Sí… ahora cantan juntos. ¿Lo sientes tú también, bajo los pies?
dialogo-iara-grazie-2 = En esta caracola cabe más Savia de lo que parece. Llévala contigo.
dialogo-iara-dopo = Cuando no sepas adónde ir, sigue el agua. Cuando no sepas quién eres, detente a su lado.
dialogo-iara-fine = Esta mañana el río cambió de voz. Se reía.

## Zeno, the Inventor: talks to the machines first, then to people

dialogo-zeno-offerta-1 = ¡Alto! Tú no: el tornillo. Estaba a punto de caerse.
dialogo-zeno-offerta-2 = A ver: cada Robot tiene un corazón de cobre que gira solo. Con tres de esos enciendo una lucecita en cada escalera de la selva.
dialogo-zeno-offerta-3 = Derriba a tres Robots y luego pasa por el Campamento de Acero: quiero saber si su generador sigue girando.
dialogo-zeno-rinvio = Sin prisa. Mientras tanto, yo sigo peleándome con este resorte.
dialogo-zeno-robot = Los drones siempre se lanzan en línea recta. Un paso a un lado y son tuyos. Elegante, ¿no?
dialogo-zeno-cantiere = ¡Ya están los corazones de cobre! Solo falta echarle un vistazo al Campamento de Acero.
dialogo-zeno-grazie-1 = ¿Sigue girando, dices? No por mucho tiempo: conozco su frecuencia. Tres, dos, uno… ¡Silencio!
dialogo-zeno-grazie-2 = Desde hoy, cada escalera de lianas tiene su lucecita. Y este corazón de cobre es para ti: guarda un poco de energía de reserva.
dialogo-zeno-dopo = ¿Las lucecitas parpadean? Es normal. Casi siempre.
dialogo-zeno-fine = ¡Todas las máquinas se han detenido a la vez! Ya estoy pensando en una que toque la flauta.

## Quests: the title, and what is to be done now. { $fatti } and { $tutti } say how much of it is done.

incarico-semi = Las tres Semillas Antiguas
incarico-semi-trova = Encuentra las Semillas Antiguas: { $fatti } de { $tutti }
incarico-semi-pianta = Planta las Semillas al pie de la Gran Ceiba

incarico-passi = Primeros pasos
incarico-passi-parla = Habla con Mirta
incarico-passi-sali = Sube a la plataforma
incarico-passi-vola = Lánzate con una liana
incarico-passi-primo = Usa el primer superpoder: { $potere_uno }
incarico-passi-secondo = Usa el segundo superpoder: { $potere_due }
incarico-passi-torna = Vuelve con Mirta

incarico-rami = Voces entre las ramas
incarico-rami-mostri = Ahuyenta a los Monstruos: { $fatti } de { $tutti }
incarico-rami-liane = Vuela de liana en liana sin tocar el suelo: { $fatti } de { $tutti }
incarico-rami-torna = Vuelve con Ambra

incarico-campana = La campana robada
incarico-campana-troll = Detén a los Troles: { $fatti } de { $tutti }
incarico-campana-torna = Devuélvele la campana a Toro

incarico-acque = El agua recuerda
incarico-acque-altari = Detente en Altares distintos: { $fatti } de { $tutti }
incarico-acque-torna = Vuelve con Iara

incarico-ferri = Corazones de cobre
incarico-ferri-robot = Derriba a los Robots: { $fatti } de { $tutti }
incarico-ferri-cantiere = Llega al Campamento de Acero
incarico-ferri-torna = Vuelve con Zeno

incarico-signori = Los tres Señores
incarico-signori-sfida = Derrota a los Señores de la selva: { $fatti } de { $tutti }
incarico-signori-torna = Vuelve con Mirta

## Gifts: the name, and what they give for good. { $parte } and { $fiale } come from assets/data/rules.ron.

dono-piuma = Pluma de Halcón
dono-piuma-effetto = La Recarga de los superpoderes dura un { $parte }% menos.
dono-nodo = Nudo de Roble
dono-nodo-effetto = Tienes un { $parte }% más de Vida.
dono-conchiglia = Caracola del Río
dono-conchiglia-effetto = Llevas contigo { $fiale } frascos de Savia más.
dono-cuore = Corazón de Cobre
dono-cuore-effetto = Tienes un { $parte }% más de Energía.
