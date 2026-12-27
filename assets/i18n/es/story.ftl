# Story and notices (crates/story). assets/data/story.ron says when they appear.
# Every notice may use { $livello }, { $semi }, { $nome } (of the hero) and { $salva }: that is «no» if this version cannot save the game.

storia-inizio = El Corazón de la Selva se está apagando.
storia-compito = Busca las tres Semillas Antiguas y devuélvelas a la Gran Ceiba.
storia-primo-seme = La primera Semilla Antigua late en tus manos. La selva escucha.
storia-secondo-seme = Dos Semillas Antiguas. Las raíces de la Gran Ceiba despiertan.
storia-terzo-seme = Tienes las tres Semillas Antiguas. ¡Devuélvelas a la Gran Ceiba!
storia-cuore = ¡El Corazón de la Selva arde de nuevo!
storia-grazie = La selva te da las gracias: aquí tienes tu casa.

# The three Lords: what the forest says to whoever comes near for the first time, and what it says when they have fallen.
# assets/data/quests.ron says when and where. Whoever runs reads in a hurry: at most 100 characters.
storia-signori-mirta = Mirta quiere pedirte algo. Pasa a verla cuando vuelvas a la aldea.
storia-mapinguari-prima-1 = Huele a guarida y a hojas podridas: es la tierra del Mapinguari.
storia-mapinguari-prima-2 = Tiene dos bocas. Cuando abra de par en par la del vientre, hazte a un lado: luego te toca a ti.
storia-mapinguari-dopo-1 = La segunda boca se cerró primero. Luego, despacio, el ojo.
storia-mapinguari-dopo-2 = Con la primera lluvia, la hierba volverá al Claro.
storia-colosso-prima-1 = Solo tocones, uno junto a otro. En medio ronronea un motor, a la espera.
storia-colosso-prima-2 = Cuando el Coloso embiste, no puede frenar. Haz que encuentre un tronco en tu lugar.
storia-colosso-dopo-1 = La sierra pierde fuerza, chirría, se detiene. Una última bocanada de humo, y luego el silencio.
storia-colosso-dopo-2 = Hasta de un tocón nace un brote. Ahora tendrá tiempo.
storia-re-prima-1 = Las ranas callan. Desde el Trono de Barro, alguien te observa.
storia-re-prima-2 = Si el Rey levanta los brazos, aléjate: la tierra temblará. Justo después queda indefenso.
storia-re-dopo-1 = La corona se hunde en el barro y vuelve a ser solo raíces.
storia-re-dopo-2 = Una rana se atreve. Luego otra. Luego todas.
storia-signori-caduti = Ningún Señor reina ya sobre la selva. En la aldea, Mirta espera la noticia.

avviso-altare = { $salva ->
    [no] El Altar te cura y llena los frascos de Savia.
   *[si] El Altar te cura, llena los frascos de Savia y guarda la partida.
}
avviso-campana = ¡Has recuperado la campana de la aldea!
avviso-linfa-finita = No te queda Savia. Los Altares llenan los frascos.
avviso-livello = Nivel { $livello }: ¡tu fuerza crece!
