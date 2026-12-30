//! A line in the box of an agent that nobody has sent yet.
use super::{canonical_agent, classify_with_progress, claude_capture, manifest};

/// Whether the agent rests and such a line stands in its box: what KOVAN would say of the same screen with an empty box.
///
/// For the eyes of a person alone. Whoever sends something into a box asks [`super::classify`], and there an agent with a draft is not idle.
pub fn rests_with_draft(agent: &str, screen: &str, title: &str, progress: &str) -> bool {
    let Some(id) = canonical_agent(agent) else {
        return false;
    };
    let plain = screen.replace('\r', "");
    let empty = match id {
        "claude" => {
            manifest::without_draft(&claude_capture::screen(&plain).text).map(|empty| vec![empty])
        }
        "codex" => codex(&plain),
        _ => None,
    };
    let Some(empty) = empty else {
        return false;
    };
    let state = |screen: &str| classify_with_progress(agent, screen, title, progress);
    let (now, rule) = state(screen);
    // A turn that has ended and that nobody has looked at is rest as well.
    let rests = empty
        .iter()
        .any(|empty| matches!(state(empty).0.as_str(), "idle" | "done"));
    now == "unknown" && rule == "composer_has_text" && rests
}

/// The marked answer of a dialog looks like a draft. A draft that begins like one is not told as a draft either.
pub(super) fn choice(text: &str) -> bool {
    let text = text.trim_start();
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let mut marks = text.chars();
    // Not a version, an address or a number with a fraction.
    let numbered = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace);
    rest.len() < text.len() && rest.strip_prefix(['.', ')']).is_some_and(numbered)
        || text.starts_with(['○', '●', '◯', '◉', '☐', '☑', '☒', '✔', '✓'])
        || marks.next() == Some('[')
            && marks.next().is_some_and(|c| " xX✔✓".contains(c))
            && marks.next() == Some(']')
}

/// Its prompt stands at the left edge, and what follows is indented: up to the rule that closes the box, or in a box without rules up to an
/// empty row. The rows below stay as they are, and they have to be those of an empty box, for a dialog has others. One hint Codex shows for an
/// empty box alone, whether a turn runs or not: "? for shortcuts". For a draft that would have to wait it says "tab to queue" there. Where it says
/// that a goal is achieved, that is its last row and no hint follows: so the screen is given with the hint and without it.
fn codex(screen: &str) -> Option<Vec<String>> {
    let rows: Vec<&str> = screen.trim_end().lines().collect();
    let at = rows.iter().rposition(|row| row.starts_with('›'))?;
    let text = rows[at].trim_start_matches('›');
    let below = &rows[at + 1..];
    let goes_on = |row: &&&str| row.starts_with("  ") && !row.trim().is_empty();
    let to_rule = below
        .iter()
        .take_while(|row| goes_on(row) || row.trim().is_empty())
        .count();
    let ruled = below
        .get(to_rule)
        .is_some_and(|row| row.starts_with("────"));
    let more = if ruled {
        to_rule
    } else {
        below.iter().take_while(goes_on).count()
    };
    let hints = below[more..].join(" ");
    let hints: Vec<_> = hints.split_whitespace().collect();
    if text.trim().is_empty()
        || text.trim_end().ends_with('│')
        || choice(text)
        || hints.join(" ").contains("to queue")
    {
        return None;
    }
    let empty: [&[&str]; 4] = [
        &rows[..at],
        &["› Ask Codex to do anything"],
        &below[more..],
        &["  ? for shortcuts"],
    ];
    Some(vec![
        empty.concat().join("\n"),
        empty[..3].concat().join("\n"),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::classify;
    use super::rests_with_draft;

    fn rests(agent: &str, screen: &str, title: &str) -> bool {
        rests_with_draft(agent, screen, title, "")
    }

    /// Claude Code behind a turn, with this in its box and this under it.
    fn claude(field: &str, below: &str) -> String {
        let rule = "─".repeat(60);
        format!("❯ please ring\n\n⏺ Three tests pass.\n\n✻ Crunched for 9s\n\n{rule}\n❯{field}\n{rule}\n{below}\n")
    }

    #[test]
    fn a_line_that_nobody_has_sent_is_all_that_speaks_against_rest() {
        let hint = "  ? for shortcuts";
        for title in ["", "✳ Claude Code"] {
            for (field, below) in [
                (" half a line", hint),
                ("\u{a0}half a line", hint),
                (
                    " a long one\n  that goes on here\n\n  and behind an empty row",
                    hint,
                ),
                (" [Image #1] what is this", hint),
                (" enter to confirm · esc to close", hint),
                (" /review", hint),
                (" 3 tests are red", hint),
                (" 127.0.0.1:8080 does not answer", hint),
                (
                    " 0.9.0 is out",
                    "  a row of my own · main\n  and a second one\n  ? for shortcuts",
                ),
            ] {
                let screen = claude(field, below);
                // For whoever sends into the box nothing has changed.
                assert_eq!(
                    classify("claude", &screen, title),
                    ("unknown".into(), "composer_has_text".into()),
                    "{field}"
                );
                assert!(rests("claude", &screen, title), "{field} {title}");
                assert!(
                    rests("claude", &screen.replace('\n', "\r\n"), title),
                    "{field}"
                );
            }
            assert!(!rests("claude", &claude("", hint), title));
            // It begins like the marked answer of a dialog.
            for field in [
                " 1. This\n  2. That",
                " 2) that",
                " [ ] one\n  [x] two",
                " ☐ one",
            ] {
                assert!(!rests("claude", &claude(field, hint), title), "{field}");
            }
        }
    }

    #[test]
    fn a_long_line_hides_no_turn_that_runs() {
        let rule = "─".repeat(60);
        let turn = "❯ please ring\n\n✻ Crunching… (12s · ↑ 1.2k tokens · esc to interrupt)\n\n";
        let mut hidden = 0;
        for rows in [1, 2, 6, 12, 24, 40] {
            let field = vec!["a row of the draft"; rows].join("\n  ");
            let screen = format!("{turn}{rule}\n❯ {field}\n{rule}\n  ? for shortcuts\n");
            for title in ["", "✳ Claude Code", "⠂ Claude Code"] {
                hidden += usize::from(classify("claude", &screen, title).1 == "composer_has_text");
                assert!(!rests("claude", &screen, title), "{rows} {title}");
            }
        }
        // The rule above has something to do: a high box takes the row of the turn out of sight of the others.
        assert!(hidden > 0);
        // So does the menu of a command that somebody has begun. What stands there with an empty box nobody can see then.
        for rows in [0, 1, 2, 9, 20] {
            let menu = "    /compact     Compact the talk\n".repeat(rows);
            for above in [turn, "❯ please ring\n\n⏺ Done.\n\n"] {
                for first in ["  ❯ /clear", "    /clear"] {
                    let screen = format!("{above}{rule}\n❯ /\n{rule}\n{first}\n{menu}");
                    assert!(!rests("claude", &screen, "✳ Claude Code"), "{rows}");
                }
            }
        }
        // More last rows than the agent has: what they hide is not known.
        let below = "  a row of tomorrow\n".repeat(9);
        assert!(!rests("claude", &claude(" half a line", &below), ""));
    }

    #[test]
    fn no_dialog_is_a_draft() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/questions");
        let mut seen = 0;
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|kind| kind == "txt") {
                let name = path.file_name().unwrap().to_str().unwrap();
                let screen = std::fs::read_to_string(&path).unwrap();
                for agent in ["claude", "codex", "qwen"] {
                    for title in ["", "✳ Claude Code", "codex"] {
                        assert!(!rests(agent, &screen, title), "{name} {agent} {title}");
                    }
                }
                seen += 1;
            }
        }
        assert!(seen > 30);
        // Dialogs of tomorrow: with a frame above alone, or further in than a prompt.
        let rule = "─".repeat(60);
        for body in [
            "  A question of tomorrow\n\n  ❯ This\n    That\n",
            "  ❯ This\n    That\n",
            "❯ This\n  That\n",
        ] {
            for footer in ["  enter to choose", "  esc to close", "  ? for shortcuts"] {
                let screen = format!("❯ please ring\n\n⏺ Done.\n\n{rule}\n{body}\n{footer}\n");
                assert!(!rests("claude", &screen, ""), "{body} {footer}");
            }
        }
        for body in [
            "  ❯ This\n    That",
            "  Which one?\n❯ This\n  That",
            "❯ 1. This\n  2. That",
        ] {
            let screen = format!("⏺ Done.\n\n{rule}\n{body}\n{rule}\n  ? for shortcuts\n");
            assert!(!rests("claude", &screen, ""), "{body}");
        }
    }

    /// Codex behind a turn: with rules around its box or with empty rows, and with these last rows.
    fn codex(above: &str, field: &str, below: &str) -> [String; 2] {
        let rule = "─".repeat(60);
        [rule.as_str(), ""]
            .map(|edge| format!("› please ring\n\n{above}\n\n{edge}\n›{field}\n{edge}\n{below}\n"))
    }

    #[test]
    fn codex_leaves_a_hint_out_for_a_draft_and_nothing_else() {
        let model = "  GPT-6.3-Astra high · ~/shop · main";
        let done = "• Three tests pass.";
        for below in [
            model.to_owned(),
            format!("{model}\n                    ⚠ 6 warnings · f2 to view"),
            format!("{model}\n                    Goal achieved (3m) · ⚠ 5 warnings · f2 to view"),
        ] {
            for field in [
                " half a line",
                " a long one\n  that goes on",
                " so many rows\n  that they\n  would not pass\n  for the last ones\n  of Codex",
                " /model",
                " 10.0.0.1 is away",
            ] {
                for screen in codex(done, field, &below) {
                    let shown = format!("{field}\n{below}");
                    assert_eq!(
                        classify("codex", &screen, "shop | Ready"),
                        ("unknown".into(), "composer_has_text".into()),
                        "{shown}"
                    );
                    assert!(rests("codex", &screen, "shop | Ready"), "{shown}");
                }
                // A turn runs: its row stands above, or Codex says that the line would have to wait.
                for screen in codex("• Working (3s • esc to interrupt)", field, &below) {
                    assert!(!rests("codex", &screen, "shop | Ready"));
                }
                for wait in ["  tab to queue message", "  tab to\n  queue message"] {
                    for screen in codex(done, field, &format!("{model}\n{wait}")) {
                        assert!(!rests("codex", &screen, "shop | Ready"), "{wait}");
                    }
                }
                for screen in codex(done, field, &below) {
                    assert!(!rests("codex", &screen, "shop | ⠋ Working"));
                }
            }
            // The marked answer of a dialog.
            for field in [" 1. Yes, proceed (y)", " 2. No (default) (n)"] {
                for screen in codex(done, field, &below) {
                    assert!(!rests("codex", &screen, "shop | Ready"), "{field}");
                }
            }
        }
        // An empty row in the line itself ends no box that has a rule.
        for model in [model, "  my-own-model · ~/shop"] {
            let [ruled, _] = codex(done, " look at this:\n\n  include the examples\n", model);
            assert!(rests("codex", &ruled, "shop | Ready"), "{model}");
        }
        // A turn that has ended rests with an empty box, and so it does with a line in it.
        for below in ["Goal achieved", "Goal achieved (1m)"] {
            let shown = |line: &str| format!("› please ring\n\n{done}\n\n› {line}\n{below}\n");
            let empty = classify("codex", &shown("Ask Codex to do anything"), "");
            assert_eq!(empty.0, "done", "{below}");
            assert!(rests("codex", &shown("half a line"), ""), "{below}");
        }
        // An older box, with its last row right below it.
        let compact = format!("› please ring\n\n{done}\n\n› half a line\nGPT-6 · 75% left\n");
        assert!(rests("codex", &compact, "shop | Ready"));
        // Rows that belong to no empty box.
        for below in [
            "  Press enter to confirm or esc to go back",
            "  something of tomorrow",
            "",
        ] {
            for screen in codex(done, " Yes, proceed", below) {
                let told = below.is_empty() && screen.contains('─');
                assert_eq!(rests("codex", &screen, "shop | Ready"), told, "{below}");
            }
        }
    }

    #[test]
    fn before_the_first_turn_and_in_others() {
        let empty = include_str!("../../tests/questions/codex-none.txt");
        let prompt = "› Ask Codex to do anything";
        assert!(empty.contains(prompt) && !rests("codex", empty, ""));
        let begun = empty
            .replace(prompt, "› half a line")
            .replace("  ? for shortcuts", "");
        assert!(rests("codex", &begun, ""));
        for agent in ["qwen", "gemini", "opencode", "nobody"] {
            assert!(!rests(
                agent,
                &claude(" half a line", "  ? for shortcuts"),
                ""
            ));
        }
    }
}
