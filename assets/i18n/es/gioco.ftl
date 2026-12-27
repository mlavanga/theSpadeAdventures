# Names that appear on several pages: heroes, weapons, superpowers, enemies, places, difficulty, keys.
# docs/design/terms.md has the binding list of names. The player is addressed with "tú".

titolo = TheSpade Adventures

## Heroes: name, role, story

eroe-ambra = Ambra
eroe-ambra-ruolo = la Cazadora
eroe-ambra-storia = Ágil y silenciosa, conoce cada rama de la selva. Ataca de lejos y se esfuma antes de que puedan responder.

eroe-toro = Toro
eroe-toro-ruolo = el Guardián
eroe-toro-storia = Fuerte como un árbol centenario. Es lento, pero cada golpe suyo hace temblar la tierra.

eroe-iara = Iara
eroe-iara-ruolo = la Chamana de las Aguas
eroe-iara-storia = Los ríos le hablan y ella les responde. Cura las heridas y lanza la fuerza de la corriente contra sus enemigos.

eroe-zeno = Zeno
eroe-zeno-ruolo = el Inventor
eroe-zeno-storia = Desmonta las máquinas invasoras y hace maravillas con ellas. Ningún Robot está a salvo cerca de él.

## Who lives in the village. The guardians have the names of the heroes.

persona-mirta = Mirta
persona-mirta-ruolo = la Protectora de las Semillas

## Weapons: name and use

arma-arco_di_ossidiana = Arco de Obsidiana
arma-arco_di_ossidiana-uso = Ataca de lejos. Mantén pulsado { $azione } para tensarlo: el tiro cargado atraviesa enemigos.
arma-lame_gemelle = Dagas Gemelas
arma-lame_gemelle-uso = Tres golpes en un suspiro. Ideales cuerpo a cuerpo.
arma-martello_sismico = Martillo Sísmico
arma-martello_sismico-uso = Lento y devastador: golpea de frente y a los lados, empuja y aturde.
arma-ascia_bipenne = Hacha Doble
arma-ascia_bipenne-uso = Dos hachazos amplios, ideales contra varios enemigos a la vez.
arma-bastone_delle_maree = Bastón de las Mareas
arma-bastone_delle_maree-uso = Lanza esferas de agua que persiguen a su objetivo y empapan a quien esté al lado.
arma-falce_di_luna = Hoz de Luna
arma-falce_di_luna-uso = Golpes amplios a media distancia. El tercero es un giro completo.
arma-guanto_voltaico = Guante Voltaico
arma-guanto_voltaico-uso = Puños eléctricos: la descarga salta al enemigo más cercano.
arma-balestra_a_rampino = Ballesta de Garfio
arma-balestra_a_rampino-uso = Un dardo potente, con un garfio que arrastra hacia ti a los enemigos ligeros.

## Superpowers: name and effect. The numbers come from assets/data/powers.ron.
## Between a number and its unit stands a no-break space (U+00A0), so that no line ends between them.

potere-pioggia_di_spine = Lluvia de Espinas
potere-pioggia_di_spine-effetto = Una ráfaga de espinas cae en un radio de { $raggio } m: hiere a los enemigos y los ralentiza.
potere-balzo_del_giaguaro = Salto del Jaguar
potere-balzo_del_giaguaro-effetto = Saltas { $lunghezza } m a través de los enemigos, intocable. Tu siguiente golpe es crítico.
potere-scossa_tellurica = Sacudida Telúrica
potere-scossa_tellurica-effetto = Una onda de choque en un radio de { $raggio } m: hiere a los enemigos y los aturde { $stordimento } s.
potere-corteccia_di_ferro = Escudo de Corteza
potere-corteccia_di_ferro-effetto = Durante { $durata } s recibes un { $riparo }% menos de daño y atraes a los enemigos cercanos.
potere-marea_curativa = Marea Curativa
potere-marea_curativa-effetto = Recuperas el { $cura }% de la Vida en { $durata } s y desaparece todo efecto nocivo.
potere-spirito_dell_anaconda = Espíritu de la Anaconda
potere-spirito_dell_anaconda-effetto = Una serpiente de agua avanza { $lunghezza } m en línea recta: hiere y empuja a los enemigos.
potere-impulso_emp = Pulso EMP
potere-impulso_emp-effetto = Una descarga en un radio de { $raggio } m: bloquea a los Robots { $blocco } s y duplica el daño que reciben. Los demás se llevan un chispazo.
potere-sciame_di_lucciole = Enjambre de Luciérnagas
potere-sciame_di_lucciole-effetto = Durante { $durata } s, luciérnagas mecánicas distraen y desgastan a los enemigos.

## Enemies

nemico-ragno_tessitore = Araña Tejedora
nemico-drone_segatore = Dron Sierra
nemico-troll_di_fango = Trol de Barro
nemico-giaguaro_d_ombra = Jaguar de las Sombras
nemico-sentinella_trivella = Centinela Taladro
nemico-troll_delle_radici = Trol de las Raíces
nemico-pianta_carnivora = Planta Carnívora
nemico-torretta_laser = Torreta Láser
nemico-troll_di_pietra = Trol de Piedra
nemico-mapinguari = Mapinguari
nemico-colosso_disboscatore = Coloso Talador
nemico-re_della_fangaia = Rey del Fangal

## Places. The names of the keys are in assets/data/world.ron

luogo-villaggio = La Aldea Colgante
luogo-fangaia = El Fangal
luogo-cantiere = El Campamento de Acero
luogo-tana = La Guarida Profunda
luogo-ceiba = La Gran Ceiba
luogo-ninfee = El Estanque de los Nenúfares
luogo-funghi = El Círculo de los Hongos
luogo-giunchi = Los Palafitos de los Juncos
luogo-isola = La Isla Hundida
luogo-trono = El Trono de Barro
luogo-sommerso = El Bosque Sumergido
luogo-porta = La Puerta de Hierro
luogo-gru = La Grúa Rota
luogo-piazzale = La Explanada de los Tocones
luogo-deposito = El Depósito de Troncos
luogo-arco = El Arco de las Raíces
luogo-nido = El Nido
luogo-radura = El Claro de los Huesos
luogo-bozzoli = La Galería de Seda
luogo-pietre = El Círculo de Piedras
luogo-sorgente = El Manantial Oculto
luogo-guado = El Vado
luogo-gigante = El Gigante Caído
luogo-lucciole = La Hondonada de las Luciérnagas
luogo-torre = La Atalaya

## Journeys: why the hero stops before the goal

viaggio-interrotto = Viaje interrumpido: enemigos cerca.
viaggio-fermo = Por aquí no se pasa.

## Difficulty

difficolta-facile = Fácil
difficolta-facile-nota = Para disfrutar de la selva. Hay pocos enemigos y golpean suave, las caídas no hacen daño y la Vida vuelve enseguida.
difficolta-medio = Normal
difficolta-medio-nota = Un verdadero desafío. Más enemigos, golpes más duros y caídas que duelen.
difficolta-difficile = Difícil
difficolta-difficile-nota = Solo para valientes. Enemigos fuertes y numerosos, y la Vida nunca vuelve sola.

## Graphics quality

qualita-auto = Automática
qualita-basso = Baja
qualita-medio = Media
qualita-alto = Alta
qualita-ultra = Ultra

## Languages. Each has its own name in every language, so that whoever ends up in one he does not understand finds the way back

lingua-it = Italiano
lingua-en = English
lingua-es = Español

## Keys, as they stand on Spanish keyboards

tasto-invio = Enter
tasto-tab = Tab
tasto-maiusc = Mayús
tasto-esc = Esc
tasto-spazio = Espacio
tasto-freccia-su = Flecha arriba
tasto-freccia-giu = Flecha abajo
tasto-freccia-sinistra = Flecha izquierda
tasto-freccia-destra = Flecha derecha
tasto-backspace = Retroceso
tasto-canc = Supr
tasto-ins = Insert
tasto-inizio = Inicio
tasto-fine = Fin
tasto-pagina-su = Re Pág
tasto-pagina-giu = Av Pág

## Measures

misura-secondi = { $secondi } s
misura-metri = { $metri } m
misura-percento = { $parte }%
