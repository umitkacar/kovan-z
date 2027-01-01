use super::*;
use serde_json::json;
use std::{
    fs,
    os::unix::fs::{symlink, DirBuilderExt, PermissionsExt},
    path::PathBuf,
};

const NAME: &str = "mesh-trial";
/// For one trial alone, and no setting of KOVAN.
const GROUND: &str = concat!("MODULES_TRIAL", "_GROUND");

/// A home of its own below a folder of its own. The folder is the ground: above it nothing is checked, for /tmp is everybody's.
pub(super) struct Place {
    pub(super) ground: PathBuf,
    root: PathBuf,
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.ground);
    }
}

pub(super) fn private(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

/// An archive as Python writes one that is not packed.
pub(super) fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut all, mut list) = (vec![], vec![]);
    for (name, bytes) in files {
        let at = u32::try_from(all.len()).unwrap().to_le_bytes();
        let size = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        let long = u16::try_from(name.len()).unwrap().to_le_bytes();
        // Flags, way of packing, time, date and check sum; both sizes; the length of the name and of what is added to it.
        let common = [&[0; 12][..], &size, &size, &long, &[0, 0]].concat();
        all.extend(
            [
                b"PK\x03\x04\x14\0".as_slice(),
                &common,
                name.as_bytes(),
                bytes,
            ]
            .concat(),
        );
        let mode = (0o100600u32 << 16).to_le_bytes();
        let entry = [
            b"PK\x01\x02\x14\x03\x14\0".as_slice(),
            &common,
            &[0; 6],
            &mode,
            &at,
            name.as_bytes(),
        ];
        list.extend(entry.concat());
    }
    let count = u16::try_from(files.len()).unwrap().to_le_bytes();
    let size = u32::try_from(list.len()).unwrap().to_le_bytes();
    let at = u32::try_from(all.len()).unwrap().to_le_bytes();
    all.extend(list);
    all.extend(
        [
            b"PK\x05\x06\0\0\0\0".as_slice(),
            &count,
            &count,
            &size,
            &at,
            &[0, 0],
        ]
        .concat(),
    );
    all
}

fn display() -> Value {
    json!({"en": {"title": "Trial", "summary": "Says who it is."}, "tr": {"title": "Deneme", "summary": "Kim olduğunu söyler."}})
}

fn module(main: &str) -> Vec<u8> {
    let words = display().to_string();
    archive(&[
        ("__main__.py", main.as_bytes()),
        ("display.json", words.as_bytes()),
    ])
}

fn hello_of(data: &Path) -> Value {
    json!({"contract": "mesh.module/1", "name": NAME, "version": "8.0.0-dev.2", "identity": "label", "profile": "personal-local",
           "capabilities": ["trial"], "requires_core": false, "pane_input": false, "data": data, "data_schema": 1,
           "needs": [], "uses": [], "leaves": [], "reaches": "this-computer", "view": false})
}

impl Place {
    pub(super) fn new(name: &str) -> Self {
        let ground =
            std::env::temp_dir().join(format!("kovan-modules-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ground);
        let root = ground.join("home/trial");
        for dir in [
            root.join("active"),
            root.join("data"),
            ground.join("home/.config/kovan"),
        ] {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)
                .unwrap();
        }
        Self { ground, root }
    }
    pub(super) fn home(&self) -> PathBuf {
        self.ground.join("home")
    }
    fn program(&self) -> PathBuf {
        self.root.join(format!("active/{NAME}.pyz"))
    }
    fn list(&self, text: &str) {
        private(&self.home().join(LIST), text.as_bytes());
    }
    /// Lays the program down and writes it into the list.
    fn add(&self, main: &str, enabled: bool) {
        let program = module(main);
        private(&self.program(), &program);
        self.list(&self.entry(&program, enabled).to_string());
    }
    fn entry(&self, program: &[u8], enabled: bool) -> Value {
        let sum = format!("{:x}", Sha256::digest(program));
        json!({"version": 1, "modules": {NAME: {"path": self.program(), "sha256": sum, "enabled": enabled}}})
    }
    fn rows(&self) -> io::Result<Vec<Value>> {
        let rows = all(&self.ground, &self.home())?;
        Ok(rows
            .iter()
            .map(|row| serde_json::to_value(row).unwrap())
            .collect())
    }
    fn row(&self) -> Value {
        let mut rows = self.rows().unwrap();
        assert_eq!(rows.len(), 1);
        rows.remove(0)
    }
    fn says(&self, hello: &Value) -> String {
        format!("print({:?})", hello.to_string())
    }
    fn state(&self) -> String {
        self.row()["state"].as_str().unwrap().to_owned()
    }
}

/// By /proc, so it can only say something on Linux; whoever asks it stands there alone too.
#[cfg(target_os = "linux")]
/// Z has ended and waits to be collected; X is being collected in this very moment, and is seen between the two.
fn lives(pid: i32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| !stat.contains(") Z ") && !stat.contains(") X "))
}

#[test]
fn without_a_list_nobody_has_added_a_module() {
    let place = Place::new("none");
    assert_eq!(place.rows().unwrap(), Vec::<Value>::new());
    // Also where the folders are open to others, as they are for many people who will never add one.
    let config = place.home().join(".config");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o775)).unwrap();
    assert_eq!(place.rows().unwrap(), Vec::<Value>::new());
    place.list(r#"{"version":1,"modules":{}}"#);
    let why = place.rows().unwrap_err().to_string();
    assert_eq!(why, format!("others can write into {}", config.display()));
    fs::set_permissions(&config, fs::Permissions::from_mode(0o700)).unwrap();
    place.list(r#"{"version":1,"modules":{}}"#);
    assert_eq!(place.rows().unwrap(), Vec::<Value>::new());
}

#[test]
fn a_list_that_cannot_be_trusted_is_an_error_and_never_empty() {
    let place = Place::new("list");
    let entry = r#"{"path":"/a/active/mesh-trial.pyz","sha256":"0000000000000000000000000000000000000000000000000000000000000000","enabled":false}"#;
    let good = format!(r#"{{"version":1,"modules":{{"mesh-trial":{entry}}}}}"#);
    place.list(&good);
    assert_eq!(place.state(), "disabled");
    for bad in [
        String::new(),
        "[]".into(),
        good.replace("\"version\":1", "\"version\":2"),
        good.replace("\"version\":1", "\"version\":1,\"version\":1"),
        good.replace("\"version\":1", "\"version\":1,\"more\":1"),
        format!(r#"{{"version":1,"modules":{{"mesh-trial":{entry},"mesh-trial":{entry}}}}}"#),
        good.replace("mesh-trial\":", "trial\":"),
        good.replace("mesh-trial\":", "mesh-\":"),
        good.replace("mesh-trial\":", "mesh-Trial\":"),
        good.replace("/a/active", "a/active"),
        good.replace("/a/active", "/a/../active"),
        good.replace("/a/active", "/a//active"),
        good.replace("0000\"", "000G\""),
        good.replace("0000\"", "000\""),
        good.replace("false", "0"),
        good.replace("\"enabled\":false", "\"enabled\":false,\"argv\":[]"),
        format!("{good}{}", " ".repeat(LINE)),
    ] {
        place.list(&bad);
        assert!(place.rows().is_err(), "{bad:.200}");
    }

    let list = place.home().join(LIST);
    place.list(&good);
    fs::set_permissions(&list, fs::Permissions::from_mode(0o640)).unwrap();
    assert!(place.rows().is_err());
    place.list(&good);
    let folder = list.parent().unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o770)).unwrap();
    assert!(place.rows().is_err());
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(place.state(), "disabled");
    fs::rename(&list, folder.join("other")).unwrap();
    symlink("other", &list).unwrap();
    assert!(place.rows().is_err());
}

#[test]
fn a_module_that_answers_is_ready() {
    let place = Place::new("ready");
    let hello = hello_of(&place.root.join("data"));
    place.add(&place.says(&hello), true);
    let mut row = place.row();
    let age = row["age_ms"].take().as_u64().unwrap();
    assert!(age < 60_000, "{age}");
    assert_eq!(
        row,
        json!({"schema": "kovan.modules/1", "fixture": false, "observation": null, "name": NAME, "profile": "personal-local",
               "identity": "label", "host_major": 1, "module_major": 1, "version": "8.0.0-dev.2", "state": "ready", "why": "ok",
               "action": "disable", "usable": true, "empty": null, "needs": [], "leaves": [], "place": null, "capabilities": ["trial"], "counts": [], "access": four("unknown", "unknown"), "pane_input": false,
               "view": false, "reaches": "this-computer", "age_ms": null, "display": display()})
    );
}

#[test]
fn what_is_switched_off_is_not_started() {
    let place = Place::new("off");
    let mark = place.root.join("data/mark");
    let main = format!("open({mark:?}, 'w')");
    place.add(&main, false);
    let row = place.row();
    assert_eq!(
        (&row["state"], &row["display"]),
        (&json!("disabled"), &display())
    );
    // It was not asked, so nobody knows: an entry of it can still stand in the settings of an agent.
    assert_eq!(row.get("leaves"), Some(&Value::Null));
    assert_eq!(
        (&row["version"], &row["age_ms"], &row["empty"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert!(!mark.exists());
    place.add(&main, true);
    assert_eq!(place.state(), "unavailable");
    assert!(mark.exists());
}

#[test]
fn only_the_program_that_the_list_means_is_started() {
    let place = Place::new("sum");
    let program = place.program();
    let says = place.says(&hello_of(&place.root.join("data")));
    let is_missing = |what: &str, why: &str, note: &str| {
        let rows = all(&place.ground, &place.home()).unwrap();
        let [row] = &rows[..] else {
            panic!("{what}: {rows:?}");
        };
        assert_eq!((row.state, row.why), ("missing", why), "{what}");
        assert!(row.display.is_none(), "{what}");
        let said = row.note.as_deref().unwrap_or_default();
        assert!(said.contains(note), "{what}: {said}");
        let place = row.place.as_deref().unwrap();
        let wanted = if why == "open-folder" {
            "home/trial/active"
        } else {
            "mesh-trial.pyz"
        };
        assert!(place.ends_with(wanted), "{what}: {place}");
        assert!(!serde_json::to_string(row).unwrap().contains("note"));
    };
    place.add(&says, true);
    assert_eq!(place.state(), "ready");

    private(&program, &module(&format!("{says} ")));
    is_missing(
        "another sum",
        "changed",
        "home/trial/active/mesh-trial.pyz is not the program that you added",
    );
    place.add(&says, true);
    fs::set_permissions(&program, fs::Permissions::from_mode(0o640)).unwrap();
    is_missing(
        "others can read it",
        "not-private",
        "you alone can read and write",
    );
    place.add(&says, true);
    let second = place.root.join("data/second");
    fs::hard_link(&program, &second).unwrap();
    is_missing("a second name", "not-private", "a file with one name");
    fs::remove_file(&second).unwrap();
    assert_eq!(place.state(), "ready");
    fs::set_permissions(place.root.join("active"), fs::Permissions::from_mode(0o720)).unwrap();
    is_missing(
        "others can write beside it",
        "open-folder",
        "home/trial/active",
    );
    fs::set_permissions(place.root.join("active"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::rename(&program, &second).unwrap();
    symlink(&second, &program).unwrap();
    is_missing("a link", "not-private", "mesh-trial.pyz is a link");
    fs::remove_file(&program).unwrap();
    is_missing("gone", "not-there", "mesh-trial.pyz is not there");
    let made = Command::new("mkfifo")
        .arg("-m600")
        .arg(&program)
        .status()
        .unwrap();
    assert!(made.success());
    is_missing("a pipe", "not-private", "has to be a file");
}

// The trial's own program reads its open files in /proc.
#[cfg(target_os = "linux")]
#[test]
fn it_runs_by_itself() {
    let place = Place::new("alone");
    let data = place.root.join("data");
    // As a script leaves the file of its lock open for all that it starts.
    let lock = fs::File::create(data.join("lock")).unwrap();
    rustix::io::fcntl_setfd(&lock, rustix::io::FdFlags::empty()).unwrap();
    let main = format!(
        "import os, sys, json\nopen({:?}, 'w').write(json.dumps([sorted(os.environ), os.getcwd(), sys.argv[1:], \
         [os.readlink('/proc/self/fd/' + n) for n in os.listdir('/proc/self/fd') if int(n) > 2 and os.path.exists('/proc/self/fd/' + n)], \
         sys.flags.isolated, sys.flags.no_site]))\n{}",
        data.join("seen"),
        place.says(&hello_of(&data))
    );
    place.add(&main, true);
    assert_eq!(place.state(), "ready");
    let seen: Value = serde_json::from_slice(&fs::read(data.join("seen")).unwrap()).unwrap();
    // LC_CTYPE is Python's own.
    let own: Vec<_> = seen[0]
        .as_array()
        .unwrap()
        .iter()
        .filter(|name| *name != "LC_CTYPE")
        .collect();
    assert_eq!(own, ["HOME", "LANG", "PATH"]);
    assert_eq!(
        seen[1],
        json!(fs::canonicalize(place.root.join("active")).unwrap())
    );
    assert_eq!(seen[2], json!(["hello"]));
    let open = seen[3].to_string();
    assert!(!open.contains("lock"), "{open}");
    assert_eq!((&seen[4], &seen[5]), (&json!(1), &json!(1)));
}

#[cfg(target_os = "linux")]
#[test]
fn whoever_does_not_answer_is_ended_with_all_that_it_started() {
    let place = Place::new("late");
    let pid = place.root.join("data/pid");
    let says = place.says(&hello_of(&place.root.join("data")));
    let main = format!(
        "import subprocess, time\nchild = subprocess.Popen(['/bin/sleep', '60'])\nopen({pid:?}, 'w').write(str(child.pid))\n{says}\nimport sys\nsys.stdout.flush()\ntime.sleep(60)"
    );
    place.add(&main, true);
    let begun = Instant::now();
    assert_eq!(place.state(), "unavailable");
    assert!(
        begun.elapsed() < Duration::from_secs(20),
        "{:?}",
        begun.elapsed()
    );
    let pid: i32 = fs::read_to_string(&pid).unwrap().parse().unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while lives(pid) && Instant::now() < end {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!lives(pid));
}

/// Not a test by itself: the program that the next one ends by force.
#[test]
#[ignore]
fn asks_a_module_that_hangs() {
    if let Some(ground) = std::env::var_os(GROUND) {
        let ground = PathBuf::from(ground);
        let _ = all(&ground, &ground.join("home"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn whoever_ends_kovan_by_force_ends_the_module_too() {
    let place = Place::new("force");
    let pid = place.root.join("data/pid");
    place.add(
        &format!("import os, signal, time\nsignal.signal(signal.SIGTERM, signal.SIG_IGN)\nopen({pid:?}, 'w').write(str(os.getpid()) + ' ')\ntime.sleep(60)"),
        true,
    );
    let mut asks = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "modules::tests::asks_a_module_that_hangs",
            "--ignored",
        ])
        .env(GROUND, &place.ground)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    let module = loop {
        let said = fs::read_to_string(&pid).unwrap_or_default();
        if let Some(number) = said.strip_suffix(' ') {
            break number.parse::<i32>().unwrap();
        }
        assert!(Instant::now() < end, "the module never began");
        thread::sleep(Duration::from_millis(5));
    };
    asks.kill().unwrap();
    asks.wait().unwrap();
    // Without the cure it lives for its whole minute, for nobody counts its two seconds any more.
    let end = Instant::now() + Duration::from_secs(20);
    while lives(module) && Instant::now() < end {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!lives(module));
}

#[test]
fn a_file_that_the_list_names_wrongly_or_that_is_too_long() {
    let place = Place::new("wrong");
    let why = |path: &Path| {
        let program = module("");
        let mut list = place.entry(&program, true);
        list["modules"][NAME]["path"] = json!(path);
        place.list(&list.to_string());
        let row = place.row();
        assert_eq!(row["place"], json!(path));
        row["why"].as_str().unwrap().to_owned()
    };
    let beside = place.root.join(format!("{NAME}.pyz"));
    private(&beside, &module(""));
    assert_eq!(why(&beside), "wrong-path");
    assert_eq!(why(&place.root.join("active/other.pyz")), "wrong-path");
    let long = fs::File::create(place.program()).unwrap();
    long.set_len(PROGRAM as u64 + 1).unwrap();
    fs::set_permissions(place.program(), fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(why(&place.program()), "not-readable");
    // A folder that this account may not enter: nobody else has the file, and still it cannot be read.
    if !rustix::process::geteuid().is_root() {
        let active = place.root.join("active");
        fs::set_permissions(&active, fs::Permissions::from_mode(0o000)).unwrap();
        let closed = place.row();
        fs::set_permissions(&active, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(closed["why"], json!("not-readable"));
        assert_eq!(closed["place"], json!(active));
    }
}

#[test]
fn a_module_inside_another_ones_folder_is_not_started() {
    let place = Place::new("inside");
    let began = place.ground.join("began");
    let main = format!("open({:?}, 'a').write('x')", began);
    let program = module(&main);
    let other = "mesh-other";
    let mut list = place.entry(&program, true);
    let sum = list["modules"][NAME]["sha256"].clone();
    private(&place.program(), &program);
    let outside = place.root.with_file_name("trial-2");
    for (folder, why, about) in [
        (
            place.root.join("data/inner"),
            "wrong-path",
            Some(&place.root),
        ),
        // Beside each other, and a name that only begins like the other's.
        (outside.clone(), "no-answer", None),
    ] {
        let path = folder.join(format!("active/{other}.pyz"));
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path.parent().unwrap())
            .unwrap();
        private(&path, &program);
        // Whether the outer one is switched on does not matter: its folder is copied and put back all the same.
        list["modules"][NAME]["enabled"] = json!(false);
        list["modules"][other] = json!({"path": path, "sha256": sum, "enabled": true});
        place.list(&list.to_string());
        let rows = place.rows().unwrap();
        let row = rows.iter().find(|row| row["name"] == json!(other)).unwrap();
        assert_eq!(row["why"], json!(why), "{folder:?}");
        assert_eq!(row["place"], json!(about));
        assert_eq!(began.exists(), about.is_none());
    }
    // A path that names no module takes no folder: a slip of the pen in one line is no reason against the others.
    let good = json!({"path": outside.join(format!("active/{other}.pyz")), "sha256": sum, "enabled": true});
    list["modules"][other] = good;
    // NAME forgotten in the example of the guide: that is the person's home, where all the others lie.
    let home = place.home().join("active/mesh-slip.pyz");
    for slip in [
        home.to_str().unwrap(),
        "/x/y",
        "/active/mesh-slip.pyz",
        "/x/active/other.pyz",
        "/x/bin/mesh-slip.pyz",
    ] {
        list["modules"]["mesh-slip"] = json!({"path": slip, "sha256": sum, "enabled": false});
        place.list(&list.to_string());
        let rows = place.rows().unwrap();
        let why = |name: &str| rows.iter().find(|row| row["name"] == name).unwrap()["why"].clone();
        assert_eq!(why(other), json!("no-answer"), "{slip}");
        assert_eq!(why("mesh-slip"), json!("disabled"), "{slip}");
        list["modules"]["mesh-slip"]["enabled"] = json!(true);
        place.list(&list.to_string());
        let rows = place.rows().unwrap();
        let slipped = rows.iter().find(|row| row["name"] == "mesh-slip").unwrap();
        assert_eq!(slipped["why"], json!("wrong-path"), "{slip}");
        assert_eq!(slipped["place"], json!(slip));
    }
    list["modules"].as_object_mut().unwrap().remove("mesh-slip");
    // One folder for two is inside for both.
    let path = place.root.join(format!("active/{other}.pyz"));
    private(&path, &program);
    list["modules"][NAME]["enabled"] = json!(true);
    list["modules"][other]["path"] = json!(path);
    place.list(&list.to_string());
    for row in place.rows().unwrap() {
        assert_eq!(row["why"], json!("wrong-path"));
    }
}

#[test]
fn half_an_answer_is_none() {
    let place = Place::new("half");
    let hello = hello_of(&place.root.join("data"));
    let line = hello.to_string();
    for (what, main) in [
        ("nothing", String::new()),
        (
            "another status",
            format!("print({line:?}); raise SystemExit(3)"),
        ),
        ("without an end", "while True: print('x' * 4096)".into()),
    ] {
        place.add(&main, true);
        let row = place.row();
        assert_eq!(
            (&row["state"], &row["why"], &row["age_ms"]),
            (&json!("unavailable"), &json!("no-answer"), &Value::Null),
            "{what}"
        );
    }
    for (what, main) in [
        ("no end of the line", format!("print({line:?}, end='')")),
        ("two lines", format!("print({line:?}); print({line:?})")),
        (
            "no UTF-8",
            "import sys; sys.stdout.buffer.write(b'\\xff\\n')".into(),
        ),
        (
            "another form of a version",
            format!("print({:?})", line.replace("-dev.2", "-RC1")),
        ),
    ] {
        place.add(&main, true);
        let row = place.row();
        assert_eq!(
            [&row["state"], &row["why"], &row["action"]],
            [
                &json!("unavailable"),
                &json!("not-understood"),
                &json!("update_module")
            ],
            "{what}"
        );
    }
    place.add("raise SystemExit(5)", true);
    assert_eq!(place.state(), "module_too_old");
    place.add("raise SystemExit(4)", true);
    let row = place.row();
    assert_eq!(
        [&row["state"], &row["why"]],
        [&json!("unavailable"), &json!("no-runtime")]
    );
}

#[test]
fn what_it_says_has_to_be_right() {
    let data = Path::new("/somewhere/data");
    let hello = hello_of(data);
    let after = |change: &dyn Fn(&mut Map<String, Value>)| {
        let mut said = hello.clone();
        change(said.as_object_mut().unwrap());
        let mut asked = Asked {
            name: NAME.into(),
            state: State::Unavailable,
            major: None,
            version: None,
            needs: vec![],
            leaves: None,
            counts: vec![],
            said: vec![],
            words: None,
            note: None,
            place: None,
            heard: None,
        };
        read(&mut asked, format!("{said}\n").as_bytes(), data);
        asked
    };
    let with = |field: &str, value: Value| {
        let asked = after(&|said| {
            said.insert(field.into(), value.clone());
        });
        (asked.state, asked.major)
    };
    let ready = (State::Ready, Some(1));
    assert_eq!(after(&|_| {}).state, State::Ready);
    // What it does not know is passed over.
    assert_eq!(with("later", json!({"a": 1})), ready);
    assert_eq!(with("capabilities", json!(["later-verb", "trial"])), ready);

    assert_eq!(
        with("contract", json!("mesh.module/2")),
        (State::HostTooOld, Some(2))
    );
    assert_eq!(
        with("contract", json!("mesh.module/0")),
        (State::ModuleTooOld, Some(0))
    );
    assert_eq!(with("data_schema", json!(2)), (State::HostTooOld, None));
    let needs = after(&|said| {
        said.insert("needs".into(), json!(["mesh-other/1"]));
    });
    assert_eq!(
        (needs.state, needs.needs),
        (State::DependencyMissing, vec!["mesh-other/1".to_owned()])
    );

    let leaves = after(&|said| {
        said.insert("leaves".into(), json!(["claude", "codex"]));
    });
    assert_eq!(leaves.state, State::Ready);
    assert_eq!(leaves.row().leaves.unwrap(), ["claude", "codex"]);
    // It answered whole, and it needs another module: what it said is known.
    let not_yet = after(&|said| {
        said.insert("leaves".into(), json!(["claude"]));
        said.insert("needs".into(), json!(["mesh-other/1"]));
    });
    assert_eq!(not_yet.row().leaves.unwrap(), ["claude"]);
    // None is not "nowhere": of an answer that cannot be used nothing is taken.
    let odd = after(&|said| {
        said.insert("leaves".into(), json!(["claude"]));
        said.insert("view".into(), json!(true));
    });
    assert!(odd.row().leaves.is_none());

    for (field, value) in [
        ("contract", json!("mesh.module/01")),
        ("contract", json!("mesh.module/+1")),
        ("contract", json!("mesh.module/")),
        ("contract", json!(1)),
        ("name", json!("mesh-other")),
        ("data", json!("/elsewhere")),
        ("profile", json!("company")),
        ("identity", json!("admin")),
        ("reaches", json!("network")),
        ("pane_input", json!(true)),
        ("requires_core", json!(0)),
        ("view", json!(true)),
        ("uses", json!(["ssh"])),
        ("leaves", json!(["/etc"])),
        ("leaves", json!(["claude", "claude"])),
        ("leaves", json!([""])),
        ("leaves", json!("claude")),
        ("version", json!("8.0")),
        ("version", json!("8.0.0-")),
        ("version", json!("8.0.0\u{1b}[31m")),
        ("data_schema", json!(true)),
        ("data_schema", json!(1.0)),
        ("needs", json!(["mesh-other"])),
        ("needs", json!(["mesh-other/01"])),
        ("needs", json!("mesh-other/1")),
        ("capabilities", json!([])),
        ("capabilities", json!(["other"])),
        ("capabilities", json!(["trial", "trial"])),
        ("capabilities", json!(["trial", ""])),
        ("capabilities", json!(["trial", {}])),
        ("capabilities", json!("trial")),
    ] {
        assert_eq!(
            with(field, value.clone()),
            (State::Unavailable, None),
            "{field} {value}"
        );
    }
    for field in hello.as_object().unwrap().keys() {
        let asked = after(&|said| {
            said.remove(field);
        });
        assert_eq!(asked.state, State::Unavailable, "without {field}");
    }
    assert!(one_line(b"{\"a\":1,\"a\":1}\n").is_none());
    assert!(one_line(b"{\"a\":{\"b\":1,\"b\":2}}\n").is_none());
    assert!(one_line(b"{\"a\":1}\n").is_some());
}

#[test]
fn a_need_that_is_met_is_no_lack() {
    let one = |name: &str, state: State, needs: &[&str]| Asked {
        name: name.into(),
        state,
        major: Some(1),
        version: Some("1.0.0".into()),
        needs: needs.iter().map(|need| need.to_string()).collect(),
        leaves: None,
        counts: vec![],
        said: vec![],
        words: None,
        note: None,
        place: None,
        heard: None,
    };
    let lacks = State::DependencyMissing;
    let mut all = [
        one("mesh-a", lacks, &["mesh-b/1"]),
        one("mesh-b", lacks, &["mesh-c/1"]),
        one("mesh-c", State::Ready, &[]),
        one("mesh-d", lacks, &["mesh-c/1", "mesh-gone/1"]),
        one("mesh-e", lacks, &["mesh-c/2"]),
        one("mesh-f", lacks, &["mesh-off/1"]),
        one("mesh-off", State::Disabled, &[]),
        one("mesh-x", lacks, &["mesh-y/1"]),
        one("mesh-y", lacks, &["mesh-x/1"]),
    ];
    meet(&mut all);
    let ready: Vec<_> = all
        .iter()
        .filter(|one| one.state == State::Ready)
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(ready, ["mesh-a", "mesh-b", "mesh-c"]);
    let left: Vec<_> = all[3..].iter().map(|one| one.needs.join(" ")).collect();
    assert_eq!(
        left,
        [
            "mesh-gone/1",
            "mesh-c/2",
            "mesh-off/1",
            "",
            "mesh-y/1",
            "mesh-x/1"
        ]
    );
}

#[test]
fn words_that_a_page_may_show() {
    let of = |said: &Value| words(&archive(&[("display.json", said.to_string().as_bytes())]));
    assert_eq!(of(&display()), Some(display()));
    for title in [
        "",
        " ",
        "a\n",
        "a\tb",
        "\u{202e}abc",
        "a\u{200d}b",
        "a\u{a0}b",
        "a\u{2028}b",
        "<b>",
        "a&b",
        &"ü".repeat(25),
    ] {
        let mut said = display();
        said["tr"]["title"] = json!(title);
        assert_eq!(of(&said), None, "{title:?}");
    }
    for change in [
        json!({"de": {}}),
        json!({"tr": null}),
        json!({"tr": {"title": "a"}}),
        json!({"tr": {"title": "a", "summary": "b", "link": "c"}}),
    ] {
        let mut said = display();
        said.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        assert_eq!(of(&said), None, "{change}");
    }
}

#[test]
fn an_archive_out_of_the_ordinary_has_no_words() {
    let text = display().to_string();
    let good = archive(&[("a", b"1"), ("display.json", text.as_bytes()), ("b", b"2")]);
    assert_eq!(member(&good, b"display.json"), Some(text.as_bytes()));
    assert_eq!(member(&good, b"none"), None);
    assert_eq!(member(&archive(&[("a", b"1"), ("a", b"1")]), b"a"), None);
    assert_eq!(
        member(&archive(&[("a", &[b' '; WORDS])]), b"a").map(<[u8]>::len),
        Some(WORDS)
    );
    assert_eq!(member(&archive(&[("a", &[b' '; WORDS + 1])]), b"a"), None);
    // With one byte less at any place there is no panic, and no words either: the list of the archive lies elsewhere then.
    for cut in 0..good.len() {
        let mut less = good.clone();
        less.remove(cut);
        assert!(member(&less, b"display.json").is_none_or(|found| found == text.as_bytes()));
        assert!(member(&good[..cut], b"display.json").is_none());
    }
}

/// A module that offers to count. It writes down each word that it was started with, one start a line.
fn counts(place: &Place, hello: &Value, answer: &str) -> String {
    format!(
        "import json, sys, time\nopen({:?}, 'a').write(json.dumps(sys.argv[1:]) + '\\n')\nif sys.argv[1:] == ['hello']:\n    {}\n    sys.exit()\n{answer}",
        place.root.join("data/started"),
        place.says(hello)
    )
}

fn offering(place: &Place, list: Value) -> Value {
    let mut hello = hello_of(&place.root.join("data"));
    hello["counts"] = list;
    hello
}

impl Place {
    fn count(&self, label: Option<&str>) -> Value {
        serde_json::to_value(counted(&self.ground, &self.home(), NAME, label).unwrap()).unwrap()
    }
    /// What it was started with since the last look.
    fn started(&self) -> Vec<Value> {
        let file = self.root.join("data/started");
        let text = fs::read_to_string(&file).unwrap_or_default();
        let _ = fs::remove_file(&file);
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

#[test]
fn a_number_and_nothing_else_comes_from_a_module_that_offers_it() {
    let place = Place::new("count");
    let hello = offering(&place, json!(["unread", "a-word-of-later"]));
    place.add(&counts(&place, &hello, "print('{\"unread\": 2}')"), true);
    assert_eq!(place.row()["counts"], json!(["unread"]));
    // The list alone counts nothing.
    assert_eq!(place.started(), [json!(["hello"])]);
    let all = json!({"module": NAME, "as": null, "state": "ready", "why": null, "access": "unknown", "unread": 2});
    assert_eq!(place.count(None), all);
    assert_eq!(
        place.started(),
        [json!(["hello"]), json!(["trial", "count", "--json"])]
    );
    let one = json!({"module": NAME, "as": "codex", "state": "ready", "why": null, "access": "unknown", "unread": 2});
    assert_eq!(place.count(Some("codex")), one);
    assert_eq!(
        place.started(),
        [
            json!(["hello"]),
            json!(["trial", "count", "--as", "codex", "--json"])
        ]
    );
}

#[test]
fn not_known_is_another_thing_than_none() {
    let place = Place::new("unknown");
    let hello = offering(&place, json!(["unread"]));
    for (what, answer, why, unread) in [
        ("none waits", "print('{\"unread\": 0}')", None, Some(0)),
        (
            "the most",
            "print('{\"unread\": 999999}')",
            None,
            Some(999_999),
        ),
        (
            "too many",
            "print('{\"unread\": 1000000}')",
            Some("not-understood"),
            None,
        ),
        (
            "below none",
            "print('{\"unread\": -1}')",
            Some("not-understood"),
            None,
        ),
        (
            "a part",
            "print('{\"unread\": 1.5}')",
            Some("not-understood"),
            None,
        ),
        (
            "a text",
            "print('{\"unread\": \"2\"}')",
            Some("not-understood"),
            None,
        ),
        (
            "null",
            "print('{\"unread\": null}')",
            Some("not-understood"),
            None,
        ),
        (
            "a word more",
            "print('{\"unread\": 2, \"from\": \"ada\"}')",
            Some("not-understood"),
            None,
        ),
        (
            "twice",
            "print('{\"unread\": 2, \"unread\": 3}')",
            Some("not-understood"),
            None,
        ),
        (
            "a line more",
            "print('{\"unread\": 2}\\n')",
            Some("not-understood"),
            None,
        ),
        (
            "no end",
            "print('{\"unread\": 2}', end='')",
            Some("not-understood"),
            None,
        ),
        ("nothing", "pass", Some("not-understood"), None),
        (
            "another exit",
            "print('{\"unread\": 2}')\nsys.exit(3)",
            Some("no-answer"),
            None,
        ),
        (
            "too late",
            "print('{\"unread\": 2}', flush=True)\ntime.sleep(30)",
            Some("no-answer"),
            None,
        ),
    ] {
        place.add(&counts(&place, &hello, answer), true);
        let said = place.count(Some("codex"));
        assert_eq!(said["state"], "ready", "{what}");
        assert_eq!(said["why"], json!(why), "{what}");
        assert_eq!(said["unread"], json!(unread), "{what}");
    }
}

#[test]
fn whoever_does_not_offer_it_or_is_not_ready_is_not_asked() {
    let place = Place::new("unasked");
    let two = "print('{\"unread\": 2}')";
    let data = place.root.join("data");
    let said = |place: &Place| {
        let one = place.count(None);
        assert_eq!(one["unread"], Value::Null);
        (
            one["state"].as_str().unwrap().to_owned(),
            one["why"].as_str().unwrap().to_owned(),
        )
    };
    let pair = |state: &str, why: &str| (state.to_owned(), why.to_owned());
    // A module of before this word, and one that offers only what is not known here.
    for hello in [hello_of(&data), offering(&place, json!(["later"]))] {
        place.add(&counts(&place, &hello, two), true);
        assert_eq!(place.row()["counts"], json!([]));
        place.started();
        assert_eq!(said(&place), pair("ready", "no-count"));
        assert_eq!(place.started(), [json!(["hello"])]);
    }
    let right = offering(&place, json!(["unread"]));
    place.add(&counts(&place, &right, two), false);
    assert_eq!(said(&place), pair("disabled", "disabled"));
    assert_eq!(place.started(), Vec::<Value>::new());
    let mut needy = right.clone();
    needy["needs"] = json!(["mesh-other/1"]);
    place.add(&counts(&place, &needy, two), true);
    assert_eq!(said(&place), pair("dependency_missing", "needs"));
    assert!(place.started().iter().all(|one| *one == json!(["hello"])));
    // Said, but not as a list of words.
    for wrong in [
        json!("unread"),
        json!(["unread", "unread"]),
        json!([1]),
        json!(null),
    ] {
        place.add(&counts(&place, &offering(&place, wrong), two), true);
        assert_eq!(said(&place), pair("unavailable", "not-understood"));
        assert_eq!(place.started(), [json!(["hello"])]);
    }
    place.add(&counts(&place, &right, two), true);
    private(&place.program(), &module("print('another one')"));
    assert_eq!(said(&place), pair("missing", "changed"));
    // Whoever does not stand in the list is no module without messages.
    place.list(r#"{"version":1,"modules":{}}"#);
    let none = counted(&place.ground, &place.home(), NAME, None).unwrap_err();
    assert_eq!(none.to_string(), "mesh-trial does not stand in it");
    fs::remove_file(place.home().join(LIST)).unwrap();
    assert!(counted(&place.ground, &place.home(), NAME, None).is_err());
}

#[test]
fn a_program_that_changes_behind_its_hello_is_not_asked() {
    let place = Place::new("swapped");
    let hello = offering(&place, json!(["unread"]));
    // It says who it is, and writes over itself.
    let main = format!(
        "import sys\n{}\nopen(sys.argv[0], 'ab').write(b' ')",
        place.says(&hello)
    );
    place.add(&main, true);
    let said = place.count(None);
    assert_eq!(said["state"], "missing");
    assert_eq!(said["why"], "changed");
    assert_eq!(said["unread"], Value::Null);
}

#[test]
fn a_name_is_never_taken_for_an_option() {
    for good in ["codex", "Ada", "7", "codex-2_b", &"a".repeat(48)] {
        assert!(is_label(good), "{good}");
    }
    for bad in [
        "",
        "-",
        "--json",
        "_a",
        "a b",
        "a.b",
        "a/b",
        "çınar",
        "a\n",
        &"a".repeat(49),
    ] {
        assert!(!is_label(bad), "{bad:?}");
    }
}

#[test]
fn only_the_one_that_has_said_hello_is_asked_and_only_while_it_is_on() {
    let place = Place::new("meanwhile");
    let hello = offering(&place, json!(["unread"]));
    let list = place.home().join(LIST);
    // While it says hello, the person switches it off, or names another program in the list.
    for (change, state, why) in [
        ("d['modules'][n]['enabled'] = False", "disabled", "disabled"),
        ("d['modules'][n]['sha256'] = '0' * 64", "missing", "changed"),
    ] {
        let meanwhile = format!(
            "n = {NAME:?}\nif sys.argv[1:] == ['hello']:\n    d = json.load(open({list:?}))\n    {change}\n    open({list:?}, 'w').write(json.dumps(d))\n"
        );
        let main = counts(&place, &hello, "print('{\"unread\": 2}')").replacen(
            "import json, sys, time\n",
            &format!("import json, sys, time\n{meanwhile}"),
            1,
        );
        place.add(&main, true);
        place.started();
        let said = place.count(None);
        assert_eq!((&said["state"], &said["why"]), (&json!(state), &json!(why)));
        assert_eq!(said["unread"], Value::Null);
        assert_eq!(place.started(), [json!(["hello"])]);
    }
    // And when it is taken out of the list, that is an error as if it had never stood there.
    let main = counts(&place, &hello, "print('{\"unread\": 2}')").replacen(
        "import json, sys, time\n",
        &format!("import json, sys, time\nopen({list:?}, 'w').write(json.dumps(dict(version=1, modules=dict())))\n"),
        1,
    );
    place.add(&main, true);
    let gone = counted(&place.ground, &place.home(), NAME, None).unwrap_err();
    assert_eq!(gone.kind(), io::ErrorKind::NotFound);
}

/// Answers each of two operations with its own line, and ends with this exit status when it is not 0.
const BOTH: &str = "print('{\"unread\": 2}' if sys.argv[2] == 'count' else '{\"waiting\": 1, \"unhandled\": 2, \"newer\": 3}')";

fn four(unread: &str, questions: &str) -> Value {
    json!({"unread": unread, "questions": questions, "turns": "unknown", "recent": "unknown"})
}

#[test]
fn what_wants_a_plan_is_not_asked_and_the_other_operation_is() {
    let place = Place::new("access");
    for (unread, questions) in [("allowed", "plan_required"), ("plan_required", "allowed")] {
        let mut hello = offering(&place, json!(["unread", "questions"]));
        // A name of later is passed over, in the list and here.
        hello["access"] = json!({"questions": questions, "unread": unread, "later": "allowed"});
        place.add(&counts(&place, &hello, BOTH), true);
        let row = place.row();
        // The module is ready, whatever wants a plan, and nothing in its row speaks for it as a whole.
        assert_eq!(
            (&row["state"], &row["usable"]),
            (&json!("ready"), &json!(true))
        );
        assert_eq!(row["access"], four(unread, questions));
        place.started();
        let count = place.count(None);
        let three = place.questions();
        let asked: Vec<_> = place
            .started()
            .into_iter()
            .filter(|one| *one != json!(["hello"]))
            .collect();
        let (open, shut, number, word) = if unread == "allowed" {
            (&count, &three, "unread", "count")
        } else {
            (&three, &count, "waiting", "questions")
        };
        assert_eq!(
            asked,
            [json!(["trial", word, "--json"])],
            "only what is allowed is asked"
        );
        assert_eq!(
            (&open["access"], &open["why"]),
            (&json!("allowed"), &Value::Null)
        );
        assert!(open[number].is_u64(), "{open}");
        assert_eq!(
            (&shut["access"], &shut["why"]),
            (&json!("plan_required"), &json!("plan-required"))
        );
        assert_eq!(shut["state"], "ready");
        for field in ["unread", "waiting", "unhandled", "newer", "elapsed_ms"] {
            assert!(shut.get(field).is_none_or(Value::is_null), "{shut}");
        }
    }
}

#[test]
fn a_module_that_wants_a_plan_for_everything_is_ready() {
    let place = Place::new("access-all");
    let mut hello = offering(&place, json!(["unread", "questions"]));
    hello["access"] =
        json!({"unread": "plan_required", "questions": "plan_required", "turns": "allowed"});
    place.add(&counts(&place, &hello, BOTH), true);
    // What it does not offer nobody knows, whatever it says of it.
    assert_eq!(
        (place.state().as_str(), &place.row()["access"]),
        ("ready", &four("plan_required", "plan_required"))
    );
}

#[test]
fn what_a_module_has_not_said_plainly_is_not_known_and_comes_as_before() {
    let place = Place::new("access-none");
    let none = four("unknown", "unknown");
    for (said, access) in [
        (None, &none),
        (Some(json!(null)), &none),
        (Some(json!("allowed")), &none),
        (Some(json!(["unread"])), &none),
        (Some(json!({"unread": true, "questions": 1})), &none),
        (
            Some(json!({"unread": "Allowed", "questions": "plan-required"})),
            &none,
        ),
        // One slip is one word; the other stands.
        (
            Some(json!({"unread": {}, "questions": "allowed"})),
            &four("unknown", "allowed"),
        ),
    ] {
        let mut hello = offering(&place, json!(["unread", "questions"]));
        if let Some(said) = &said {
            hello["access"] = said.clone();
        }
        place.add(&counts(&place, &hello, BOTH), true);
        let row = place.row();
        assert_eq!(
            (&row["state"], &row["access"]),
            (&json!("ready"), access),
            "{said:?}"
        );
        let count = place.count(None);
        assert_eq!(
            (&count["access"], &count["unread"]),
            (&json!("unknown"), &json!(2)),
            "{said:?}"
        );
        assert_eq!(place.questions()["waiting"], json!(1), "{said:?}");
    }
}

#[test]
fn a_module_that_is_not_ready_wants_no_plan() {
    let place = Place::new("access-away");
    let mut hello = offering(&place, json!(["unread", "questions"]));
    hello["access"] = json!({"unread": "plan_required", "questions": "allowed"});
    let none = four("unknown", "unknown");
    let good = counts(&place, &hello, BOTH);
    place.add(&good, true);
    assert_eq!(place.row()["access"], four("plan_required", "allowed"));
    let mut old = hello.clone();
    old["contract"] = json!("mesh.module/0");
    let mut needs = hello.clone();
    needs["needs"] = json!(["mesh-other/1"]);
    for (what, main, enabled) in [
        ("switched off", good.clone(), false),
        ("no answer", "import sys\nsys.exit(1)".to_owned(), true),
        // Only behind its hello the number 6 means something.
        (
            "its hello ends with 6",
            "import sys\nprint('{\"access\": \"plan_required\"}')\nsys.exit(6)".to_owned(),
            true,
        ),
        ("too old", counts(&place, &old, BOTH), true),
        ("needs another one", counts(&place, &needs, BOTH), true),
    ] {
        place.add(&main, enabled);
        let (row, count) = (place.row(), place.count(None));
        assert_ne!(row["state"], "ready", "{what}");
        assert_eq!(row["access"], none, "{what}");
        assert_eq!(
            (&count["access"], &count["unread"]),
            (&json!("unknown"), &Value::Null),
            "{what}"
        );
        assert_ne!(count["why"], "plan-required", "{what}");
    }
    // Another program lies there now.
    place.add(&good, true);
    private(&place.program(), b"another one");
    assert_eq!(
        (&place.row()["access"], &place.count(None)["access"]),
        (&none, &json!("unknown"))
    );
}

#[test]
fn a_plan_that_is_wanted_when_it_is_asked_is_said_with_its_line_alone() {
    let place = Place::new("access-six");
    let plan = "{\"access\": \"plan_required\"}";
    for said in ["allowed", "another word"] {
        let mut hello = offering(&place, json!(["unread", "questions"]));
        hello["access"] = json!({"unread": said, "questions": said});
        let before = json!(if said == "allowed" {
            "allowed"
        } else {
            "unknown"
        });
        let (wants, silent) = (json!("plan-required"), json!("no-answer"));
        for (what, answer, why, access) in [
            (
                "its line",
                format!("print('{plan}')\nsys.exit(6)"),
                &wants,
                &json!("plan_required"),
            ),
            ("no line", "sys.exit(6)".to_owned(), &silent, &before),
            (
                "a number",
                "print('{\"unread\": 3}')\nsys.exit(6)".to_owned(),
                &silent,
                &before,
            ),
            (
                "a word more",
                "print('{\"access\": \"plan_required\", \"plan\": \"x\"}')\nsys.exit(6)".to_owned(),
                &silent,
                &before,
            ),
            (
                "a line more",
                format!("print('{plan}\\n')\nsys.exit(6)"),
                &silent,
                &before,
            ),
            (
                "another exit",
                format!("print('{plan}')\nsys.exit(7)"),
                &silent,
                &before,
            ),
            (
                "no exit",
                format!("print('{plan}')"),
                &json!("not-understood"),
                &before,
            ),
        ] {
            place.add(&counts(&place, &hello, &answer), true);
            for answer in [place.count(None), place.questions()] {
                assert_eq!(
                    (&answer["state"], &answer["why"], &answer["access"]),
                    (&json!("ready"), why, access),
                    "{said}, {what}"
                );
                assert!(
                    ["unread", "waiting", "elapsed_ms"]
                        .iter()
                        .all(|field| answer.get(field).is_none_or(Value::is_null)),
                    "{answer}"
                );
            }
            // Nothing of it is kept: the next hello says it again.
            assert_eq!(place.row()["access"]["unread"], before, "{said}, {what}");
        }
    }
}

/// Three numbers in one line, as a module says them.
const THREE: &str = "print('{\"waiting\": 1, \"unhandled\": 2, \"newer\": 3}')";

impl Place {
    fn summary(&self, word: &str) -> Value {
        let said = summed(&self.ground, &self.home(), summary_of(word).unwrap(), NAME);
        serde_json::to_value(said.unwrap()).unwrap()
    }

    fn questions(&self) -> Value {
        self.summary("questions")
    }
}

/// The answer without its three numbers, and why.
fn unknown(state: &str, why: &str) -> Value {
    json!({"schema": "kovan.modules.questions/1", "module": NAME, "state": state, "why": why, "access": "unknown",
        "elapsed_ms": null, "waiting": null, "unhandled": null, "newer": null})
}

#[test]
fn three_numbers_and_nothing_else_come_from_a_module_that_offers_its_questions() {
    let place = Place::new("questions");
    // In the list they always stand in one order.
    let hello = offering(&place, json!(["questions", "a-word-of-later", "unread"]));
    place.add(&counts(&place, &hello, THREE), true);
    assert_eq!(place.row()["counts"], json!(["unread", "questions"]));
    assert_eq!(place.started(), [json!(["hello"])]);
    let mut said = place.questions();
    assert!(said["elapsed_ms"].is_u64(), "{said}");
    said["elapsed_ms"] = Value::Null;
    let mut three = unknown("ready", "");
    three["why"] = Value::Null;
    for (field, number) in [("waiting", 1), ("unhandled", 2), ("newer", 3)] {
        three[field] = json!(number);
    }
    assert_eq!(said, three);
    // It is asked for the numbers alone, and once.
    assert_eq!(
        place.started(),
        [json!(["hello"]), json!(["trial", "questions", "--json"])]
    );
}

#[test]
fn the_time_of_the_questions_holds_the_hello_too() {
    let place = Place::new("elapsed");
    let hello = offering(&place, json!(["questions"]));
    let main = counts(&place, &hello, THREE).replacen(
        "import json, sys, time\n",
        "import json, sys, time\nif sys.argv[1:] == ['hello']:\n    time.sleep(0.4)\n",
        1,
    );
    place.add(&main, true);
    let begun = Instant::now();
    let said = place.questions();
    let all = u64::try_from(begun.elapsed().as_millis()).unwrap();
    let elapsed = said["elapsed_ms"].as_u64().unwrap();
    assert!((400..=all).contains(&elapsed), "{elapsed} of {all}");
}

#[test]
fn questions_that_are_not_known_are_never_none() {
    let place = Place::new("no-three");
    let hello = offering(&place, json!(["questions"]));
    let three = |waiting: &str, unhandled: &str, newer: &str| {
        format!(
            "print('{{\"newer\": {newer}, \"waiting\": {waiting}, \"unhandled\": {unhandled}}}')"
        )
    };
    for (what, answer, numbers) in [
        ("none", three("0", "0", "0"), [0, 0, 0]),
        (
            "the most",
            three("999999", "999999", "999999"),
            [999_999; 3],
        ),
    ] {
        place.add(&counts(&place, &hello, &answer), true);
        let said = place.questions();
        assert_eq!(said["why"], Value::Null, "{what}");
        assert_eq!(
            [&said["waiting"], &said["unhandled"], &said["newer"]],
            numbers.map(|number| json!(number)).each_ref(),
            "{what}"
        );
    }
    let half = "not-understood";
    for (what, answer, why) in [
        ("too many wait", three("1000000", "0", "0"), half),
        ("too many ended", three("0", "1000000", "0"), half),
        ("too many newer", three("0", "0", "1000000"), half),
        ("below none", three("0", "0", "-1"), half),
        ("a part", three("0", "1.5", "0"), half),
        ("a text", three("\"1\"", "0", "0"), half),
        ("null", three("0", "0", "null"), half),
        (
            "two of three",
            "print('{\"waiting\": 1, \"unhandled\": 2}')".to_owned(),
            half,
        ),
        (
            "a word more",
            three("0", "0", "0, \"title\": \"lunch\""),
            half,
        ),
        (
            "another word for one",
            "print('{\"waiting\": 1, \"unhandled\": 2, \"later\": 3}')".to_owned(),
            half,
        ),
        ("twice", three("0", "0", "0, \"newer\": 1"), half),
        ("a line more", format!("{THREE}\nprint()"), half),
        ("no end", THREE.replace("}')", "}', end='')"), half),
        ("nothing", "pass".to_owned(), half),
        ("another exit", format!("{THREE}\nsys.exit(3)"), "no-answer"),
        (
            "too late",
            format!("{THREE}\nsys.stdout.flush()\ntime.sleep(30)"),
            "no-answer",
        ),
    ] {
        place.add(&counts(&place, &hello, &answer), true);
        assert_eq!(place.questions(), unknown("ready", why), "{what}");
    }
}

#[test]
fn a_module_is_asked_only_for_what_it_offers_itself() {
    let place = Place::new("each-word");
    // One that counts messages alone, one of before both words, and one that knows only its questions.
    for list in [json!(["unread"]), json!([])] {
        place.add(
            &counts(&place, &offering(&place, list.clone()), THREE),
            true,
        );
        assert_eq!(place.row()["counts"], list);
        place.started();
        assert_eq!(place.questions(), unknown("ready", "no-questions"));
        assert_eq!(place.started(), [json!(["hello"])]);
    }
    let own = offering(&place, json!(["questions"]));
    place.add(&counts(&place, &own, THREE), true);
    assert_eq!(place.row()["counts"], json!(["questions"]));
    place.started();
    assert_eq!(place.count(None)["why"], "no-count");
    assert_eq!(place.started(), [json!(["hello"])]);
    // Switched off, it is not started; and another program than the one in the list is not either.
    place.add(&counts(&place, &own, THREE), false);
    assert_eq!(place.questions(), unknown("disabled", "disabled"));
    assert_eq!(place.started(), Vec::<Value>::new());
    place.add(&counts(&place, &own, THREE), true);
    private(&place.program(), &module("print('another one')"));
    assert_eq!(place.questions(), unknown("missing", "changed"));
    // It says who it is, and writes over itself.
    let main = format!(
        "import sys\n{}\nopen(sys.argv[0], 'ab').write(b' ')",
        place.says(&own)
    );
    place.add(&main, true);
    assert_eq!(place.questions(), unknown("missing", "changed"));
    place.list(r#"{"version":1,"modules":{}}"#);
    let questions = summary_of("questions").unwrap();
    let none = summed(&place.ground, &place.home(), questions, NAME).unwrap_err();
    assert_eq!(none.kind(), io::ErrorKind::NotFound);
}

/// What each word asks for, by the contract with the modules and the window.
const TURNS: &[&str] = &[
    "assign",
    "submit",
    "attach_evidence",
    "review",
    "resubmit",
    "close",
];
const RECENT: &[&str] = &["decisions", "posts_24h", "replies_24h"];

/// A module that says `numbers` for `fields`, the last one first: the order of an answer means nothing.
fn saying(fields: &[&str], numbers: &[Value]) -> String {
    let said: Vec<String> = fields
        .iter()
        .zip(numbers)
        .rev()
        .map(|(field, number)| format!("\"{field}\": {number}"))
        .collect();
    format!("print('{{{}}}')", said.join(", "))
}

/// The answer to `word` with these numbers, or with none of them and why.
fn answer(word: &str, fields: &[&str], known: Result<&[Value], (&str, &str)>) -> Value {
    let (state, why) = known
        .err()
        .map_or(("ready", Value::Null), |(state, why)| (state, json!(why)));
    let mut said = json!({"schema": format!("kovan.modules.{word}/1"), "module": NAME, "state": state, "why": why, "access": "unknown",
        "elapsed_ms": null});
    for (n, field) in fields.iter().enumerate() {
        said[field] = known.map_or(Value::Null, |numbers| numbers[n].clone());
    }
    said
}

#[test]
fn the_next_steps_and_the_last_day_come_on_the_way_of_the_questions() {
    for (word, fields) in [("turns", TURNS), ("recent", RECENT)] {
        let place = Place::new(word);
        let hello = offering(&place, json!([word]));
        let mixed: Vec<Value> = (1..=fields.len()).map(|n| json!(n)).collect();
        for numbers in [
            mixed.clone(),
            vec![json!(0); fields.len()],
            vec![json!(999_999); fields.len()],
        ] {
            place.add(&counts(&place, &hello, &saying(fields, &numbers)), true);
            assert_eq!(place.row()["counts"], json!([word]));
            place.started();
            let mut said = place.summary(word);
            assert!(said["elapsed_ms"].is_u64(), "{said}");
            said["elapsed_ms"] = Value::Null;
            assert_eq!(said, answer(word, fields, Ok(&numbers)));
            assert_eq!(
                place.started(),
                [json!(["hello"]), json!(["trial", word, "--json"])]
            );
        }
        // Each number has to be there and to be one. Half an answer is none.
        let not_understood = answer(word, fields, Err(("ready", "not-understood")));
        for n in 0..fields.len() {
            for wrong in [json!(1_000_000), json!(-1), json!(null), json!("1")] {
                let mut numbers = mixed.clone();
                numbers[n] = wrong;
                place.add(&counts(&place, &hello, &saying(fields, &numbers)), true);
                assert_eq!(place.summary(word), not_understood, "{numbers:?}");
            }
            let (mut fewer, mut numbers) = (fields.to_vec(), mixed.clone());
            fewer.remove(n);
            numbers.remove(n);
            place.add(&counts(&place, &hello, &saying(&fewer, &numbers)), true);
            assert_eq!(place.summary(word), not_understood, "{fewer:?}");
        }
        let more = [fields, &["title"]].concat();
        let one_more = [&mixed[..], &[json!(1)]].concat();
        place.add(&counts(&place, &hello, &saying(&more, &one_more)), true);
        assert_eq!(place.summary(word), not_understood);
        place.add(&counts(&place, &hello, THREE), true);
        assert_eq!(place.summary(word), not_understood);
        let ends = format!("{}\nsys.exit(3)", saying(fields, &mixed));
        place.add(&counts(&place, &hello, &ends), true);
        let no_answer = answer(word, fields, Err(("ready", "no-answer")));
        assert_eq!(place.summary(word), no_answer);
    }
}

#[test]
fn each_word_is_offered_by_itself_and_all_stand_in_one_order() {
    let place = Place::new("four-words");
    let all = json!(["unread", "questions", "turns", "recent"]);
    let hello = offering(
        &place,
        json!(["recent", "a-word-of-later", "turns", "unread", "questions"]),
    );
    place.add(&counts(&place, &hello, THREE), true);
    assert_eq!(place.row()["counts"], all);
    // A module that offers one of them is not asked for another, and says so with that one's own word.
    for own in ["unread", "questions", "turns", "recent"] {
        place.add(
            &counts(&place, &offering(&place, json!([own])), THREE),
            true,
        );
        for (word, fields) in [
            ("questions", &["waiting", "unhandled", "newer"][..]),
            ("turns", TURNS),
            ("recent", RECENT),
        ] {
            if word != own {
                place.started();
                let none = format!("no-{word}");
                let unknown = answer(word, fields, Err(("ready", &none)));
                assert_eq!(place.summary(word), unknown, "{own}");
                assert_eq!(place.started(), [json!(["hello"])], "{own} {word}");
            }
        }
    }
}
