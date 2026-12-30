//! Language is a per-account preference. It never changes permissions.
use super::*;
use std::sync::OnceLock;

const NAME: &str = "language";
const TEMP: &str = ".language.next";
const MAX: u64 = 7; // "system" and the line ending

struct Choice {
    effective: Lang,
    source: &'static str,
    saved: Option<&'static str>,
    fault: Option<Fault>,
    folder_fault: bool,
}

fn choice(word: &str) -> Option<&'static str> {
    match word {
        "en" => Some("en"),
        "tr" => Some("tr"),
        "system" => Some("system"),
        _ => None,
    }
}

fn read_in(dir: &OwnedFd) -> Result<Option<&'static str>, Fault> {
    // Check the link count before reporting a repairable size error.
    let Some(fd) = checked_entry(dir, NAME, false, rustix::process::geteuid().as_raw())? else {
        return Ok(None);
    };
    let file = File::from(fd);
    let meta = file.metadata().map_err(unreadable)?;
    if meta.nlink() != 1 {
        return Err(Fault::NotAFile);
    }
    if meta.len() > MAX {
        return Err(Fault::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > MAX {
        return Err(Fault::TooLarge);
    }
    let line = std::str::from_utf8(&bytes).map_err(|_| Fault::UnknownWord)?;
    choice(line.strip_suffix('\n').unwrap_or(line))
        .map(Some)
        .ok_or(Fault::UnknownWord)
}

fn resolve(saved: Result<Option<&'static str>, Fault>, variable: &str) -> Choice {
    let (saved, fault) = match saved {
        Ok(word) => (word, None),
        Err(problem) => (None, Some(problem)),
    };
    let (selected, source) = match variable {
        "tr" | "en" => (variable, "variable"),
        _ => match saved {
            Some(word) => (word, "choice"),
            None => ("en", "default"),
        },
    };
    let effective = if selected == "system" {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        Lang::select(
            "system",
            [&var("LC_ALL"), &var("LC_MESSAGES"), &var("LANG")],
        )
    } else {
        Lang::select(selected, ["", "", ""])
    };
    Choice {
        effective,
        source,
        saved,
        fault,
        folder_fault: false,
    }
}

fn state() -> &'static Choice {
    static CHOICE: OnceLock<Choice> = OnceLock::new();
    CHOICE.get_or_init(|| {
        let place = Around::here().person;
        let dir = place.as_ref().ok_or(Fault::NoHome).and_then(folder);
        let folder_fault = dir.is_err();
        let saved = dir.and_then(|dir| dir.as_ref().map(read_in).unwrap_or(Ok(None)));
        Choice {
            folder_fault,
            ..resolve(saved, &std::env::var("KOVAN_LANGUAGE").unwrap_or_default())
        }
    })
}

pub(crate) fn current() -> Lang {
    state().effective
}

fn folder_explanation(err: &Fault, lang: Lang) -> String {
    format!("~/.config/kovan · {}", err.text(lang))
}

fn explanation(err: &Fault, lang: Lang) -> String {
    match err {
        Fault::UnknownWord => Msg::LanguageUnknown.text(lang).into(),
        Fault::TooLarge => Msg::LanguageTooLarge.text(lang).into(),
        _ => format!("~/.config/kovan/language · {}", err.text(lang)),
    }
}

fn previous_choice(
    result: Result<Option<&'static str>, Fault>,
    only_if_unset: bool,
) -> Result<Option<&'static str>, Fault> {
    match result {
        Err(Fault::UnknownWord | Fault::TooLarge) if !only_if_unset => Ok(None),
        other => other,
    }
}

fn save(word: &'static str, only_if_unset: bool, lang: Lang) -> io::Result<bool> {
    let explain = |err: Fault| refused(explanation(&err, lang));
    let place = Around::here()
        .person
        .ok_or_else(|| explain(Fault::NoHome))?;
    let dir = make_folder(&place).map_err(|e| refused(folder_explanation(&e, lang)))?;
    let file = File::from(dir);
    let _lock = hold(&file, lang)?;
    let dir: OwnedFd = file.into();
    let previous = previous_choice(read_in(&dir), only_if_unset).map_err(explain)?;
    if only_if_unset && previous.is_some() {
        return Ok(false);
    }
    if previous == Some(word) {
        return Ok(true);
    }
    let owner = rustix::process::geteuid().as_raw();
    let bytes = format!("{word}\n");
    if let Some(problem) = put_named(&dir, owner, bytes.as_bytes(), TEMP, NAME).map_err(explain)? {
        return Err(refused(
            Msg::SettingsNotOnDisk
                .text(lang)
                .replace("{}", &problem.text(lang)),
        ));
    }
    if read_in(&dir).map_err(explain)? != Some(word) {
        return Err(refused(Msg::SettingsNotReadBack.text(lang)));
    }
    Ok(true)
}

pub(crate) fn run(args: &[&str]) -> io::Result<()> {
    let initial = state();
    let lang = initial.effective;
    if args == ["--json"] {
        println!(
            "{}",
            serde_json::json!({
                "language":lang.code(), "decided_by":initial.source, "choice":initial.saved,
                "fault":initial.fault.as_ref().map(Fault::code)
            })
        );
        return Ok(());
    }
    let mut status = initial;
    let updated;
    let usage = || refused(Msg::LanguageHelp.text(lang));
    if !args.is_empty() {
        let (value, only) = match args {
            [word] => (*word, false),
            ["--if-unset", word] => (*word, true),
            _ => return Err(usage()),
        };
        let word = choice(value).ok_or_else(usage)?;
        if !save(word, only, lang)? {
            println!("{}", Msg::LanguageKept.text(lang));
            return Ok(());
        }
        updated = resolve(
            Ok(Some(word)),
            &std::env::var("KOVAN_LANGUAGE").unwrap_or_default(),
        );
        status = &updated;
    }
    let lang = status.effective;
    println!("{} · {}", Msg::LanguageSource.text(lang), lang.code());
    if let Some(word) = status.saved {
        println!("{} · {word}", Msg::LanguageChoice.text(lang));
    }
    if let Some(fault) = &status.fault {
        println!(
            "{} · {}",
            Msg::LanguageFault.text(lang),
            if status.folder_fault {
                folder_explanation(fault, lang)
            } else {
                explanation(fault, lang)
            }
        );
    }
    match status.source {
        "variable" => println!(
            "KOVAN_LANGUAGE={} · {}",
            lang.code(),
            Msg::LanguageFirst.text(lang)
        ),
        "default" => println!("{}", Msg::LanguageDefault.text(lang)),
        _ => {}
    }
    if !args.is_empty() {
        println!("{}", Msg::LanguageLater.text(lang));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_deliberate_choice_can_replace_a_content_fault() {
        for fault in [Fault::UnknownWord, Fault::TooLarge] {
            assert!(previous_choice(Err(fault.clone()), false)
                .unwrap()
                .is_none());
            assert!(previous_choice(Err(fault.clone()), true).is_err());
            for lang in [Lang::En, Lang::Tr] {
                assert_ne!(explanation(&fault, lang), fault.text(lang));
            }
        }
        for fault in [
            Fault::Owner,
            Fault::OthersWrite,
            Fault::Link,
            Fault::NotAFile,
            Fault::NoHome,
        ] {
            assert!(previous_choice(Err(fault.clone()), false).is_err());
            assert!(previous_choice(Err(fault), true).is_err());
        }
    }

    #[test]
    fn explicit_language_precedes_saved_choice() {
        for saved in [None, Some("en"), Some("tr"), Some("system")] {
            assert_eq!(resolve(Ok(saved), "en").effective, Lang::En);
            assert_eq!(resolve(Ok(saved), "tr").effective, Lang::Tr);
        }
        assert_eq!(resolve(Ok(Some("tr")), "").effective, Lang::Tr);
        assert_eq!(resolve(Ok(None), "").source, "default");
        assert_eq!(resolve(Err(Fault::NoHome), "").effective, Lang::En);
    }
}
