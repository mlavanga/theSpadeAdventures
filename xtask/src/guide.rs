//! The guide of the player as plain text for the packages. A double click opens it on every system, and nobody sees the marks of Markdown.

/// Letters in a line. The text beside it in the package fits the same small window.
const WIDTH: usize = 96;

/// Headings become capitals, and every row of a table a few lines of its own.
pub fn plain(markdown: &str) -> String {
    let markdown = markdown.replace("**", "").replace('`', "");
    let mut lines = markdown.lines().peekable();
    let mut text = String::new();
    while let Some(line) = lines.next() {
        if line.starts_with('#') {
            text += if text.is_empty() { "" } else { "\n" };
            wrap(&mut text, &line.trim_start_matches('#').trim().to_uppercase(), 0);
        } else if line.starts_with('|') {
            let mut rows = vec![cells(line)];
            while let Some(row) = lines.next_if(|line| line.starts_with('|')) {
                rows.push(cells(row));
            }
            list(&mut text, &rows);
        } else if line.trim().is_empty() {
            text.push('\n');
        } else {
            let mut whole = line.to_owned();
            while let Some(more) = lines.next_if(|line| goes_on(line)) {
                whole = whole + " " + more;
            }
            wrap(&mut text, &whole, mark(line));
        }
    }
    text
}

/// Letters of the dash or number at the beginning of an entry, 0 for everything else.
fn mark(line: &str) -> usize {
    let (first, _) = line.split_once(' ').unwrap_or_default();
    let is_number = first
        .strip_suffix('.')
        .is_some_and(|number| number.parse::<u32>().is_ok());
    if first == "-" || is_number { first.len() + 1 } else { 0 }
}

/// Whether this line belongs to the sentence of the line above it.
fn goes_on(line: &str) -> bool {
    !(line.trim().is_empty() || line.starts_with(['#', '|']) || mark(line) > 0)
}

fn cells(row: &str) -> Vec<&str> {
    row.trim_matches('|').split('|').map(str::trim).collect()
}

/// A table. The first row names the columns, and the second one only draws a line.
fn list(text: &mut String, rows: &[Vec<&str>]) {
    let Some((heads, rows)) = rows.split_first() else {
        return;
    };
    for (index, row) in rows.iter().skip(1).enumerate() {
        if let [name, about] = row[..] {
            wrap(text, &format!("- {name}: {about}"), 2);
            continue;
        }
        text.push_str(if index > 0 { "\n" } else { "" });
        wrap(text, row[0], 0);
        for (head, cell) in heads.iter().zip(row).skip(1) {
            wrap(text, &format!("   {head}: {cell}"), 6);
        }
    }
}

/// Adds a sentence. Its lines after the first one begin `hanging` letters further right.
fn wrap(text: &mut String, sentence: &str, hanging: usize) {
    let indent = sentence.len() - sentence.trim_start().len();
    let mut line = " ".repeat(indent);
    let mut is_empty = true;
    for word in sentence.split_whitespace() {
        if !is_empty && line.chars().count() + 1 + word.chars().count() > WIDTH {
            *text += &line;
            text.push('\n');
            line = " ".repeat(hanging);
            is_empty = true;
        }
        line += if is_empty { "" } else { " " };
        line += word;
        is_empty = false;
    }
    *text += &line;
    text.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the beginning of each.
    const GUIDES: [(&str, &str); 3] = [
        (include_str!("../../GUIDA.md"), "GUIDA DEL GIOCATORE"),
        (include_str!("../../GUIDE.md"), "PLAYER'S GUIDE"),
        (include_str!("../../GUIA.md"), "GUÍA DEL JUGADOR"),
    ];

    #[test]
    fn nobody_sees_a_mark_of_markdown() {
        for (guide, title) in GUIDES {
            let text = plain(guide);
            let begin = format!("THESPADE ADVENTURES: {title}\n\n");
            assert!(text.starts_with(&begin), "{text}");
            for mark in ["**", "`", "|", "#", "---"] {
                assert!(!text.contains(mark), "{title}: {mark}");
            }
            for line in text.lines() {
                assert!(line.chars().count() <= 100, "too long for a small window: {line}");
                assert_eq!(line, line.trim_end());
            }
        }
    }

    #[test]
    fn no_word_is_lost() {
        for (guide, title) in GUIDES {
            let text = plain(guide).to_lowercase();
            let known: std::collections::BTreeSet<&str> =
                text.split(|letter: char| !letter.is_alphanumeric()).collect();
            // The two columns of a short list need no names.
            let heads: std::collections::BTreeSet<String> = guide
                .lines()
                .filter(|line| line.starts_with('|') && cells(line).len() == 2)
                .flat_map(|line| line.split(|letter: char| !letter.is_alphanumeric()))
                .map(str::to_lowercase)
                .collect();
            for word in guide.to_lowercase().split(|letter: char| !letter.is_alphanumeric()) {
                assert!(known.contains(word) || heads.contains(word), "{title}: {word}");
            }
        }
    }

    /// A chapter, a list or a row that is missing in one of them.
    #[test]
    fn the_guides_have_the_same_form() {
        let form = |guide: &str| -> Vec<(usize, usize, usize)> {
            let chapters = guide.split("\n#");
            let count = |chapter: &str| {
                let rows = chapter.lines().filter(|line| line.starts_with('|'));
                let entries = chapter.lines().filter(|line| mark(line) > 0);
                (
                    rows.clone().count(),
                    rows.map(|row| cells(row).len()).sum(),
                    entries.count(),
                )
            };
            chapters.map(count).collect()
        };
        for (guide, title) in GUIDES {
            assert_eq!(form(guide), form(GUIDES[0].0), "{title}");
        }
    }

    #[test]
    fn tables_and_lists_can_be_read_line_by_line() {
        let narrow = "| Tasto | Che cosa fa |\n|---|---|\n| F | Schermo **intero** |\n";
        assert_eq!(plain(narrow), "- F: Schermo intero\n");
        let wide = "| Eroe | Vita | Arma |\n|---|---|---|\n| Ambra | 100 | Arco |\n| Toro | 150 | Ascia |\n";
        assert_eq!(
            plain(wide),
            "Ambra\n   Vita: 100\n   Arma: Arco\n\nToro\n   Vita: 150\n   Arma: Ascia\n"
        );
        let entry = format!("1. {}\n   ancora\n2. poi\n", "parola ".repeat(20).trim());
        let lines: Vec<String> = plain(&entry).lines().map(str::to_owned).collect();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[1].starts_with("   parola") && lines[1].ends_with(" ancora"));
        assert_eq!(lines[2], "2. poi");
    }
}
