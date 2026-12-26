# Storia e avvisi (crates/story). Quando compaiono sta in assets/data/story.ron.
# Ogni avviso può usare { $livello }, { $semi }, { $nome } (dell'eroe) e { $salva }: è «no» se questa versione non può salvare la partita.

storia-inizio = Il Cuore della Foresta si sta spegnendo.
storia-compito = Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.
storia-primo-seme = Il primo Seme Antico pulsa tra le tue mani. La foresta ascolta.
storia-secondo-seme = Due Semi Antichi. Le radici della Grande Ceiba si risvegliano.
storia-terzo-seme = Hai tutti e tre i Semi Antichi. Riportali alla Grande Ceiba!
storia-cuore = Il Cuore della Foresta arde di nuovo!
storia-grazie = La foresta ti ringrazia: qui sarai sempre a casa.

# I tre Signori: che cosa dice la foresta a chi si avvicina per la prima volta, e che cosa dice quando sono caduti. Quando e dove, sta in
# assets/data/quests.ron. Chi corre legge in fretta: al massimo 100 caratteri.
storia-signori-mirta = Mirta ha qualcosa da chiederti, quando passi dal villaggio.
storia-mapinguari-prima-1 = Odore di tana e di foglie marce: è la terra del Mapinguari.
storia-mapinguari-prima-2 = Ha due bocche. Quando spalanca quella sul ventre, spostati di lato: poi tocca a te.
storia-mapinguari-dopo-1 = La seconda bocca si è chiusa per prima. Poi, piano, l'occhio.
storia-mapinguari-dopo-2 = Alla prima pioggia, nella Radura ricrescerà l'erba.
storia-colosso-prima-1 = Solo ceppi, uno accanto all'altro. In mezzo, un motore gira al minimo, in attesa.
storia-colosso-prima-2 = Quando il Colosso carica, non riesce a fermarsi. Fagli trovare un tronco al posto tuo.
storia-colosso-dopo-1 = La sega rallenta, stride, si ferma. Un ultimo sbuffo di fumo, e poi il silenzio.
storia-colosso-dopo-2 = Anche da un ceppo nasce un germoglio. Ora ne avrà il tempo.
storia-re-prima-1 = Le rane tacciono. Dal Trono di Fango qualcuno ti osserva.
storia-re-prima-2 = Se il Re alza le braccia, allontanati: la terra tremerà. Subito dopo è senza difese.
storia-re-dopo-1 = La corona affonda nel fango, e torna a essere solo radici.
storia-re-dopo-2 = Una rana ci riprova. Poi un'altra. Poi tutte insieme.
storia-signori-caduti = Nessun Signore regna più sulla foresta. Al villaggio, Mirta aspetta questa notizia.

avviso-altare = { $salva ->
    [no] L'Altare cura le tue ferite e riempie le fiale di Linfa.
   *[si] L'Altare cura le tue ferite, riempie le fiale di Linfa e salva la partita.
}
avviso-campana = Hai ritrovato la campana del villaggio!
avviso-linfa-finita = Le fiale di Linfa sono vuote. Gli Altari le riempiono.
avviso-livello = Livello { $livello }: la tua forza cresce!
