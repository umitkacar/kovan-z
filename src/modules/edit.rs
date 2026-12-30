//! Interactive changes to the local list. Never start a program to inspect it.
use super::*;
use crate::i18n::{Lang, Msg};
use crate::mux::settings;
use rustix::fs::mkdirat;
use std::io::{BufRead, Write};

type Entries = BTreeMap<String, Entry>;

fn error(msg: Msg) -> io::Error {
    io::Error::other(msg.text(Lang::from_env()))
}

fn snapshot(ground: &Path, home: &Path) -> io::Result<Option<Whole>> {
    let path = home.join(LIST);
    match whole(ground, &path, LINE) {
        Ok(file) => Ok(Some(file)),
        Err(e) if lack_of(&e, &path).0 == Lack::NotThere => Ok(None),
        Err(e) => Err(in_the_list(e)),
    }
}

// Walk from the verified home, without following a link even when creating
// the two directories for the first time. Never change existing permissions.
fn directory(ground: &Path, home: &Path) -> io::Result<OwnedFd> {
    let mut dir = at(ground, home)?;
    let mut here = home.to_owned();
    for name in [None, Some(".config"), Some("kovan")] {
        if let Some(name) = name {
            here.push(name);
            match mkdirat(&dir, name, Mode::RWXU) {
                Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                Err(e) => return Err(e.into()),
            }
            dir = openat(
                &dir,
                name,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )?;
        }
        let info = fstat(&dir)?;
        if FileType::from_raw_mode(info.st_mode) != FileType::Directory
            || info.st_uid != rustix::process::geteuid().as_raw()
            || info.st_mode & 0o022 != 0
        {
            return Err(io::Error::other(format!(
                "{} {here:?}",
                Msg::ModuleConfig.text(Lang::from_env())
            )));
        }
    }
    Ok(dir)
}

fn version(bytes: &[u8], name: &str) -> io::Result<Option<String>> {
    let invalid = || error(Msg::ModuleInvalid);
    let Some(data) = optional_member(bytes, b"module.json").ok_or_else(invalid)? else {
        return Ok(None);
    };
    let value = serde_json::from_slice::<Once>(data)
        .map_err(|_| invalid())?
        .0;
    let fields = value.as_object().ok_or_else(invalid)?;
    if fields.len() != 2 || fields.get("name").and_then(Value::as_str) != Some(name) {
        return Err(invalid());
    }
    let v = fields
        .get("version")
        .and_then(Value::as_str)
        .filter(|s| is_version(s))
        .ok_or_else(invalid)?;
    Ok(Some(v.to_owned()))
}

fn digest(file: &Whole) -> String {
    format!("{:x}", Sha256::digest(&file.bytes))
}

fn require_same(seen: Option<&[u8]>, current: Option<&[u8]>) -> io::Result<()> {
    if seen != current {
        return Err(error(Msg::SettingsChangedMeanwhile));
    }
    Ok(())
}

// The v1 list stores a digest, not a version. Only a retained archive with
// that exact digest can tell us the earlier version.
fn previous_version(ground: &Path, entry: &Entry, name: &str) -> Option<String> {
    let path = Path::new(&entry.path);
    let folder = path.parent()?.parent()?;
    for item in fs::read_dir(folder).ok()?.take(MOST).flatten() {
        let file_name = item.file_name();
        let Some(suffix) = file_name
            .to_str()
            .and_then(|s| s.strip_prefix("withdrawn-"))
        else {
            continue;
        };
        if suffix.len() != 24 || !suffix.bytes().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let old = item.path().join(path.file_name()?);
        if let Ok(file) = whole(ground, &old, PROGRAM) {
            if digest(&file) == entry.sha256 {
                return version(&file.bytes, name).ok().flatten();
            }
        }
    }
    None
}

fn inspect(
    ground: &Path,
    home: &Path,
    entries: &Entries,
    name: &str,
) -> io::Result<(Whole, Option<String>)> {
    let entry = &entries[name];
    let path = Path::new(&entry.path);
    if !is_plain(path) || folder_of(home, name, entry).is_none() {
        return Err(error(Msg::ModuleInvalid));
    }
    if around(home, entries, name, entry).is_some()
        || entries.iter().any(|(other, e)| {
            other != name
                && around(home, entries, other, e).as_deref() == folder_of(home, name, entry)
        })
    {
        return Err(error(Msg::ModuleNested));
    }
    let file = whole(ground, path, PROGRAM).map_err(|e| {
        let (_, place) = lack_of(&e, path);
        io::Error::other(format!(
            "{} {place:?}",
            Msg::ModuleOpen.text(Lang::from_env())
        ))
    })?;
    let reported = version(&file.bytes, name)?;
    Ok((file, reported))
}

fn confirm(prompt: Msg, lang: Lang) -> io::Result<()> {
    eprintln!("{} {}", prompt.text(lang), Msg::ModuleConfirm.text(lang));
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().lock().take(32).read_line(&mut line)?;
    let yes = if lang == Lang::Tr { "evet" } else { "yes" };
    if !line.ends_with('\n') || !line.trim().eq_ignore_ascii_case(yes) {
        return Err(error(Msg::ModuleCancel));
    }
    Ok(())
}

struct Prepared {
    old: Option<Whole>,
    list: Entries,
    bytes: Vec<u8>,
    program: Option<Whole>,
    preview: String,
    question: Option<Msg>,
    success: Msg,
}

pub(crate) fn edit(action: &str, args: &[&str]) -> io::Result<bool> {
    let lang = Lang::from_env();
    let usage = || {
        eprintln!("{}", Msg::ModuleUsage.text(lang));
        Ok(false)
    };
    let [arg] = args else { return usage() };
    let name = if action == "add" {
        let Some(name) = Path::new(arg)
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(|v| v.strip_suffix(".pyz"))
        else {
            return usage();
        };
        name
    } else {
        arg
    };
    if !is_name(name) {
        return usage();
    }
    if action != "off" {
        settings::require_person(lang, Msg::ModuleTerminal, Msg::ModuleAgent)?;
    }
    let home = home()?;
    let ground = Path::new("/");
    let Some(change) = prepare(ground, &home, action, name, arg)? else {
        println!("{}", Msg::ModuleNoChange.text(lang));
        return Ok(true);
    };
    if let Some(msg) = change.question {
        eprintln!("{}", change.preview);
        confirm(msg, lang)?;
    }
    commit(ground, &home, name, &change)?;
    println!("{name} · {}", change.success.text(lang));
    Ok(true)
}

fn prepare(
    ground: &Path,
    home: &Path,
    action: &str,
    name: &str,
    arg: &str,
) -> io::Result<Option<Prepared>> {
    let lang = Lang::from_env();
    let mut preview = String::new();
    if action == "add" && !Path::new(arg).is_absolute() {
        return Err(error(Msg::ModuleAbsolute));
    }
    let old = snapshot(ground, home)?;
    let mut list = old
        .as_ref()
        .map(|f| listed(&f.bytes))
        .transpose()?
        .unwrap_or_default();
    let before = list.get(name).cloned();
    let mut program = None;
    let success;
    let mut question = None;
    match action {
        "add" | "on" => {
            let enable = action == "on";
            if enable {
                if before.is_none() {
                    return Err(error(Msg::ModuleUnknown));
                }
            } else {
                if before.as_ref().is_some_and(|e| e.path != arg) {
                    return Err(error(Msg::ModuleConflict));
                }
                list.insert(
                    name.to_owned(),
                    Entry {
                        path: arg.to_owned(),
                        sha256: String::new(),
                        enabled: false,
                    },
                );
            }
            let (file, reported) = inspect(ground, home, &list, name)?;
            let sum = digest(&file);
            if let Some(prev) = &before {
                if prev.sha256 == sum && (!enable || prev.enabled) {
                    return Ok(None);
                }
                if prev.sha256 != sum {
                    if enable {
                        return Err(error(Msg::ModuleReplace));
                    }
                    let previous = previous_version(ground, prev, name);
                    preview = format!(
                        "{}\n{} · {} · SHA-256 {}\n",
                        Msg::ModuleChanged.text(lang),
                        Msg::ModuleBefore.text(lang),
                        previous
                            .as_deref()
                            .unwrap_or(Msg::ModulePreviousVersion.text(lang)),
                        prev.sha256
                    );
                }
            }
            let entry = list.get_mut(name).expect("entry checked");
            entry.sha256 = sum;
            entry.enabled = enable;
            preview.push_str(&format!(
                "{name} · {:?}\n{} · {}\nSHA-256 {}",
                entry.path,
                Msg::ModuleVersion.text(lang),
                reported
                    .as_deref()
                    .unwrap_or(Msg::ModuleUnknownVersion.text(lang)),
                entry.sha256
            ));
            program = Some(file);
            question = Some(if enable {
                Msg::ModuleEnable
            } else {
                Msg::ModuleAdd
            });
            success = if enable {
                Msg::ModuleIsOn
            } else {
                Msg::ModuleIsOff
            };
        }
        "off" => {
            let Some(entry) = list.get_mut(name) else {
                return Err(error(Msg::ModuleUnknown));
            };
            if !entry.enabled {
                return Ok(None);
            }
            entry.enabled = false;
            success = Msg::ModuleIsOff;
        }
        "forget" => {
            let Some(entry) = list.remove(name) else {
                return Ok(None);
            };
            if entry.enabled {
                return Err(error(Msg::ModuleStillOn));
            }
            preview = format!("{name} · {:?}", entry.path);
            question = Some(Msg::ModuleForget);
            success = Msg::ModuleForgotten;
        }
        _ => return Err(error(Msg::ModuleUsage)),
    }
    let mut bytes = serde_json::to_vec(&serde_json::json!({"version":1,"modules":&list}))?;
    bytes.push(b'\n');
    if bytes.len() > LINE || list.len() > MOST {
        return Err(error(Msg::ModuleLimit));
    }
    if listed(&bytes)? != list {
        return Err(error(Msg::ModuleInvalid));
    }
    Ok(Some(Prepared {
        old,
        list,
        bytes,
        program,
        preview,
        question,
        success,
    }))
}

fn commit(ground: &Path, home: &Path, name: &str, change: &Prepared) -> io::Result<()> {
    let dir = directory(ground, home)?;
    let pinned = fstat(&dir)?;
    settings::save_modules(
        dir,
        Lang::from_env(),
        || {
            let here = fstat(at(ground, &home.join(".config/kovan"))?)?;
            if (here.st_dev, here.st_ino) != (pinned.st_dev, pinned.st_ino) {
                return Err(error(Msg::SettingsChangedMeanwhile));
            }
            if let Some(file) = &change.program {
                let (now, _) = inspect(ground, home, &change.list, name)?;
                require_same(Some(&file.bytes), Some(&now.bytes))?;
                if !file.stands(ground, Path::new(&change.list[name].path)) {
                    return Err(error(Msg::SettingsChangedMeanwhile));
                }
            }
            let current = snapshot(ground, home)?;
            require_same(
                change.old.as_ref().map(|f| f.bytes.as_slice()),
                current.as_ref().map(|f| f.bytes.as_slice()),
            )
        },
        &change.bytes,
        || {
            if !snapshot(ground, home)?.is_some_and(|f| f.bytes == change.bytes) {
                return Err(error(Msg::ModuleReread));
            }
            Ok(())
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::tests::{archive, private, Place};

    const SUN: &str = "mesh-sundial";
    const CAL: &str = "mesh-calendar";

    fn example(place: &Place, folder: &str, name: &str, v: &str) -> String {
        use std::os::unix::fs::DirBuilderExt;
        let dir = place.home().join(folder).join("active");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .unwrap();
        let path = dir.join(format!("{name}.pyz"));
        let info = serde_json::to_vec(&serde_json::json!({"name":name,"version":v})).unwrap();
        private(
            &path,
            &archive(&[("__main__.py", b"print('hello')"), ("module.json", &info)]),
        );
        path.to_str().unwrap().to_owned()
    }

    fn apply(place: &Place, action: &str, name: &str, arg: &str) {
        let change = prepare(&place.ground, &place.home(), action, name, arg)
            .unwrap()
            .unwrap();
        commit(&place.ground, &place.home(), name, &change).unwrap();
    }

    #[test]
    fn register_enable_disable_forget_and_keep_the_neighbor() {
        let p = Place::new("four-commands");
        let home = p.home();
        let path = example(&p, "sun", SUN, "1.0.0");
        let calendar = example(&p, "calendar", CAL, "1.0.0");
        assert!(prepare(&p.ground, &home, "add", SUN, "active/mesh-sundial.pyz").is_err());
        let draft = prepare(&p.ground, &home, "add", SUN, &path)
            .unwrap()
            .unwrap();
        assert!(!home.join(LIST).exists());
        assert_eq!(draft.question, Some(Msg::ModuleAdd));
        commit(&p.ground, &home, SUN, &draft).unwrap();
        let before = fs::read(home.join(LIST)).unwrap();
        assert!(!listed(&before).unwrap()[SUN].enabled);
        let on = prepare(&p.ground, &home, "on", SUN, SUN).unwrap().unwrap();
        assert_eq!(on.question, Some(Msg::ModuleEnable));
        assert!(on.preview.contains("1.0.0") && on.preview.contains(&draft.list[SUN].sha256));
        assert_eq!(fs::read(home.join(LIST)).unwrap(), before);
        apply(&p, "add", CAL, &calendar);
        assert!(commit(&p.ground, &home, SUN, &on).is_err());
        assert_eq!(book(&p.ground, &home).unwrap().len(), 2);
        apply(&p, "on", SUN, SUN);
        assert!(prepare(&p.ground, &home, "forget", SUN, SUN).is_err());
        let other = example(&p, "second", SUN, "1.0.0");
        assert!(prepare(&p.ground, &home, "add", SUN, &other).is_err());
        fs::rename(home.join("sun/active"), home.join("sun/retired")).unwrap();
        apply(&p, "off", SUN, SUN);
        apply(&p, "forget", SUN, SUN);
        let remaining = book(&p.ground, &home).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[CAL].path, calendar);
        assert!(home.join("sun/retired/mesh-sundial.pyz").is_file());
    }

    #[test]
    fn a_new_release_needs_its_own_review_and_starts_off() {
        let p = Place::new("new-release");
        let home = p.home();
        let path = example(&p, "sun", SUN, "1.0.0");
        apply(&p, "add", SUN, &path);
        let pending = prepare(&p.ground, &home, "on", SUN, SUN).unwrap().unwrap();
        let prior = pending.list[SUN].sha256.clone();
        let saved = home.join("sun/withdrawn-0123456789abcdef01234567");
        fs::rename(home.join("sun/active"), &saved).unwrap();
        example(&p, "sun", SUN, "2.0.0");
        assert!(commit(&p.ground, &home, SUN, &pending).is_err());
        assert!(prepare(&p.ground, &home, "on", SUN, SUN).is_err());
        let update = prepare(&p.ground, &home, "add", SUN, &path)
            .unwrap()
            .unwrap();
        for expected in ["1.0.0", "2.0.0", &prior, &update.list[SUN].sha256] {
            assert!(update.preview.contains(expected));
        }
        assert_eq!(book(&p.ground, &home).unwrap()[SUN].sha256, prior);
        commit(&p.ground, &home, SUN, &update).unwrap();
        let now = book(&p.ground, &home).unwrap();
        assert!(!now[SUN].enabled);
        assert_ne!(now[SUN].sha256, prior);
        assert!(previous_version(&p.ground, &now[SUN], SUN).is_none());
    }

    #[test]
    fn confirmation_applies_only_to_the_version_shown() {
        let first = archive(&[("__main__.py", b"print('morning')")]);
        let next = archive(&[("__main__.py", b"print('evening')")]);
        assert!(require_same(Some(&first), Some(&first)).is_ok());
        assert!(require_same(Some(&first), Some(&next)).is_err());
    }

    #[test]
    fn two_first_additions_cannot_overwrite_each_other() {
        use std::os::unix::fs::DirBuilderExt;
        use std::sync::Barrier;
        let folder = std::env::temp_dir().join(format!("catalog-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&folder).unwrap();
        let list = folder.join("modules-v1.json");
        let both = Barrier::new(2);
        let add = |name: &str| {
            let dir = open(&folder, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty()).unwrap();
            let bytes = serde_json::to_vec(&serde_json::json!({"version":1,"modules":{
                name: {"path": format!("/example/{name}/active/{name}.pyz"), "enabled":false,
                       "sha256":format!("{:x}", Sha256::digest(name.as_bytes()))}
            }}))
            .unwrap();
            assert!(!list.exists());
            both.wait();
            settings::save_modules(
                dir,
                Lang::En,
                || {
                    let current = match fs::read(&list) {
                        Ok(current) => Some(current),
                        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                        Err(e) => return Err(e),
                    };
                    require_same(None, current.as_deref())
                },
                &bytes,
                || require_same(Some(&bytes), Some(&fs::read(&list)?)),
            )
        };
        let first = thread::scope(|scope| {
            let a = scope.spawn(|| add("mesh-sundial"));
            let b = add("mesh-calendar");
            let a = a.join().unwrap();
            assert_ne!(a.is_ok(), b.is_ok());
            a.is_ok()
        });
        let saved = listed(&fs::read(&list).unwrap()).unwrap();
        assert_eq!(saved.len(), 1);
        assert!(saved.contains_key(if first {
            "mesh-sundial"
        } else {
            "mesh-calendar"
        }));
        fs::remove_file(list).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn an_older_program_can_be_registered_without_a_version() {
        let file = archive(&[("__main__.py", b"print('hello')")]);
        assert_eq!(version(&file, "mesh-sundial").unwrap(), None);
    }

    #[test]
    fn the_name_and_version_come_from_a_separate_data_member() {
        let info = br#"{"name":"mesh-sundial","version":"1.2.3"}"#;
        let file = archive(&[("__main__.py", b"print('hello')"), ("module.json", info)]);
        assert_eq!(
            version(&file, "mesh-sundial").unwrap().as_deref(),
            Some("1.2.3")
        );
        assert!(version(&file, "mesh-calendar").is_err());
    }
}
