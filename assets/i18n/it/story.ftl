# Storia e avvisi (crates/story). Quando compaiono sta in assets/data/story.ron.
# Ogni avviso può usare { $livello }, { $semi }, { $nome } (dell'eroe) e { $salva }: è «no» se questa versione non può salvare la partita.

storia-inizio = Il Cuore della Foresta si sta spegnendo.
storia-compito = Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.
storia-primo-seme = Il primo Seme Antico pulsa tra le tue mani. La foresta ascolta.
storia-secondo-seme = Due Semi Antichi. Le radici della Grande Ceiba si risvegliano.
storia-terzo-seme = Hai tutti e tre i Semi Antichi. Riportali alla Grande Ceiba!
storia-cuore = Il Cuore della Foresta arde di nuovo!
storia-grazie = La foresta ti ringrazia: qui sarai sempre a casa.

avviso-altare = { $salva ->
    [no] L'Altare cura le tue ferite e riempie le fiale di Linfa.
   *[si] L'Altare cura le tue ferite, riempie le fiale di Linfa e salva la partita.
}
avviso-campana = Hai ritrovato la campana del villaggio!
avviso-linfa-finita = Le fiale di Linfa sono vuote. Gli Altari le riempiono.
avviso-livello = Livello { $livello }: la tua forza cresce!
