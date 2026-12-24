# Sound: the forest breathes, and every blow is felt

Owns: `crates/audio`, `assets/data/audio.ron`.

Nobody has listened to the game yet, so measure (loudness, spectrum, what covers what) and compare with what you know of good games:

1. Findings in `artifacts/B/reviews/sound.md`: `S2` (all animals whose turn it is call in the same frame), `S3` (the first key press makes no
   sound in the browser: the sound that wakes the page is played as soon as the page may play), `S4` (the rush of air while swinging is
   inaudible at 7.5 m/s: flying is the heart of the game, and one should hear the speed), `S5` (two of the three beds of wind are the same).
2. **Blows and hurt.** Every weapon has a sound of its own when it swings, when it hits flesh, metal or stone, and when it misses; a perfect
   dodge, an enemy that falls, a power that is ready, too little energy: each is known by its sound. The hero is hurt: a dull blow, not the
   same as hitting. Nothing is shrill. Compare the spectra; what looks alike sounds alike.
3. **Nearness and place.** An enemy winding up is heard before it is seen, from its side, louder than the music. The music steps back (about
   6 dB) while somebody speaks or an enemy winds up near the hero.
4. **The forest**: birds, insects, water, wind in the leaves, creaking wood; different near the pools, high in the trees and at the camp of the
   machines; quiet when an enemy is near. No loop that one recognizes within ten minutes.
5. It has to stay cheap: at most 0.2 ms per frame on this laptop, waves ready within the time of today.

Accepted when: `cargo test -p ts_audio` passes with a test for each repaired defect; clippy natively and for wasm32 without warnings; a list of
all sounds with loudness, length and main frequencies before and after, and a spectrogram of one minute of play in `artifacts/B3/sound/`.
