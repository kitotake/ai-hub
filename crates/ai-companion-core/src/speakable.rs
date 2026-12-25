//! Texte à lire à voix haute : transforme une réponse faite pour l'écran en phrases que la synthèse vocale peut
//! dire sans lire les signes de mise en forme.
//!
//! La réponse affichée n'est jamais modifiée : seul ce qui est **lu** est préparé. Règles, dans l'ordre :
//!
//! 1. les blocs de code (` ``` ` ou `~~~`) sont ignorés, jusqu'à leur fermeture ou la fin du texte ;
//! 2. au début de chaque ligne : règles horizontales et séparateurs de tableau supprimés ; citation (`>`), titre
//!    (`#` à `######`), puce (`-`, `*`, `+`) et numérotation (`1.`, `2)`, jusqu'à trois chiffres) retirés ; les `|` d'un
//!    tableau deviennent des espaces ;
//! 3. `[texte](adresse)` donne `texte`, `![texte](adresse)` aussi ;
//! 4. les adresses (`http://`, `https://`, `www.`) sont retirées ; la ponctuation qui les suit reste ;
//! 5. les marques `*`, `~` et `` ` `` sont retirées ; `_` aussi, sauf entre deux caractères de mot (`snake_case`) ;
//! 6. les pictogrammes et emojis sont retirés (plages explicites, comme dans [`crate::text`] : le résultat ne
//!    dépend pas des tables Unicode de la plateforme) ;
//! 7. chaque ligne est nettoyée par [`clean_text`] ; les lignes vides disparaissent ;
//! 8. chaque ligne est découpée en morceaux d'au plus [`MAX_CHUNK_CHARS`] caractères, à la fin d'une phrase
//!    (`.`, `!`, `?`, `…` suivis d'une espace), sinon à une virgule, un point-virgule ou deux-points, sinon entre
//!    deux mots. Un morceau ne chevauche jamais deux lignes : la fin d'un paragraphe ou d'une puce est une pause ;
//! 9. la lecture s'arrête avant le premier morceau qui ferait dépasser [`MAX_SPOKEN_CHARS`] caractères, et
//!    [`Speakable::truncated`] le signale : le texte affiché reste complet.
//!
//! La règle est partagée avec les autres langages par `contract/companion/speakable-cases.json`.

use crate::text::{char_count, clean_text};
use serde::Serialize;

/// Longueur maximale d'un morceau lu d'un seul tenant, en caractères. Les moteurs de parole coupent ou
/// saccadent au-delà de quelques centaines de caractères.
pub const MAX_CHUNK_CHARS: usize = 200;
/// Longueur maximale de ce qui est lu pour une réponse, en caractères. La lecture est interruptible à tout
/// moment ; cette borne ne protège que d'une réponse démesurée.
pub const MAX_SPOKEN_CHARS: usize = 4000;

/// Ce qu'il faut lire, dans l'ordre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Speakable {
    pub chunks: Vec<String>,
    /// La lecture a été abrégée : la réponse affichée est plus longue.
    pub truncated: bool,
}

/// Prépare une réponse pour la synthèse vocale.
pub fn speakable(text: &str) -> Speakable {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");

    let mut lines: Vec<String> = Vec::new();
    let mut in_fence = false;
    for raw in unified.split('\n') {
        let line = raw.trim_start_matches([' ', '\t']);
        if line.starts_with("```") || line.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let Some(block) = strip_block(line) else {
            continue;
        };
        let inline = strip_markers(&strip_urls(&replace_links(&block)));
        let cleaned = clean_text(&drop_pictographs(&inline));
        if !cleaned.is_empty() {
            lines.push(cleaned);
        }
    }

    let mut chunks = Vec::new();
    let mut total = 0;
    let mut truncated = false;
    'lines: for line in &lines {
        for chunk in chunk_line(line) {
            let size = char_count(&chunk);
            if total + size > MAX_SPOKEN_CHARS {
                truncated = true;
                break 'lines;
            }
            total += size;
            chunks.push(chunk);
        }
    }
    Speakable { chunks, truncated }
}

/// Retire ce qui, au début d'une ligne, ne se dit pas. `None` : la ligne entière disparaît.
fn strip_block(line: &str) -> Option<String> {
    let visible = || line.chars().filter(|c| *c != ' ');
    // Règle horizontale : au moins trois signes, rien d'autre.
    if visible().count() >= 3 && visible().all(|c| matches!(c, '-' | '*' | '_' | '=')) {
        return None;
    }
    // Séparateur de tableau.
    if line.contains('|')
        && line.contains('-')
        && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
    {
        return None;
    }

    let mut rest = line;
    while let Some(after) = rest.strip_prefix('>') {
        rest = after.trim_start_matches(' ');
    }

    let hashes = rest.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) {
        let after = &rest[hashes..];
        if after.is_empty() || after.starts_with(' ') {
            rest = after.trim_start_matches(' ');
        }
    } else if let Some(after) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|bullet| rest.strip_prefix(bullet))
    {
        rest = after.trim_start_matches(' ');
    } else {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if (1..=3).contains(&digits) {
            let after = &rest[digits..];
            if let Some(after) = after
                .strip_prefix(". ")
                .or_else(|| after.strip_prefix(") "))
            {
                rest = after.trim_start_matches(' ');
            }
        }
    }
    Some(rest.replace('|', " "))
}

/// `[texte](adresse)` et `![texte](adresse)` donnent `texte`. Une construction incomplète reste telle quelle.
///
/// Les positions du prochain `]` et du prochain `)` sont calculées une fois pour toutes : un texte fait de
/// milliers de `[` sans `]` ne rend pas la recherche quadratique.
fn replace_links(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut next_bracket = vec![usize::MAX; len + 1];
    let mut next_paren = vec![usize::MAX; len + 1];
    for i in (0..len).rev() {
        next_bracket[i] = if chars[i] == ']' {
            i
        } else {
            next_bracket[i + 1]
        };
        next_paren[i] = if chars[i] == ')' {
            i
        } else {
            next_paren[i + 1]
        };
    }

    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < len {
        let open = if chars[i] == '[' {
            Some(i)
        } else if chars[i] == '!' && chars.get(i + 1) == Some(&'[') {
            Some(i + 1)
        } else {
            None
        };
        if let Some(open) = open {
            let close = next_bracket[open + 1];
            if close != usize::MAX && chars.get(close + 1) == Some(&'(') {
                let end = next_paren[close + 2];
                if end != usize::MAX {
                    out.extend(&chars[open + 1..close]);
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Retire les adresses web. Les jetons sont séparés par des espaces (ou des tabulations), conservées telles
/// quelles.
fn strip_urls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    for c in text.chars() {
        if c == ' ' || c == '\t' {
            out.push_str(&strip_url_token(&token));
            token.clear();
            out.push(c);
        } else {
            token.push(c);
        }
    }
    out.push_str(&strip_url_token(&token));
    out
}

fn strip_url_token(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    let starts_url = |at: usize| {
        let ahead: String = chars[at..]
            .iter()
            .take(8)
            .map(char::to_ascii_lowercase)
            .collect();
        ahead.starts_with("http://") || ahead.starts_with("https://") || ahead.starts_with("www.")
    };
    let after_opener =
        |at: usize| at == 0 || matches!(chars[at - 1], '(' | '[' | '<' | '«' | '"' | '\'');
    let Some(start) = (0..chars.len()).find(|at| after_opener(*at) && starts_url(*at)) else {
        return token.to_owned();
    };
    let mut end = chars.len();
    while end > start + 1
        && matches!(
            chars[end - 1],
            '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '>' | '»' | '"' | '\''
        )
    {
        end -= 1;
    }
    chars[..start].iter().chain(&chars[end..]).collect()
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || !c.is_ascii()
}

/// Retire `*`, `~` et `` ` `` ; `_` aussi, sauf entre deux caractères de mot. Les voisins sont ceux du texte
/// d'origine, pas du texte déjà nettoyé.
fn strip_markers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, c) in chars.iter().enumerate() {
        match c {
            '*' | '~' | '`' => {}
            '_' => {
                let before = i.checked_sub(1).map(|j| chars[j]);
                let after = chars.get(i + 1).copied();
                if before.is_some_and(is_word_char) && after.is_some_and(is_word_char) {
                    out.push('_');
                }
            }
            _ => out.push(*c),
        }
    }
    out
}

/// Pictogrammes, emojis et signes qui les assemblent : jamais lus. Plages explicites.
fn is_pictograph(c: char) -> bool {
    matches!(
        c as u32,
        0x1F000..=0x1FAFF // emojis, drapeaux, teintes de peau, symboles divers
            | 0x2300..=0x23FF // symboles techniques (⏰, ⌛…)
            | 0x2600..=0x27BF // symboles divers et dingbats (☀, ❤, ✨…)
            | 0x2B00..=0x2BFF // flèches et étoiles (⭐…)
            | 0xFE00..=0xFE0F // sélecteurs de variante
            | 0x200D // liaison d'emojis composés
            | 0x20E3 // cadre de touche
    )
}

fn drop_pictographs(text: &str) -> String {
    text.chars().filter(|c| !is_pictograph(*c)).collect()
}

/// Coupe après chaque signe de `enders` suivi d'une espace ; l'espace disparaît, le signe reste.
fn split_after(text: &str, enders: &[char]) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut current = String::new();
    for (i, c) in chars.iter().enumerate() {
        if current.is_empty() && *c == ' ' {
            continue;
        }
        current.push(*c);
        if enders.contains(c) && chars.get(i + 1) == Some(&' ') {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Coupe entre deux mots ; un mot plus long qu'un morceau est coupé en tranches.
fn hard_split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let letters: Vec<char> = word.chars().collect();
        let mut start = 0;
        while letters.len() - start > MAX_CHUNK_CHARS {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            out.push(letters[start..start + MAX_CHUNK_CHARS].iter().collect());
            start += MAX_CHUNK_CHARS;
        }
        if start == letters.len() {
            continue;
        }
        let word: String = letters[start..].iter().collect();
        if current.is_empty() {
            current = word;
        } else if char_count(&current) + 1 + char_count(&word) <= MAX_CHUNK_CHARS {
            current.push(' ');
            current.push_str(&word);
        } else {
            out.push(std::mem::replace(&mut current, word));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Regroupe les morceaux voisins tant qu'ils tiennent ensemble dans [`MAX_CHUNK_CHARS`].
fn pack(pieces: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for piece in pieces {
        if current.is_empty() {
            current = piece;
        } else if char_count(&current) + 1 + char_count(&piece) <= MAX_CHUNK_CHARS {
            current.push(' ');
            current.push_str(&piece);
        } else {
            out.push(std::mem::replace(&mut current, piece));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn chunk_line(line: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    for sentence in split_after(line, &['.', '!', '?', '…']) {
        if char_count(&sentence) <= MAX_CHUNK_CHARS {
            pieces.push(sentence);
            continue;
        }
        for clause in split_after(&sentence, &[',', ';', ':']) {
            if char_count(&clause) <= MAX_CHUNK_CHARS {
                pieces.push(clause);
            } else {
                pieces.extend(hard_split(&clause));
            }
        }
    }
    pack(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &str) -> Vec<String> {
        speakable(text).chunks
    }

    #[test]
    fn plain_prose_is_read_as_it_is() {
        assert_eq!(say("Bonjour, ça va ?"), ["Bonjour, ça va ?"]);
        assert_eq!(say("  Salut \t toi  "), ["Salut toi"]);
        assert!(say("").is_empty());
        assert!(say("   \n \n").is_empty());
    }

    #[test]
    fn markdown_marks_are_not_read() {
        assert_eq!(
            say("C'est **vraiment** _super_ !"),
            ["C'est vraiment super !"]
        );
        assert_eq!(say("Du `code` ici ~~oups~~"), ["Du code ici oups"]);
        assert_eq!(
            say("snake_case reste, __init__ perd ses tirets"),
            ["snake_case reste, init perd ses tirets"]
        );
        assert_eq!(say("# Titre\nTexte"), ["Titre", "Texte"]);
        assert_eq!(say("###### Petit titre"), ["Petit titre"]);
        // Sept dièses ou pas d'espace : ce n'est pas un titre.
        assert_eq!(say("####### sept"), ["####### sept"]);
        assert_eq!(say("#bonjour"), ["#bonjour"]);
    }

    #[test]
    fn lists_quotes_and_tables_lose_their_markers_and_keep_their_pauses() {
        assert_eq!(
            say("- un\n* deux\n+ trois\n4. quatre\n5) cinq"),
            ["un", "deux", "trois", "quatre", "cinq"]
        );
        assert_eq!(say("> citation\n> > double"), ["citation", "double"]);
        assert_eq!(say("| a | b |\n|---|:-:|\n| c | d |"), ["a b", "c d"]);
        // Quatre chiffres : une année, pas une numérotation.
        assert_eq!(say("2024. Une belle année"), ["2024. Une belle année"]);
        // Les mots en gras au début d'une ligne ne sont pas une puce.
        assert_eq!(say("**Note :** attention"), ["Note : attention"]);
    }

    #[test]
    fn horizontal_rules_disappear() {
        assert_eq!(say("avant\n---\naprès"), ["avant", "après"]);
        assert_eq!(say("* * *"), Vec::<String>::new());
        assert_eq!(say("=== ou ==="), ["=== ou ==="]);
    }

    #[test]
    fn code_blocks_are_skipped_even_when_unclosed() {
        assert_eq!(
            say("Voici :\n```rust\nlet x = 1;\n```\nVoilà."),
            ["Voici :", "Voilà."]
        );
        assert_eq!(say("Début\n```\nsans fin\nencore"), ["Début"]);
        assert_eq!(say("~~~\ncache\n~~~\nmontre"), ["montre"]);
    }

    #[test]
    fn links_keep_their_label_and_bare_addresses_vanish() {
        assert_eq!(
            say("Voir [la doc](https://exemple.fr/doc) ici"),
            ["Voir la doc ici"]
        );
        assert_eq!(say("![un chat](chat.png) mignon"), ["un chat mignon"]);
        assert_eq!(
            say("Va sur https://exemple.fr/a?b=c, puis reviens."),
            ["Va sur , puis reviens."]
        );
        assert_eq!(say("(voir www.exemple.fr)."), ["(voir )."]);
        assert_eq!(say("HTTP://EXEMPLE.FR en majuscules"), ["en majuscules"]);
        // Lien incomplet : la construction reste, mais l'adresse est retirée quand même (règle 4).
        assert_eq!(say("[sans fin](https://x"), ["[sans fin]("]);
        assert_eq!(say("tableau [0] ok"), ["tableau [0] ok"]);
        // Un mot qui contient « www. » sans en être une adresse reste.
        assert_eq!(say("awww. mignon"), ["awww. mignon"]);
    }

    #[test]
    fn emoji_are_dropped_but_accents_and_other_scripts_stay() {
        assert_eq!(say("Super 😀 !"), ["Super !"]);
        assert_eq!(say("Bravo 👨\u{200D}👩\u{200D}👧 ❤️ ⭐ ✨"), ["Bravo"]);
        assert_eq!(say("1\u{FE0F}\u{20E3} un"), ["1 un"]);
        assert_eq!(say("é à ü ñ 日本語 Ελληνικά"), ["é à ü ñ 日本語 Ελληνικά"]);
        assert_eq!(say("©  ™ → €"), ["© ™ → €"]);
    }

    #[test]
    fn long_lines_are_cut_at_sentences_then_clauses_then_words() {
        let sentence = "Ceci est une phrase assez longue pour être regroupée avec ses voisines.";
        let line = [sentence; 6].join(" ");
        let chunks = say(&line);
        assert!(chunks.len() >= 2);
        assert!(chunks.iter().all(|c| char_count(c) <= MAX_CHUNK_CHARS));
        // Les phrases ne sont jamais coupées en leur milieu quand elles tiennent.
        assert!(chunks.iter().all(|c| c.ends_with('.')));
        assert_eq!(chunks.join(" "), line);

        let clauses = ["une longue proposition de dix mots environ, sans fin"; 8].join(", ");
        let chunks = say(&clauses);
        assert!(chunks.iter().all(|c| char_count(c) <= MAX_CHUNK_CHARS));
        assert_eq!(chunks.join(" "), clauses);

        let words = vec!["mot"; 150].join(" ");
        let chunks = say(&words);
        assert!(chunks.iter().all(|c| char_count(c) <= MAX_CHUNK_CHARS));
        assert_eq!(chunks.join(" "), words);

        let giant = "a".repeat(MAX_CHUNK_CHARS * 2 + 7);
        let chunks = say(&giant);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks.concat(), giant);
    }

    #[test]
    fn two_sentences_that_fill_a_chunk_exactly_stay_together_and_one_more_character_splits_them() {
        let first = format!("{}.", "a".repeat(98)); // 99 caractères
        let second = format!("{}.", "b".repeat(99)); // 100 caractères
        let line = format!("{first} {second}");
        assert_eq!(char_count(&line), MAX_CHUNK_CHARS);
        assert_eq!(say(&line), [line.as_str()]);

        let longer = format!("{}.", "b".repeat(100)); // 101 caractères
        assert_eq!(
            say(&format!("{first} {longer}")),
            [first.as_str(), longer.as_str()]
        );
    }

    #[test]
    fn a_sentence_of_exactly_the_limit_is_kept_whole() {
        // Cent quatre-vingt-dix caractères de propositions, puis dix : 200 en tout, avec des virgules.
        let sentence = format!("{}{}.", "xxxxxxxx, ".repeat(19), "y".repeat(9));
        assert_eq!(char_count(&sentence), MAX_CHUNK_CHARS);
        // Précédée d'une phrase courte, elle ne doit pas être recoupée pour se glisser à côté d'elle.
        assert_eq!(
            say(&format!("Salut. {sentence}")),
            ["Salut.", sentence.as_str()]
        );
    }

    #[test]
    fn words_that_fill_a_chunk_exactly_stay_together() {
        let (a, b, c) = ("a".repeat(100), "b".repeat(99), "c".repeat(10));
        let chunks = say(&format!("{a} {b} {c}"));
        assert_eq!(chunks, [format!("{a} {b}"), c]);
        assert_eq!(char_count(&chunks[0]), MAX_CHUNK_CHARS);
    }

    #[test]
    fn a_paragraph_break_is_always_a_pause() {
        assert_eq!(say("Un.\n\nDeux.\nTrois."), ["Un.", "Deux.", "Trois."]);
        assert_eq!(say("Un.\r\nDeux.\rTrois."), ["Un.", "Deux.", "Trois."]);
    }

    #[test]
    fn a_runaway_reply_is_cut_on_a_chunk_boundary_and_says_so() {
        let paragraph = format!("{}.", "mot ".repeat(40).trim_end());
        let reply = vec![paragraph.clone(); 60].join("\n");
        let spoken = speakable(&reply);
        assert!(spoken.truncated);
        let total: usize = spoken.chunks.iter().map(|c| char_count(c)).sum();
        assert!(total <= MAX_SPOKEN_CHARS);
        assert!(total + char_count(&paragraph) > MAX_SPOKEN_CHARS);
        assert!(spoken.chunks.iter().all(|c| *c == paragraph));

        let exact = speakable(&vec![paragraph; 3].join("\n"));
        assert!(!exact.truncated);
        assert_eq!(exact.chunks.len(), 3);
    }

    /// Le texte vient d'un fournisseur distant : une entrée pathologique ne doit pas figer l'application.
    /// Avant correction, ces trois cas prenaient plusieurs secondes (recherche quadratique).
    #[test]
    fn pathological_input_is_processed_in_linear_time() {
        use std::time::{Duration, Instant};
        let cases = [
            "[".repeat(100_000),
            format!("{}]", "[".repeat(100_000)),
            format!("{}](", "[".repeat(100_000)),
            "a".repeat(400_000),
            "é".repeat(400_000),
            format!("{} {}", "a".repeat(250_000), "b".repeat(250_000)),
            "(".repeat(300_000),
        ];
        let started = Instant::now();
        for text in &cases {
            let spoken = speakable(text);
            assert!(spoken
                .chunks
                .iter()
                .all(|chunk| char_count(chunk) <= MAX_CHUNK_CHARS));
        }
        // Quelques centaines de millisecondes en pratique ; la marge protège seulement des machines lentes.
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "trop lent : {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn invisible_characters_never_reach_the_engine() {
        assert_eq!(say("a\u{200B}b \u{202E}c\u{E0041}"), ["ab c"]);
        assert_eq!(say("\u{200B}\u{FEFF}"), Vec::<String>::new());
    }

    #[test]
    fn what_is_read_never_contains_a_mark_it_was_meant_to_remove() {
        let messy = "# T\n- **a** _b_ `c` ~d~ [e](http://f) www.g.fr 😀\n> | h | i |\n1. j";
        for chunk in say(messy) {
            assert!(!chunk.chars().any(|c| "*~`|>#[]".contains(c)), "{chunk:?}");
            assert!(
                !chunk.contains("http") && !chunk.contains("www"),
                "{chunk:?}"
            );
        }
    }
}
