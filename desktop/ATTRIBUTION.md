# Data attribution

The lexical probability table lex.tsv was trained using the French–English selection from www.manythings.org/anki and tatoeba.org. Credit goes to the original Tatoeba contributors and the ManyThings project. 

- [Sentence pair collection](https://www.manythings.org/anki/)
- [Source archive with per-sentence author and sentence IDs](https://www.manythings.org/anki/fra-eng.zip)
- [Tatoeba](https://tatoeba.org/)
- [CC BY 2.0 France](https://creativecommons.org/licenses/by/2.0/fr/)

The archive dated 2026-02-13 identifies the authors of each source pair in the third tab-separated column of fra.txt. This package contains derived statistics and author-written rules. It omits the original sentence pairs. The statistical table is shared under CC BY 2.0 France. The license in LICENSE applies to the software.

Training used 240,518 paired examples after tokenization and length filtering. Each row of lex.tsv contains an English token, a French token, two directional probabilities, and the smaller estimated alignment count. Six expectation and maximization passes in each direction use a positional prior. Low-support pairs were filtered. Data can contain mistakes.


Source ZIP SHA-256 9e35994767f7307dc1fa9d5efcc36681f3756a1bdaaa02c1381b3eb11461261e

## Additional vocabulary and ranking

The word ranks are derived from the [word2word project](https://github.com/kakaobrain/word2word) by Kakao Brain, described in Choe, Park and Kim (2020), *word2word: A Collection of Bilingual Lexicons for 3,564 Language Pairs*. The project's Apache 2.0 license is included in LICENSE-word2word.txt. The underlying OpenSubtitles material may include the film used for these experiments. Evaluation on a different film is still needed.

Réplique changes the data by lowercasing, filtering the vocabulary, retaining reciprocal or first-ranked entries, and storing the paired ranks in ranks.tsv. To rebuild, obtain both original project files and run the following in the project directory.

    python ranks.py en-fr.pkl fr-en.pkl

Input files used, with SHA-256 checksums

- [en-fr.pkl](https://mk.kakaocdn.net/dn/kakaobrain/word2word/en-fr.pkl) b90544118f613ac42932562609045b3c51f71586715f908c9f14d434f9bc0315

- [fr-en.pkl](https://mk.kakaocdn.net/dn/kakaobrain/word2word/fr-en.pkl) c84d89eeec2a5edf2e14b40172a640651551a3b1bcc195f4522f232ae45b43cc

The author-written expressions and alternatives supplement these tables. training.npz contains numeric candidate features and binary labels from 480 development pairs from Little Fockers. It contains no subtitle text. This is a single-film development set with no independent label review. A distinct 120-pair test sample was held out for the final assessment. The saved numeric training matrix is the starting point for retraining the classifier.

To regenerate ranker.json from the supplied matrix, use Python with NumPy 2.5.1 and LightGBM 4.7.0, then run the following.

    python ranker.py

Rebuild the Rust application after modifying data files. The runtime evaluates 84 decision trees locally, without Python or a server. See src/rescore.rs for the features and scoring rule.
