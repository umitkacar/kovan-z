//! One message catalog for the user-visible text, in English and Turkish (#175).
//! A call site names a key and never branches on the language.

/// Match both spellings of dotted capital I without stripping unrelated accents.
pub(crate) fn search_text(text: &str) -> String {
    text.to_lowercase().replace("i\u{307}", "i")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Lang {
    #[default]
    En,
    Tr,
}

impl Lang {
    /// Only these literal tokens may be interpolated into tmux commands.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Tr => "tr",
        }
    }

    /// A running process keeps one language. Only an explicit system choice uses locale.
    pub(crate) fn from_env() -> Self {
        crate::mux::settings::language::current()
    }

    pub(crate) fn select(choice: &str, locale: [&str; 3]) -> Self {
        match choice {
            "tr" => return Lang::Tr,
            "system" => {}
            _ => return Lang::En,
        }
        let first = locale.into_iter().find(|value| !value.is_empty());
        // `tr`, `tr_TR.UTF-8` and `tr-TR`, but not another language such as `trv_TW`.
        match first.and_then(|value| value.strip_prefix("tr")) {
            Some(rest) if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) => Lang::Tr,
            _ => Lang::En,
        }
    }
}

macro_rules! catalog {
    ($($key:ident => $en:literal, $tr:literal;)+) => {
        /// A catalog key. Every key carries both languages.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Msg {
            $($key,)+
        }

        impl Msg {
            #[cfg(test)]
            pub(crate) const ALL: &'static [Msg] = &[$(Msg::$key,)+];

            pub(crate) fn text(self, lang: Lang) -> &'static str {
                let (en, tr) = match self {
                    $(Msg::$key => ($en, $tr),)+
                };
                match lang {
                    Lang::En => en,
                    Lang::Tr => tr,
                }
            }
        }
    };
}

catalog! {
    ModuleUsage => "Use kovan modules add PATH, or on, off or forget with a module name.", "kovan modules add YOL veya modül adıyla on, off ya da forget kullanın.";
    ModuleAbsolute => "The archive path must be absolute.", "Arşiv yolu tam olmalıdır.";
    ModuleTerminal => "Change the module list from a terminal.", "Modül listesini terminalden değiştirin.";
    ModuleAgent => "A person must change the module list directly.", "Modül listesini doğrudan bir kişi değiştirmelidir.";
    ModuleOpen => "Cannot read the private archive. Check its path and permissions.", "Özel arşiv okunamadı. Yolu ve izinleri denetleyin.";
    ModuleConflict => "This name already points elsewhere. Switch it off and forget it first.", "Bu ad başka bir yolu gösteriyor. Önce kapatın ve listeden çıkarın.";
    ModuleInvalid => "Check the private archive, its name and its active folder.", "Özel arşivi, adını ve active klasörünü denetleyin.";
    ModuleNested => "Each module needs its own separate folder.", "Her modülün kendine ait ayrı bir klasörü olmalı.";
    ModuleUnknown => "No such module in your list.", "Listenizde böyle bir modül yok.";
    ModuleStillOn => "Switch this module off before forgetting it.", "Listeden çıkarmadan önce modülü kapatın.";
    ModuleVersion => "Reported version", "Bildirilen sürüm";
    ModuleUnknownVersion => "not stated", "belirtilmemiş";
    ModulePreviousVersion => "previous version not recorded", "önceki sürüm kayıtlı değil";
    ModuleBefore => "Previous entry", "Önceki kayıt";
    ModuleChanged => "This is a different program from the one in your list.", "Bu program listenizdeki programdan farklı.";
    ModuleReplace => "Use add to review the new archive before enabling it.", "Açmadan önce add ile yeni arşivi inceleyin.";
    ModuleAdd => "Add this program to your list, switched off?", "Bu program kapalı olarak listeye eklensin mi?";
    ModuleEnable => "KOVAN will run this program with your rights whenever it checks your modules. Enable it?", "KOVAN modüllerinizi her denetlediğinde bu programı sizin yetkilerinizle çalıştıracak. Açılsın mı?";
    ModuleForget => "Forget this entry? The program and its data will stay.", "Bu kayıt listeden çıkarılsın mı? Program ve verileri kalacak.";
    ModuleConfirm => "Type yes to confirm. Enter cancels.", "Onaylamak için evet yazın. Enter iptal eder.";
    ModuleCancel => "Cancelled. Nothing was written.", "İptal edildi. Hiçbir şey yazılmadı.";
    ModuleLimit => "The module list would exceed its limit.", "Modül listesi sınırı aşacak.";
    ModuleNoChange => "No change needed.", "Değişiklik gerekmiyor.";
    ModuleIsOff => "Off in your list.", "Listenizde kapalı.";
    ModuleIsOn => "On in your list.", "Listenizde açık.";
    ModuleForgotten => "Entry forgotten. The program and its data remain.", "Kayıt listeden çıkarıldı. Program ve verileri duruyor.";
    ModuleConfig => "Check the owner and permissions of", "Sahibini ve izinlerini denetleyin";
    ModuleReread => "The module list could not be confirmed on disk. Check it before trying again.", "Modül listesi diskte doğrulanamadı. Tekrar denemeden önce listeyi denetleyin.";
    LanguageHelp => "Use kovan language [en|tr|system] or kovan language --json", "kovan language [en|tr|system] veya kovan language --json kullanın";
    LanguageDefault => "English by default", "Varsayılan dil İngilizce";
    LanguageFirst => "The environment variable takes precedence over your saved choice.", "Ortam değişkeni kayıtlı seçiminizden önce gelir.";
    LanguageChoice => "Saved choice", "Kayıtlı seçim";
    LanguageSource => "Effective language", "Geçerli dil";
    LanguageFault => "Could not read your language choice", "Dil seçiminiz okunamadı";
    LanguageLater => "It counts for what you open from now on. A session that runs keeps its language until kovan start NAME.", "Seçiminiz bundan sonra açtıklarınız için geçerlidir. Çalışan oturum dilini kovan start NAME komutuna kadar korur.";
    LanguageKept => "Kept your existing language choice.", "Kayıtlı dil seçiminiz korundu.";
    LanguageUnknown => "Expected en, tr or system.", "en, tr veya system bekleniyor.";
    LanguageTooLarge => "The language file exceeds seven bytes.", "Dil dosyası yedi bayttan büyük.";
    // Full status words. The two Turkish words for an open question need 13 cells.
    Working => "WORKING", "ÇALIŞIYOR";
    Idle => "STANDBY", "HAZIR";
    // It rests, and a line stands in its box that nobody has sent.
    Draft => "STANDBY ✎", "HAZIR ✎";
    Background => "BACKGROUND", "ARKA PLAN";
    Blocked => "NEEDS YOU", "SİZİ BEKLİYOR";
    Waiting => "WAITING", "ASKIDA";
    Done => "DONE", "BİTTİ";
    // #11: a session that missed the scan budget shows its last good read.
    Stale => "STALE", "ESKİ";
    Down => "DOWN", "KAPALI";
    Error => "ERROR", "HATA";
    // It has ended a turn, and nobody has looked since.
    Unread => "NEW RESULT", "YENİ SONUÇ";
    UnreadDraft => "NEW RESULT ✎", "YENİ SONUÇ ✎";
    // It rests behind a turn that ended at an error. `Error` is another thing: a session that cannot be read.
    TurnFailed => "TURN FAILED", "HATADA DURDU";
    Unknown => "UNKNOWN", "BELİRSİZ";
    Offline => "OFFLINE", "ÇEVRİMDIŞI";
    // On the way out of an own view, while a long paste is still coming in.
    PasteMayCome => "Type {} to leave: a paste may still be on its way.", "Çıkmak için {} yazın: bir yapıştırma hâlâ yolda olabilir.";
    StillSending => "Your terminal is still sending. KOVAN throws it away and ends when it is over.", "Terminaliniz hâlâ gönderiyor. KOVAN gelenleri atıyor ve bitince kapanacak.";
    // The last row of an own view that looks back. The number of lines goes in place of the braces.
    LookingBack => "{} lines back · Shift+Page Down: forward · any key: now", "{} satır geride · Shift+Page Down: ileri · başka bir tuş: şimdi";
    Shell => "SHELL", "TERM";
    Following => "FOLLOWING", "İZLİYOR";
    Partial => "PARTIAL", "KISMİ";
    Approval => "APPROVAL", "ONAY BEKLİYOR";
    // Status words for the 7-cell column below 29 columns.
    WorkingShort => "WORKING", "AKTİF";
    BackgroundShort => "BG", "ARKA";
    BlockedShort => "NEEDS", "SİZDE";
    ApprovalShort => "APPR", "ONAY";
    IdleShort => "STANDBY", "HAZIR";
    DraftShort => "DRAFT", "TASLAK";
    BlockedTiny => "YOU", "SİZ";
    ApprovalTiny => "APP", "ONY";
    IdleTiny => "STB", "HZR";
    DraftTiny => "DRF", "TSL";
    WaitingShort => "WAIT", "ASKIDA";
    WaitingTiny => "WAI", "ASK";
    UnreadShort => "NEW", "YENİ";
    UnreadTiny => "NEW", "YNİ";
    UnreadDraftShort => "NEW ✎", "YENİ ✎";
    TurnFailedShort => "FAILED", "HATA";
    TurnFailedTiny => "ERR", "HTA";
    UnknownShort => "UNKNOWN", "MEÇHUL";
    OfflineShort => "OFFLINE", "KOPUK";
    // Machine rows and sections.
    Unassigned => "UNASSIGNED", "ATANMAMIŞ";
    External => "External", "Harici";
    Host => "Host", "Ana";
    ReadOnly => " RO", " SO";
    MachineOff => "OFF", "YOK";
    // Header, groups and badges.
    Panes => "panes", "panel";
    PaneOne => "pane", "panel";
    LocalGroup => "Local", "Yerel";
    Job => "JOB", "İŞ";
    Jobs => "JOBS", "İŞ";
    // Bottom line.
    NavFull => " Enter Open F9 Menu F10 Type / Find ? Keys q Quit",
        " Enter Aç F9 Menü F10 Yaz / Ara ? Tuşlar q Çık";
    NavKeys => " Enter Open F9/F10 ? Keys q Quit", " Enter Aç F9/F10 ? Tuşlar q Çık";
    NavFind => " ↵ Open / Find ? q Quit", " ↵ Aç / Ara ? q Çık";
    NavQuit => " ↵ Open q Quit", " ↵ Aç q Çık";
    NavOpen => " ↵ Open", " ↵ Aç";
    NavDesk => " Enter w Window/pane F9/F10 ? Keys", " Enter w Pencere/panel F9/F10 ? Tuşlar";
    NavDeskShort => " w Window/pane ? Keys", " w Pencere/panel ?";
    RailHelpWindow => "w\tWindow / pane", "w\tPencere / panel";
    AskHidden => "Asks something. See its terminal", "Bir şey soruyor. Terminaline bakın";
    HintLocal => " ◇ Local · unregistered", " ◇ Yerel · kayıt dışı";
    HintFeed => " ? Feed unavailable", " ? Veri akışı yok";
    HintComposer => " ? Composer unconfirmed", " ? Giriş doğrulanamadı";
    HintObserver => " Read only · F9 Menu · / Find", " Salt okunur · F9 Menü · / Ara";
    HintMonitor => " / Find ? Keys q Exit Read only", " / Ara ? Tuşlar q Çık Salt okunur";
    HintNeeds => " Needs you   Esc All", " Sizi bekleyenler   Esc Hepsi";
    EscClear => "  Esc clear", "  Esc sil";
    PickerNew => " New", " Yeni";
    // The keys of the rail, behind `?`: a key and what it does, one pair in a line.
    RailHelp => "KEYS   ? closes\n↑↓ jk\tSelect\nEnter\tOpen, type there\nF9 F10\tList / terminal\n/\tSearch\nEsc\tClear, show all\nn\tNeeds you\nr\tRefresh now\n?\tThese keys\nq\tClose the desk",
        "TUŞLAR   ? kapatır\n↑↓ jk\tSeç\nEnter\tAç, orada yaz\nF9 F10\tListe / terminal\n/\tAra\nEsc\tTemizle, hepsi\nn\tSizi bekleyen\nr\tŞimdi yenile\n?\tBu tuşlar\nq\tMasayı kapat";
    RailHelpRead => "KEYS   ? closes\n↑↓ jk\tSelect\n/\tSearch\nEsc\tClear, show all\nn\tNeeds you\nr\tRefresh now\n?\tThese keys\nq\tClose the desk",
        "TUŞLAR   ? kapatır\n↑↓ jk\tSeç\n/\tAra\nEsc\tTemizle, hepsi\nn\tSizi bekleyen\nr\tŞimdi yenile\n?\tBu tuşlar\nq\tMasayı kapat";
    RailHelpAgent => "N\tNew agent beside it", "N\tYanına yeni ajan";
    RailHelpMachines => "1–9\tJump to a machine\nc C a\tFold / all / open", "1–9\tMakineye atla\nc C a\tKatla / hepsi / aç";
    // What was typed after `kovan` and is no command.
    NoCommand => "`{}` is no command of KOVAN", "`{}` bir KOVAN komutu değil";
    WrongWords => "`{}` is written like this:", "`{}` şöyle yazılır:";
    DidYouMean => "Did you mean `kovan {}`?", "`kovan {}` mı demek istediniz?";
    AllCommands => "All commands: kovan --help", "Bütün komutlar: kovan --help";
    PickerKeys => " ↵ Start  Esc Cancel", " ↵ Başlat  Esc İptal";
    // Roster summary and empty states.
    InboxWorking => "working", "ÇALIŞIYOR";
    InboxUnknown => "unknown", "BELİRSİZ";
    ActivePane => "active pane", "etkin panel";
    SumWorking => "working", "aktif";
    SumIdle => "standby", "hazır";
    SumHelp => "need help", "bekleyen";
    JobsLine => " JOB  Background tasks:", " İŞ  Arka plan görevleri:";
    Loading => " Loading terminals…", " Paneller yükleniyor…";
    Unavailable => " Unavailable", " Erişilemiyor";
    ExpandAll => " a Expand all machines", " a Tüm makineleri aç";
    NoTerminals => " No terminals", " Terminal yok";
    NoMatches => " No matches", " Eşleşme yok";
    // The local sidebar. Keep the shortcut column separate from the actions.
    Windows => " windows", " pencereler";
    WindowsShort => " windows", " pencere";
    Agents => " agents", " ajanlar";
    Attention => " needs you", " sizi bekliyor";
    Pick => "▌pick  ", "▌seçim ";
    Focus => "▸focus", "▸odak";
    CaughtUp => " All caught up", " Bekleyen yok";
    EmptyList => " No panes", " Panel yok";
    EmptySidebar => " No terminal open. Ctrl-b c opens one.", " Açık terminal yok. Ctrl-b c yenisini açar.";
    NewTerminal => "Ctrl-b c  New terminal", "Ctrl-b c  Yeni terminal";
    SidebarFind => " Enter focus   Esc clear", " Enter aç   Esc temizle";
    SidebarKeys => " / Find   ? Keys", " / Ara   ? Tuşlar";
    SidebarFull => " ⬢ KOVAN   / Find  ? Keys", " ⬢ KOVAN  / Ara  ? Tuşlar";
    SidebarUnsaved => " Not saved   ? Keys", " Kaydedilmiyor  ? Tuşlar";
    SidebarZoom => " Zoom Ctrl+ Ctrl- Ctrl+0", " Boyut Ctrl+ Ctrl- Ctrl+0";
    KeysTitle => "KEYS   ? close", "TUŞLAR  ? kapat";
    SelectPane => "Select pane", "Panel seç";
    FocusPane => "Focus pane", "Panele geç";
    ChoosePane => "Choose a pane with Enter", "Enter ile panel seçin";
    Search => "Search", "Ara";
    ClearFilter => "Clear filter", "Filtreyi temizle";
    ShowWaiting => "Needs you", "Sizi bekleyenler";
    NextAlert => "Alert / new", "Uyarı / yeni";
    PageMove => "Move by page", "Sayfa değiştir";
    FirstLast => "First / last", "İlk / son";
    RefreshNow => "Refresh now", "Şimdi yenile";
    Click => " Click", " Tıkla";
    Scroll => " Scroll", " Kaydır";
    Cursor => "Cursor", "İmleç";
    FocusedPane => "Active pane", "Etkin panel";
    PreviousPane => "Previous pane", "Önceki panel";
    ZoomReset => "Zoom / reset", "Boyut / sıfırla";
    QuitSidebar => "Quit sidebar", "Listeyi kapat";
    SidebarClosed => "Sidebar closed. Run kovan open to bring it back", "Kenar çubuğu kapandı. Geri getirmek için: kovan open";
    // The board's stored lane names and JSON values stay in English.
    TaskBoard => "TASK BOARD", "GÖREV PANOSU";
    TodoLane => "TODO", "YAPILACAK";
    DoingLane => "DOING", "YAPILIYOR";
    ReviewLane => "REVIEW", "İNCELEME";
    // kovan review: the screen. The keys stand in columns, the last one comes from the way it was opened.
    ReviewStaged => "Staged", "Hazırlanmış değişiklikler";
    ReviewUnstaged => "Unstaged", "Hazırlanmamış değişiklikler";
    ReviewRaw => " · Warning: Git filters disabled, raw content may differ", " · Uyarı: Git süzgeçleri kapalı, ham içerik farklı olabilir";
    ReviewNothing => "No changes.", "Değişiklik yok.";
    ReviewNothingElse => "No changes in files that Git knows.", "Git'in tanıdığı dosyalarda değişiklik yok.";
    ReviewNew => "New files, not in Git yet: {}", "Git'e henüz eklenmemiş yeni dosyalar: {}";
    ReviewNewMore => "and {} more", "ve {} tane daha";
    ReviewNewUnknown => "New files could not be listed. git status names them.", "Yeni dosyalar listelenemedi. git status onları gösterir.";
    ReviewPulls => "Open pull requests · {} shown · {}", "Açık birleştirme istekleri · {} tanesi listede · {}";
    ReviewNoPulls => "No open pull requests.", "Açık birleştirme isteği yok.";
    ReviewHere => "current repository", "bu depo";
    ReviewNobody => "unknown", "bilinmiyor";
    PullDraft => "DRAFT", "TASLAK";
    PullOpen => "OPEN", "AÇIK";
    PullClosed => "CLOSED", "KAPALI";
    PullMerged => "MERGED", "BİRLEŞTİ";
    ReviewKeys => "j/k, arrows    scroll\nPgUp/PgDn      page\nh/l, ←/→       pan\nn/p            next/previous file\ng/G            first/last line\n?              toggle keys", "j/k, oklar     kaydır\nPgUp/PgDn      sayfa sayfa\nh/l, ←/→       yana kaydır\nn/p            sonraki/önceki dosya\ng/G            ilk/son satır\n?              tuşları göster ya da gizle";
    ReviewQuitKey => "q, Esc         quit", "q, Esc         çık";
    ReviewGoOnKey => "q, Esc         go on to the question; Ctrl-C stops", "q, Esc         soruya geç; Ctrl-C vazgeçer";
    ReviewBar => " j/k Scroll   h/l Pan   n/p File   ? Keys   q Quit", " j/k Kaydır   h/l Yana   n/p Dosya   ? Tuşlar   q Çık";
    ReviewBarGoOn => " j/k Scroll   h/l Pan   n/p File   ? Keys   q Go on", " j/k Kaydır   h/l Yana   n/p Dosya   ? Tuşlar   q Devam";
    // kovan review --open: all that the yes is for. The names of the rows fit 12 columns.
    OpenNotYet => "NOT OPEN YET", "HENÜZ AÇILMADI";
    OpenNew => "KOVAN · A new pull request. It is not open yet.", "KOVAN · Yeni bir birleştirme isteği (pull request). Henüz açılmadı.";
    OpenRepository => "Repository", "Depo";
    OpenPrivate => "private: only the people who were let in can read it", "özel: yalnız izin verilenler okuyabilir";
    OpenInternal => "internal: everybody in the organization can read it", "kurum içi: kurumdaki herkes okuyabilir";
    OpenPublic => "public: everybody can read it", "herkese açık: herkes okuyabilir";
    OpenInto => "Into", "Hedef";
    OpenCommit => "Commit", "Commit";
    OpenCommits => "Commits", "Commit'ler";
    OpenFiles => "Files", "Dosyalar";
    OpenMore => "and {} more", "ve {} tane daha";
    OpenTogether => "Together", "Toplam";
    OpenDraft => "Draft", "Taslak";
    OpenIsDraft => "yes", "evet";
    OpenNoDraft => "no", "hayır";
    OpenTitle => "Title", "Başlık";
    OpenText => "Text", "Metin";
    OpenNoText => "(none)", "(yok)";
    OpenSeen => "You have seen {} of {} lines.", "{} satır gördünüz; toplam {} satır var.";
    OpenUnseenOne => "{} file is in it whose lines you have not seen, because GitHub does not show them: {}", "Satırlarını görmediğiniz {} dosya var, çünkü GitHub onu göstermiyor: {}";
    OpenUnseen => "{} files are in it whose lines you have not seen, because GitHub does not show them: {}", "Satırlarını görmediğiniz {} dosya var, çünkü GitHub onları göstermiyor: {}";
    OpenLimit => "GitHub names {} files at most, so there may be more in it than you have seen.", "GitHub en çok {} dosya bildirir; içinde gördüğünüzden fazlası olabilir.";
    OpenQuestion => "Open this pull request? Type {} and press Enter: ", "Bu birleştirme isteği açılsın mı? {} yazıp Enter'a basın: ";
    // Between the words that are taken for a yes.
    OpenOr => " or ", " ya da ";
    OpenNothing => "nothing was opened", "hiçbir şey açılmadı";
    OpenDone => "Open: {}  {}", "Açıldı: {}  {}";
    OpenComments => "Comments for the agent that wrote it: kovan review --pr {} --comments --wait", "İsteği yazan ajana yorumları iletmek için: kovan review --pr {} --comments --wait";
    DoneLane => "DONE", "BİTTİ";
    // The screen. "Çalışma alanı" is a workspace here, so git's own word stays beside "çalışma ağacı".
    SettingsTitle => "Settings", "Ayarlar";
    SettingsWorktrees => "Worktrees", "Çalışma ağaçları (worktree)";
    SettingsWorktreesWhat => "KOVAN may give an agent a folder and a branch of its own.", "KOVAN bir ajana kendi klasörünü ve dalını açabilir.";
    SettingsLinks => "Links to heavy folders", "Büyük klasörlere bağlantı";
    SettingsLinksWhat => "Only folders that you name, only in a tree that KOVAN has made.", "Yalnızca adını verdiğiniz klasörler, yalnızca KOVAN'ın açtığı ağaçlarda.";
    SettingsClipboard => "Clipboard", "Pano";
    SettingsClipboardWhat => "What is copied in a pane reaches the clipboard of the terminal that shows it.", "Bir panelde kopyalanan metin, onu gösteren terminalin panosuna ulaşır.";
    SettingsClipboardWhen => "Counts for servers that KOVAN begins after the change.", "Değişiklikten sonra KOVAN'ın başlattığı sunucularda geçerlidir.";
    SettingsClipboardAllowed => "Allowed.", "İzin verildi.";
    SettingsClipboardLater => "Allowed. It begins once all agents that KOVAN started on this computer have ended.", "İzin verildi. KOVAN'ın bu bilgisayarda başlattığı bütün ajanlar kapandıktan sonra geçerli olur.";
    SettingsClipboardForbidden => "Forbidden.", "Yasaklandı.";
    SettingsClipboardStill => "Forbidden. Agents that KOVAN started and that are running now can still copy until all of them have ended.", "Yasaklandı. KOVAN'ın başlattığı ve şu anda çalışan ajanlar, hepsi kapanana kadar kopyalamayı sürdürebilir.";
    SettingsClipboardStop => "To stop it now without ending an agent, type:\n  {}", "Hiçbir ajanı kapatmadan hemen durdurmak için şunu yazın:\n  {}";
    SettingsClipboardInclude => "Agents in a tmux server of your own are not included. To include them, type the two lines below there. They also change this for that server: every terminal attached to it gets what is copied in the panes it shows, without a notice, and tmux's paste key gives the newest copy, also one that a program has made.\n{}", "Kendi tmux sunucunuzdaki ajanlar buna dahil değildir. Onları dahil etmek için aşağıdaki iki satırı orada yazın. Bu satırlar o sunucuda şunu da değiştirir: sunucuya bağlı her terminal, gösterdiği panellerde kopyalananı bildirim olmadan alır; tmux'un yapıştırma tuşu en son kopyayı verir, bunu bir program yapmış olsa da.\n{}";
    SettingsNoEffect => "No effect while worktrees are forbidden.", "Çalışma ağaçları yasakken etkisi yok.";
    SettingsHow => "Once allowed: kovan launch ... --worktree, and --link FOLDER", "İzin verilince: kovan launch ... --worktree ve --link KLASÖR";
    SettingsAsk => "{}: allow it? y: yes · any other key: no", "{}: izin verilsin mi? e: evet · başka tuş: hayır";
    SettingsKeys => " ↑ ↓ Select   Enter Change   Esc Back", " ↑ ↓ Seç   Enter Değiştir   Esc Geri";
    SettingsUse => "Use", "Kullan";
    SettingsForbidden => "Forbidden", "Yasak";
    SettingsNobody => "nothing chosen yet", "henüz seçilmedi";
    SettingsPerson => "chosen by you", "sizin seçiminiz";
    SettingsByOwner => "held by the owner of this computer: {}", "bu bilgisayarın sahibi tutuyor: {}";
    SettingsByVariable => "held by the variable {}", "{} değişkeni tutuyor";
    SettingsVariableCannotAllow => "held by the variable {}: a variable can forbid and never allow", "{} değişkeni tutuyor: bir değişken yasaklayabilir, izin veremez";
    SettingsPath => "Your file: {}", "Dosyanız: {}";
    SettingsNotKnown => "This KOVAN does not know these keys and leaves them alone: {}", "Bu KOVAN şu anahtarları tanımıyor ve onlara dokunmuyor: {}";
    SettingsLimit => "These switches bind KOVAN. An agent that types git itself is not held back.", "Bu anahtarlar KOVAN'ı bağlar. git'i kendisi yazan bir ajanı durdurmaz.";
    SettingsLink => "a link stands in its place, and KOVAN does not follow one", "yerinde bir bağlantı duruyor; KOVAN bağlantı izlemez";
    SettingsNotAFile => "something else stands in its place", "yerinde başka bir şey duruyor";
    SettingsOwner => "it belongs to another account", "başka bir hesaba ait";
    SettingsOthersWrite => "others can write to it", "başkaları da yazabiliyor";
    SettingsTooLarge => "it is larger than 64 KiB", "64 KiB'tan büyük";
    SettingsNotToml => "it cannot be read as TOML", "TOML olarak okunamıyor";
    SettingsUnknownWord => "the word is neither \"use\" nor \"forbidden\"", "yazan sözcük \"use\" ya da \"forbidden\" değil";
    SettingsUnknownKey => "this KOVAN does not know the key {}, so everything is held", "bu KOVAN {} anahtarını tanımıyor; bu yüzden hepsi yasak";
    SettingsUnreadable => "it cannot be read or written: {}", "okunamıyor ya da yazılamıyor: {}";
    SettingsNoHome => "this computer names no home for your account", "bu bilgisayarda hesabınızın ev dizini kayıtlı değil";
    SettingsNoTerminal => "a switch is changed by a person at a terminal", "anahtarı bir kişi, terminal başında değiştirir";
    SettingsAgentAbove => "an agent has started this command; a switch is changed by a person", "bu komutu bir ajan başlatmış; anahtarı bir kişi değiştirir";
    SettingsChangedMeanwhile => "the file has changed since it was read; nothing was written, look again", "dosya okunduktan sonra değişmiş; hiçbir şey yazılmadı, yeniden bakın";
    SettingsNotReadBack => "it was written and does not read as chosen; run kovan settings", "yazıldı ama seçildiği gibi okunmuyor; kovan settings çalıştırın";
    SettingsNotOnDisk => "the switch has changed and counts now, but the disk has not confirmed it: {}", "anahtar değişti ve şu anda geçerli, ama disk bunu onaylamadı: {}";
    SettingsNeedsWorktrees => "no effect while worktrees are forbidden", "worktrees yasakken etkisi yok";
    SettingsBusy => "another change is under way; try again", "başka bir değişiklik sürüyor; yeniden deneyin";
    SettingsScreenTerminal => "settings --screen requires a terminal; use settings --json for a program", "settings --screen bir terminal ister; programlar için settings --json kullanın";
    SettingsUsage => "use kovan settings [--json|--screen], or kovan settings worktrees|links|clipboard use|forbidden", "kullanım: kovan settings [--json|--screen] ya da kovan settings worktrees|links|clipboard use|forbidden";
    TodoRail => "todo", "sırada";
    DoingRail => "doing", "süren";
    ReviewRail => "review", "incele";
    DoneRail => "done", "bitti";
    EmptyLane => "   Empty lane", "   Sütun boş";
    Empty => "   Empty", "   Boş";
    ChangeLanes => " Use h / l to change lanes", " h / l ile sütun değiştir";
    BoardFull => " hjkl / arrows  Move    1–4  Set lane    0  Auto    Enter  Focus    q  Quit",
        " hjkl / oklar  Gezin   1–4  Sütuna taşı   0  Otomatik   Enter  Aç   q  Çık";
    BoardMedium => " hjkl Move  1–4 Set  0 Auto  Enter Focus  q Quit",
        " hjkl Gezin  1–4 Taşı  0 Oto  Enter Aç  q Çık";
    BoardShort => " hjkl  1–4 Set  0 Auto  ↵  q", " hjkl  1–4 Taşı  0 Oto  ↵  q";
    FocusError => "Focus", "Odak";
    MoveError => "Move", "Taşıma";
    // Home, the first screen. The lists of lines are split where they are drawn.
    HomeSmall => " KOVAN · enlarge window or q", " KOVAN · büyütün ya da q";
    HomePreview => "Preview   /   read only", "Önizleme   /   salt okunur";
    HomeReadOnly => " Read only", " Salt okunur";
    HomeTerminals => "Terminals", "Terminaller";
    HomeWorkspaces => "  Workspaces", "  Çalışma alanları";
    HomeAll => "All", "Tümü";
    HomeSsh => "Connect SSH", "SSH ile bağlan";
    HomeNew => "New agent", "Yeni ajan";
    HomeNewAgent => "  New {}   ← → Choose   Enter Next   Esc Cancel", "  Yeni {}   ← → Seç   Enter İleri   Esc Vazgeç";
    HomeNewFolder => "  Folder {}▏  Enter Next  Esc Back", "  Klasör {}▏  Enter İleri  Esc Geri";
    HomeNoFolder => "  No such folder {}▏  Esc Back", "  Böyle bir klasör yok {}▏  Esc Geri";
    HomeNewTask => "  Task {}▏  Enter Preview  Esc Back", "  Görev {}▏  Enter Önizle  Esc Geri";
    HomeNoTask => "  Not with - first or ';' last: {}▏  Esc Back", "  Başta - ya da sonda ';' olmaz: {}▏  Esc Geri";
    HomeNoAgent => "No claude or codex on the PATH. w opens a shell.", "PATH üzerinde claude/codex yok. w kabuk açar.";
    HomeShell => "New shell", "Yeni kabuk";
    HomeDemo => "Local demo", "Yerel demo";
    HomeShortcuts => "  ?  Shortcuts", "  ?  Kısayollar";
    HomeOpenButton => " [ Open ] ", " [  Aç  ] ";
    HomeKeys => "KEYS\n0–9     Filter by workspace\n↑ ↓     Select a terminal\nEnter   Open workspace\np       Read-only preview\nN       New agent\nn       Needs you\n/       Search\ns       Connect via SSH\n+ - =   Text size / reset (GNOME X11)\nw       Start or resume a shell\nd       Local demo\n,       Settings\nEsc     Back\nq       Quit",
        "TUŞLAR\n0–9     Çalışma alanına göre süz\n↑ ↓     Terminal seç\nEnter   Çalışma alanını aç\np       Salt okunur önizleme\nN       Yeni ajan\nn       Sizi bekleyenler\n/       Ara\ns       SSH ile bağlan\n+ - =   Yazı boyutu / sıfırla (GNOME X11)\nw       Kabuk başlat ya da sürdür\nd       Yerel demo\n,       Ayarlar\nEsc     Geri\nq       Çık";
    HomeFailed => "Could not read sessions.\nCheck the socket and tmux core.\nr   Retry\nq   Quit",
        "Oturumlar okunamadı.\nSoketi ve tmux çekirdeğini denetleyin.\nr   Yeniden dene\nq   Çık";
    HomeStart => "Choose agent", "Ajan seç";
    HomeShift => "Shift+N chooses an agent.", "Ajan seçmek için Shift+N.";
    HomeStartOne => "Choose agent: {}", "Ajan seç: {}";
    HomeStartNone => "No claude or codex on the PATH", "PATH üzerinde claude/codex yok";
    HomeEmpty => "No local sessions yet.\nN   {}\nw   Open a shell\ns   Connect to an SSH host\nd   Try three offline examples",
        "Henüz yerel oturum yok.\nN   {}\nw   Kabuk aç\ns   SSH ile bir bilgisayara bağlan\nd   Üç çevrimdışı örneği dene";
    HomeNoMatch => "No matching panes.\nEsc   Clear filters\n0     All workspaces\nr     Refresh",
        "Eşleşen panel yok.\nEsc   Filtreleri temizle\n0     Tüm çalışma alanları\nr     Yenile";
    HomePaneGone => "Pane unavailable", "Panele erişilemiyor";
    HomePane => "PANE", "PANEL";
    HomeWorkspacePane => "WORKSPACE / PANE", "ÇALIŞMA ALANI / PANEL";
    HomeWorkspace => "WORKSPACE", "ÇALIŞMA ALANI";
    HomeProcess => "PROCESS", "PROGRAM";
    HomeState => "STATE", "DURUM";
    HomeOpen => "Open", "Aç";
    HomeMonitor => "Monitor", "İzle";
    HomeSshLine => "  SSH  {}▏   Enter connect · Esc cancel", "  SSH  {}▏   Enter bağlan · Esc vazgeç";
    HomePreviewKeys => " Enter {}   Esc Back", " Enter {}   Esc Geri";
    HomeEnterApply => "Enter Apply    ", "Enter Uygula    ";
    HomeEnterOpen => "Enter Open    ", "Enter Aç    ";
    HomeSearch => "  / {}   {}Esc clear", "  / {}   {}Esc temizle";
    HomeEmptyKeys => "  r Refresh   ? Keys   q Quit", "  r Yenile   ? Tuşlar   q Çık";
    HomeShortKeys => " Enter {}  / Find  ? Keys  q Quit", " Enter {}  / Ara  ? Tuşlar  q Çık";
    HomeFullKeys => " Enter {}  p Preview  / Find  ? Keys  q Quit", " Enter {}  p Önizle  / Ara  ? Tuşlar  q Çık";
    HomeUnread => "A workspace could not be read. r retries.", "Bir çalışma alanı okunamadı. r yeniden dener.";
    HomeStill => "This server does not answer now. r retries.", "Bu sunucu şu an yanıt vermiyor. r yeniden dener.";
    // It has to fit beside the list of workspaces in 80 columns.
    HomeAnyway => "Server does not answer. Enter: try anyway   r: read again", "Sunucu yanıt vermiyor. Enter: yine de dene   r: yenile";
    HomeInsideTmux => "Inside tmux: use a regular terminal.",
        "tmux içindesiniz: normal bir terminal açın.";
    HomeMoved => "Pane moved or closed. Select it again.", "Panel taşınmış ya da kapanmış. Yeniden seçin.";
    HomeExited => "Process exited. Choose a live pane.", "Program kapanmış. Çalışan bir panel seçin.";
    HomeCopyMode => "Pane in copy mode. Exit copy mode in its terminal first.",
        "Panel kopyalama kipinde. Önce kendi terminalinde bu kipten çıkın.";
    HomeAttachFailed => "Could not attach. Check the selected session.", "Bağlanılamadı. Seçili oturumu denetleyin.";
    // The end of an open terminal whose right to type was taken away, and a desk of before that was open through an update.
    TypingTaken => "The right to type here no longer holds, so this terminal was closed. What runs in it goes on.",
        "Buraya yazma izni artık geçerli değil, bu yüzden bu terminal kapatıldı. İçinde çalışanlar sürüyor.";
    DeskOlder => "This desk was opened by an older KOVAN. Press F9, then q to close it, and open it again.",
        "Bu masa daha eski bir KOVAN ile açıldı. F9, sonra q ile kapatıp yeniden açın.";
    // Behind the reason, when a view ends because tmux does not answer and somebody has typed.
    LastKeys => "Your last input may not have arrived. Reopen the view and check the prompt and recent output before sending it again.",
        "Son gönderdikleriniz ulaşmamış olabilir. Yeniden göndermeden önce görünümü yeniden açın, yazı satırına ve son çıktıya bakın.";
    // The answers of `desk --clients`. A number stands in one of them only where tmux has answered to its end.
    ClientsNone => "No terminal clients attached.", "Bağlı terminal yok.";
    ClientsOne => "1 terminal client attached.", "1 terminal bağlı.";
    ClientsMany => "{} terminal clients attached.", "{} terminal bağlı.";
    ClientsUnsure => "Could not confirm the number of attached terminal clients.", "Bağlı terminal sayısı doğrulanamadı.";
    ClientsNobody => "No server found at this address. Check the server name or socket path.",
        "Bu adreste sunucu bulunamadı. Sunucu adını ya da soket yolunu denetleyin.";
    ClientsWhich => "Name the server: kovan -S PATH desk --clients, or kovan -L NAME desk --clients",
        "Sunucuyu belirtin: kovan -S YOL desk --clients ya da kovan -L AD desk --clients";
    // What the desk says when it can not open; Home shows it in its last row.
    DeskMoved => "Pane moved or closed", "Panel taşınmış ya da kapanmış";
    DeskExited => "Process exited", "Program kapanmış";
    DeskCopyMode => "Exit copy mode first", "Önce kopyalama kipinden çıkın";
    DeskOpen => "A KOVAN desk is already open for this server", "Bu sunucu için bir KOVAN masası zaten açık";
    DeskNoPane => "No live pane. Start a shell first.", "Çalışan panel yok. Önce bir kabuk başlatın.";
    DeskNarrow => "Widen terminal to 60 columns for desk", "Masa için terminali 60 sütuna genişletin";
    DeskEnded => "Terminal ended. Close: F9, then q", "Terminal bitti. Kapat: F9, sonra q";
    DeskClosed => "KOVAN desk closed unexpectedly", "KOVAN masası beklenmedik biçimde kapandı";
    OurColonies => "OUR COLONIES", "BİZİM KOLONİLER";
    OutsideColonies => "OUTSIDE COLONIES", "DIŞ KOLONİLER";
    // The search in what lies above a screen.
    FindLabel => "Find:", "Ara:";
    FindNone => "not found", "bulunamadı";
    FindLines => "{} lines, {}", "{} satır, {}";
    FindReading => "reading on: {} lines", "okunuyor: {} satır";
    FindOwn => "this program keeps its own lines; here is its screen", "bu program satırlarını kendi tutar; görünen yalnız ekranı";
    FindKeys => "Enter: older  Ctrl+N: newer  Ctrl+R: read anew  Esc: back", "Enter: daha eski  Ctrl+N: daha yeni  Ctrl+R: yeniden oku  Esc: geri";
    // The preview before an agent starts.
    TreeForbidden => "Worktrees are forbidden: {}.\nTo allow them: kovan settings worktrees use",
        "Çalışma ağaçları yasak: {}.\nİzin vermek için: kovan settings worktrees use";
    TreePlan => "  Worktree {}\n  Branch   {}, new, from {}\n", "  Ağaç     {}\n  Dal      {}, yeni, {} üstünde\n";
    TreePlanSize => "\nThe agent gets files of its own ({} MiB; {} MiB are free). Yours stay as they are.",
        "\nAjan kendi dosyalarını alır ({} MiB; boş yer {} MiB). Sizinkiler olduğu gibi kalır.";
    TreePlanLeft => "\n{} changed or new files are not committed and do not come along.", "\nCommit edilmemiş {} değişik ya da yeni dosya oraya gitmez.";
    TreePlanFilters => "\nFilters of git do not run ({}); a file of LFS comes as a pointer.", "\ngit filtreleri çalışmaz ({}); LFS dosyası yalnızca işaretçi olarak gelir.";
    LinksForbidden => "Links are forbidden: {}.\nTo allow them: kovan settings links use",
        "Bağlantılar yasak: {}.\nİzin vermek için: kovan settings links use";
    TreePlanLink => "\nLink {} -> {}", "\nBağlantı {} -> {}";
    TreePlanLinks => "\nA linked folder is ONE folder with two names: npm install or npm ci in the worktree changes yours, too, and rm -r with a slash behind the name empties it.",
        "\nBağlanan klasör TEK klasördür, iki adı olur: ağaçta çalışan npm install ya da npm ci sizinkini de değiştirir; adın sonuna eğik çizgi konan rm -r onu boşaltır.";
    TreePlanTold => "\nIt may ask anew whether it can trust the folder. Its local settings that are not committed do not come along, nor does what stands above your repository, such as a CLAUDE.md.",
        "\nAjan bu klasöre güvenip güvenmeyeceğini yeniden sorabilir. Commit edilmemiş yerel ayarları ve deponuzun üstündeki klasörlerde duranlar, örneğin bir CLAUDE.md, oraya gitmez.";
    TreePlanMoved => "The repository has changed since the preview. Nothing was made; please start again.", "Önizlemeden bu yana depo değişti. Hiçbir şey açılmadı; lütfen yeniden başlatın.";
    TreeWaits => "Another worktree is being made or taken away. KOVAN waits until that is done.",
        "Başka bir çalışma ağacı açılıyor ya da kaldırılıyor. KOVAN bitmesini bekliyor.";
    TreeWaited => "Another worktree is still being made or taken away. Nothing was done; please try again later.",
        "Başka bir çalışma ağacı hâlâ açılıyor ya da kaldırılıyor. Hiçbir şey yapılmadı; lütfen daha sonra yeniden deneyin.";
    LockHeld => "Another KOVAN command is still starting or removing something. Nothing was done; please try again.",
        "Başka bir KOVAN komutu hâlâ bir şey başlatıyor ya da kaldırıyor. Hiçbir şey yapılmadı; lütfen yeniden deneyin.";
    TreeIsThere => "The worktree {} is there. To take it away: kovan worktrees remove {}", "{} çalışma ağacı açıldı. Kaldırmak için: kovan worktrees remove {}";
    TreeBegun => "What was begun stays, not finished. To take it away: kovan worktrees remove {}", "Yarım kalan ağaç duruyor. Kaldırmak için: kovan worktrees remove {}";
    TreeNone => "No worktrees here.", "Burada çalışma ağacı yok.";
    TreeReady => "ready", "hazır";
    TreeNotFinished => "not finished: its start was cut off", "yarım kaldı: açılışı yarıda kesildi";
    TreeIsLocked => "locked", "kilitli";
    TreeGone => "its folder is gone", "klasörü yok";
    TreeNotOurs => "not made by KOVAN", "KOVAN açmadı";
    TreeLost => "{}\n    Its repository has moved or is gone. KOVAN leaves it alone.",
        "{}\n    Deposu taşınmış ya da yok. KOVAN buna dokunmaz.";
    TreeMore => "and {} more", "ve {} tane daha";
    TreeTheirs => "{} was not made by KOVAN, so KOVAN does not take it away.", "{} KOVAN'ın açtığı bir ağaç değil; KOVAN onu kaldırmaz.";
    TreeUnknown => "This repository has no worktree {}. kovan worktrees shows them.", "Bu depoda {} adlı bir çalışma ağacı yok. Listesi: kovan worktrees";
    TreeStays => "{} stays:", "{} yerinde kalıyor:";
    TreeLocked => "It is locked ({}). To open it: git worktree unlock {}", "Kilitli ({}). Açmak için: git worktree unlock {}";
    TreeSwapped => "Where KOVAN had made a link stands something else by now. Look at it and move it away yourself:", "KOVAN'ın bağlantı koyduğu yerde artık başka bir şey duruyor. Bakıp kendiniz taşıyın:";
    TreeLinksGo => "Links that go. The folders that they point to stay:", "Kalkacak bağlantılar. Gösterdikleri klasörler yerinde kalır:";
    TreeInside => "Somebody works in it:", "İçinde çalışan var:";
    TreeChanged => "Changed and not committed:", "Değişmiş, commit edilmemiş:";
    TreeFiltered => "These go through a filter of git that KOVAN does not run, so it cannot say whether they are changed. By hand: git worktree remove {}",
        "Bunlar git'in bir filtresinden geçiyor. KOVAN filtre çalıştırmaz, bu yüzden değişip değişmediklerini söyleyemez. Elle: git worktree remove {}";
    TreeUntracked => "New and not known to git:", "Yeni, git'in tanımadığı dosyalar:";
    TreeHidden => "Hidden from git by a mark (skip-worktree or assume-unchanged):", "Bir işaretle git'ten gizlenmiş (skip-worktree ya da assume-unchanged):";
    TreeInnerRepository => "A repository of its own stands in a folder of this one. Move its .git out first:", "Bu ağacın bir klasöründe kendi başına bir depo var. Önce onun .git klasörünü dışarı alın:";
    TreeUnderWay => "It has stopped in the middle: {}.", "Yarıda duran bir iş var: {}.";
    TreeIgnored => "Ignored by git, and they would go for good. Name each one with --drop:", "git'in yok saydığı dosyalar da kalıcı olarak silinir. Her birini --drop ile adlandırın:";
    TreeIdle => "Named with --drop, and no ignored file is there:", "--drop ile adlandırıldı, ama orada yok sayılan bir dosya yok:";
    TreeOnlyHere => "Commits that no branch holds. They would go; --drop-commits says that they may:", "Hiçbir dalda olmayan commit'ler. Onlar da silinir; izin vermek için --drop-commits:";
    TreeCard => "This worktree goes: {}", "Kaldırılacak çalışma ağacı: {}";
    TreeBranchStays => "The branch {} stays.", "{} dalı kalıyor.";
    TreeOnlyBranch => "Commits that stand on this branch alone, and stay on it:", "Yalnızca bu dalda olan ve orada kalan commit'ler:";
    TreeCommitsGo => "Commits that go with it:", "Birlikte silinecek commit'ler:";
    TreeFilesGo => "Files that go with it for good ({}), in:", "Birlikte kalıcı olarak silinecek dosyalar ({}); yerleri:";
    TreeKeysGo => "AMONG THEM, by their names, keys or passwords:", "ARALARINDA, adlarına bakılırsa, anahtar ya da parola olabilir:";
    TreeRepositoriesGo => "AMONG THEM repositories or worktrees of their own, with everything in them:", "ARALARINDA kendi başına depo ya da çalışma ağacı var, içindekilerle birlikte:";
    TreeLeftOver => "git has let go of it, and some files could not be deleted. They are left in {}", "git onu bıraktı, ama bazı dosyalar silinemedi. Kaldıkları yer: {}";
    TreeNotCounted => "There are more files than KOVAN has looked at.", "KOVAN'ın baktığından daha çok dosya var.";
    TreeAsk => "Take it away? y and Enter: yes, anything else: no. ", "Kaldırılsın mı? e ve Enter: evet, başka her şey: hayır. ";
    TreeNobody => "Nothing was taken away: this needs a yes from a person at a terminal.", "Hiçbir şey kaldırılmadı: bunun için terminal başında birinin evet demesi gerek.";
    TreeMoved => "Something in it has changed since the question. Please look again.", "Sorudan bu yana içinde bir şey değişti. Lütfen yeniden bakın.";
    TreeByHand => "To look at it: git -C {} status", "Bakmak için: git -C {} status";
    TreeAway => "{} was taken away.", "{} kaldırıldı.";
    LaunchCard => "\nKOVAN  /  New task\n\n  Program  {}\n  Folder   {}\n  Task     {}\n",
        "\nKOVAN  /  Yeni görev\n\n  Program  {}\n  Klasör   {}\n  Görev    {}\n";
    LaunchNoTask => "none, the agent waits for you", "yok, ajan sizi bekler";
    LaunchShell => "The shell opens with a task label only.", "Kabuk yalnız görev etiketiyle açılır.";
    LaunchAgent => "The task becomes the initial prompt. The provider may charge for this run.",
        "Görev, ajana ilk ileti olarak gider. Sağlayıcı bu çalışma için ücret alabilir.";
    LaunchRests => "It starts without a first task. The provider may charge for what you ask it.",
        "İlk görev olmadan başlar. Sağlayıcı, ona soracaklarınız için ücret alabilir.";
    LaunchAsk => "Press Enter to launch or type q and Enter to cancel. ",
        "Başlatmak için Enter'a basın, vazgeçmek için q yazıp Enter'a basın. ";
    LaunchCancelled => "Cancelled.", "Vazgeçildi.";
    LaunchCreated => "Created {} {}. Work start is unconfirmed.", "{} {} açıldı. İşe başladığı henüz doğrulanmadı.";
    LastKept => "\nThe last \"{}\" is not running any more. Its layout was kept: {} windows, {} panes, saved {}.\nLater changes are not in it. Shells only: no program and no agent is started.\n\n  Enter  bring it back\n  n      begin empty\n\n> ",
        "\nSon \"{}\" artık çalışmıyor. Düzeni saklandı: {} pencere, {} panel, kayıt {}.\nSonraki değişiklikler içinde yok. Yalnız kabuklar açılır; hiçbir program ya da ajan başlatılmaz.\n\n  Enter  geri getir\n  n      boş başla\n\n> ";
    LastTaken => "Somebody has opened \"{}\" meanwhile. Nothing was brought back, and the kept layout is still there.",
        "Bu arada biri \"{}\" oturumunu açtı. Hiçbir şey geri getirilmedi; saklanan düzen yerinde duruyor.";
    LastOpen => "\nEnter opens it. ", "\nAçmak için Enter'a basın. ";
    LastStands => "\"{}\" stands and nobody is in it. The next kovan start opens it.",
        "\"{}\" hazır, içinde kimse yok. Sonraki kovan start onu açar.";
    LaunchTaken => "Nothing was started: {}\nAdd --shared to start all the same.",
        "Hiçbir şey başlatılmadı: {}\nYine de başlatmak için --shared ekleyin.";
    LaunchShellBegun => "{}: the shell is there. Open: {}", "{}: kabuk hazır. Açmak için: {}";
    LaunchBegun => "{}: {} has begun. Open: {}", "{}: {} başladı. Açmak için: {}";
    LaunchNeedsYou => "{}: {} asks something first. Answer there: {}", "{}: {} önce bir şey soruyor. Orada yanıtlayın: {}";
    LaunchAsks => "  It asks: \"{}\"", "  Sorusu: \"{}\"";
    LaunchEnded => "{} ended before it began: {}", "{} işe başlamadan kapandı: {}";
    LaunchNotKnown => "{}: not known in time whether {} has begun (last seen: {}). It goes on running. Look: {}",
        "{}: {} başladı mı, süresi içinde anlaşılamadı (son görülen: {}). Çalışmaya devam ediyor. Bakmak için: {}";
    LaunchShared => "Warning: an agent is open in this folder: {}.\nTwo agents in one folder can overwrite each other's files.\n\n",
        "Uyarı: Bu klasörde açık bir ajan var: {}.\nAynı klasördeki iki ajan birbirinin dosyalarının üzerine yazabilir.\n\n";
    LaunchUnchecked => "Could not check this folder for other agents: {}\n\n", "Bu klasörde başka ajan var mı, bakılamadı: {}\n\n";
    LaunchUnread => "Could not read {} pane(s) while checking for other agents.\n\n", "Başka ajanlara bakılırken {} panel okunamadı.\n\n";
    LaunchWhere => "{} in {} {}{}", "{}: {} {}{}";
    LaunchBelow => " (in a subfolder)", " (alt klasörde)";
    LaunchAbove => " (in a parent folder)", " (üst klasörde)";
    // The view of a Flow project. Commands and the kinds of its events are the words that a person types.
    FlowWorkers => "WORKERS", "ÇALIŞANLAR";
    FlowNoWake => "No automatic wake in this build", "Otomatik uyandırma yok (bu sürüm)";
    FlowWouldWake => "Would wake a ready recipient (preview)", "Alıcı hazırsa uyandırırdı (önizleme)";
    FlowScope => "Board and chat can still use quota.", "Pano ve sohbet hâlâ kota harcayabilir.";
    FlowWakeOff => "Off", "Kapalı";
    FlowWakeOn => "On", "Açık";
    FlowWakeSummary => "Flow wake setting: {} · {}", "Flow uyandırma ayarı: {} · {}";
    FlowLevels => "Requested {} · In force {} · Wake: {}", "İstenen {} · Geçerli {} · Uyandırma: {}";
    FlowNoWorker => "No worker for this skill", "Bu beceriye sahip çalışan yok";
    FlowWorkerPaused => "Workers paused", "Çalışanlar duraklatıldı";
    FlowWorkerBusy => "Worker busy", "Alıcı meşgul";
    FlowWorkerUnavailable => "No worker ready", "Hazır çalışan yok";
    FlowAwaitAssignment => "Awaiting assignment", "Atama bekleniyor";
    FlowAwaitAcceptance => "Offer awaiting acceptance", "Teklif kabul bekliyor";
    FlowAwaitStart => "Awaiting start", "Başlaması bekleniyor";
    FlowAwaitUpdate => "Awaiting progress update", "İlerleme bilgisi bekleniyor";
    FlowAwaitAnswer => "Awaiting answer", "Yanıt bekleniyor";
    FlowAwaitStop => "Awaiting stop confirmation", "Durma onayı bekleniyor";
    FlowAwaitReview => "Awaiting review", "İnceleme bekleniyor";
    // Short reasons for the task column. The thread keeps the full wording.
    FlowShortNoWorker => "No worker", "Çalışan yok";
    FlowShortPaused => "Paused", "Duraklatıldı";
    FlowShortBusy => "Busy", "Meşgul";
    FlowShortUnavailable => "None ready", "Hazır değil";
    FlowShortAssignment => "Assignment", "Atama";
    FlowShortAcceptance => "Acceptance", "Kabul";
    FlowShortStart => "Start", "Başlama";
    FlowShortUpdate => "Progress", "İlerleme";
    FlowShortAnswer => "Answer", "Yanıt";
    FlowShortStop => "Stop pending", "Durma onayı";
    FlowShortReview => "Review", "İnceleme";
    FlowReviewCount => "Priority review: {}", "İncelenecek öncelik: {}";
    FlowRevision => "Policy revision {}", "Kural sürümü {}";
    FlowOwnerUnset => "No owner setting", "Bilgisayar sahibi ayar yapmadı";
    FlowOwnerOff => "Disabled by the computer owner", "Bilgisayar sahibi kapattı";
    FlowOwnerOn => "Allowed by the computer owner", "Bilgisayar sahibi izin verdi";
    FlowWrongOwner => "Wrong file or directory owner", "Dosya veya klasör sahibi yanlış";
    FlowOwnerUnreadable => "Owner settings unavailable", "Bilgisayar sahibinin ayarları okunamıyor";
    FlowPersonOff => "Disabled in personal settings", "Kişisel ayarlarda kapalı";
    FlowPersonUnreadable => "Personal settings unavailable", "Kişisel ayarlar okunamıyor";
    FlowQuotaStop => "Quota stop", "Kota nedeniyle durdu";
    FlowHeld => "Waiting for individual release", "Bu görev için izin bekleniyor";
    FlowNoLevel => "Priority not assigned", "Öncelik atanmadı";
    FlowConflict => "Conflicting priority rules", "Öncelik kuralları çakışıyor";
    FlowBelow => "Below priority floor", "Öncelik sınırının altında";
    FlowInactive => "No wake pending", "Bekleyen uyandırma yok";
    FlowUnknown => "Wake status unavailable", "Uyandırma durumu bilinmiyor";
    FlowTasks => "TASKS", "GÖREVLER";
    FlowMail => "   MAIL · NAME@PID", "   POSTA · AD@PID";
    FlowUnread => "    {} UNREAD", "    {} OKUNMAMIŞ";
    FlowThread => " {}  /  {}    THREAD", " {}  /  {}    GÖREV KAYDI";
    FlowStale => " STALE, retrying (r now): {}   ·{}", " ESKİ, yeniden deneniyor (r hemen): {}   ·{}";
    FlowNobody => "Unassigned", "Atanmamış";
    FlowNoVersion => ", NO VERSION GIVEN", ", SÜRÜM BELİRTİLMEDİ";
    FlowVersion => "Version {}", "Sürüm {}";
    FlowRoute => "From {}   To {}   Attempt {}", "Kimden {}   Kime {}   Deneme {}";
    FlowServer => "Assigned tmux server PID {}", "Atanan tmux sunucusunun PID'i {}";
    FlowSmall => " Enlarge the terminal to list workers and tasks   q Quit", " Çalışan ve görevler için terminali büyütün   q Çık";
    FlowWorkerKeys => " Tab Tasks   q Quit   ↑↓ Select   + Ready", " Tab Görevler   q Çık   ↑↓ Seç   + Hazır";
    FlowNoTaskKeys => " Tab Workers   q Quit   r Refresh", " Tab Çalışanlar   q Çık   r Yenile";
    FlowTaskKeys => " Enter Open  Tab Crew  q Quit   ↑↓ Select", " Enter Aç  Tab Ekip  q Çık   ↑↓ Seç";
    FlowThreadKeys => " Esc Back   q Quit   ↑↓ Scroll   Home/End", " Esc Geri   q Çık   ↑↓ Kaydır   Home/End";
    FlowEnroll => "Enroll a worker in a shell", "Kabukta bir çalışan kaydedin";
    FlowSameServer => "Use the same -L or -S.", "Aynı -L ya da -S ile.";
    FlowStart => "Start a Flow thread in a shell", "Kabukta bir Flow görevi açın";
    FlowApart => "Board and handoff records", "Pano ve devir kayıtları";
    FlowSeparate => "stay separate from Flow.", "Flow'dan ayrı durur.";
    FlowHandoffs => "See kovan inbox for handoffs.", "Devirler için: kovan inbox";
    // Errors.
    ReadError => "Read", "Okuma";
    OpenError => "Open", "Açma";
    // The rail of a desk can have 21 columns. It reads again by itself; an opening wants Enter, in an open search, too.
    ReadLate => "No answer. Retrying.", "Yanıt yok. Deneniyor.";
    OpenLate => "No answer. Try Enter.", "Yanıt yok. Enter: aç";
    NewError => "New", "Yeni";
    WorkspaceUnavailable => "Workspace unavailable", "Çalışma alanı kullanılamıyor";
    WorkerStopped => "Snapshot worker stopped", "Anlık görüntü işçisi durdu";
    // Machine desk placeholders and offline reasons.
    Connecting => "Connecting…", "Bağlanıyor…";
    NoConnection => "No connection", "Bağlantı yok";
    LastSeen => "last seen", "son görülme";
    InputUnconfirmed => "Keys unconfirmed. Check before retrying.", "Tuşlar doğrulanmadı. Önce kontrol edin.";
    NoPanes => "No panes", "Panel yok";
    SshRefused => "ssh refused", "ssh reddetti";
    ViaRoute => "via {}", "{} üzerinden";
    Timeout => "timeout", "zaman aşımı";
    VersionMismatch => "version mismatch", "sürüm uyuşmuyor";
    ProgramMissing => "program missing", "program yok";
    EndpointError => "endpoint error", "uç nokta hatası";
    // The machine desk's right pane before a terminal is chosen (\r\n: raw terminal).
    Welcome => "  KOVAN   /   Machines\r\n\r\n  Choose a terminal on the left.\r\n\r\n  1–9    Jump to a machine\r\n  ▾ / ▸  Fold or expand a machine\r\n  c      Fold selected machine\r\n  C / a  Fold all / expand all\r\n  /      Find a terminal\r\n  Enter  Open selection\r\n  F9     Machine list\r\n  F10    Terminal\r\n  q      Close from the list\r\n\r\n  Host       Local\r\n  External   SSH\r\n  RO         Monitor only\r\n\r\n  Zoom from the list\r\n  f   Fit remote view (GNOME)\r\n  −   Smaller    +   Larger\r\n  =   Reset",
        "  KOVAN   /   Makineler\r\n\r\n  Soldan bir terminal seç.\r\n\r\n  1–9    Makineye atla\r\n  ▾ / ▸  Makineyi daralt veya aç\r\n  c      Seçili makineyi daralt\r\n  C / a  Hepsini daralt / hepsini aç\r\n  /      Terminal ara\r\n  Enter  Seçileni aç\r\n  F9     Makine listesi\r\n  F10    Terminal\r\n  q      Listeden kapat\r\n\r\n  Host       Yerel\r\n  External   SSH\r\n  RO         Yalnız izleme\r\n\r\n  Listeden yakınlaştır\r\n  f   Uzak görünümü sığdır (GNOME)\r\n  −   Küçült    +   Büyüt\r\n  =   Sıfırla";
    LookNewer => "A newer KOVAN is offered: {}. You have {}.", "Daha yeni bir KOVAN sunuluyor: {}. Sizdeki: {}.";
    LookCurrent => "No newer version was offered. You have {}.", "Daha yeni bir sürüm sunulmuyor. Sizdeki: {}.";
    LookUnknown => "Could not find out whether there is a newer KOVAN: {}. You have {}.", "Daha yeni bir KOVAN olup olmadığı öğrenilemedi: {}. Sizdeki: {}.";
    LookNotReached => "GitHub could not be reached", "GitHub'a ulaşılamadı";
    LookNotNow => "GitHub answered, but it does not give the page now", "GitHub yanıt verdi, ama sayfayı şu an vermiyor";
    LookTooLate => "it took longer than 20 seconds", "20 saniyeden uzun sürdü";
    LookNoNumber => "the page names no version", "sayfada sürüm numarası yok";
    LookNotSigned => "the signature could not be confirmed", "imza doğrulanamadı";
    LookNotForThis => "that version has no package for this computer", "o sürümde bu bilgisayar için paket yok";
    LookNoTool => "curl or ssh-keygen is missing", "curl ya da ssh-keygen bulunamadı";
    LookWrongFolder => "KOVAN_ARCHIVE_DIR does not name a folder that can be used", "KOVAN_ARCHIVE_DIR kullanılabilir bir klasör göstermiyor";
    LookHere => "To change to it: {} update", "Geçmek için: {} update";
    LookPackage => "Install the newer .deb over this one.", "Yeni .deb dosyasını bunun üzerine kurun.";
    LookElsewhere => "This copy came with {}. Update it there.", "Bu kopya {} ile kuruldu. Onu oradan güncelleyin.";
    LookSource => "This copy was built from its source. Fetch the new source and build it again.",
        "Bu kopya kaynağından derlendi. Yeni kaynağı alıp yeniden derleyin.";
    TurnNothing => "This command has not changed the program.", "Bu komut programı değiştirmedi.";
    TurnNotWhole => "This installation is not whole. This command says more: {} doctor\n", "Bu kurulum eksiksiz değil. Şu komut ayrıntısını söyler: {} doctor\n";
    TurnPackage => "This KOVAN came with a package of the system: {}. Install the newer package over it.", "Bu KOVAN sistemin bir paketiyle geldi: {}. Yeni paketi onun üstüne kurun.";
    TurnBrew => "This KOVAN came with Homebrew: brew upgrade kovan.", "Bu KOVAN Homebrew ile geldi: brew upgrade kovan.";
    TurnNpm => "This KOVAN came with npm. Update it there.", "Bu KOVAN npm ile geldi. Onu oradan güncelleyin.";
    TurnCheckout => "This KOVAN is not an installed one: {}.", "Bu KOVAN kurulmuş bir kopya değil: {}.";
    TurnNotYours => "This is not a plain file or folder of yours: {}.", "Bu, size ait sıradan bir dosya ya da klasör değil: {}.";
    TurnLocked => "Another update of this installation is running.", "Bu kurulumun başka bir güncellemesi sürüyor.";
    TurnTerminal => "kovan update asks before it changes anything, so it needs a terminal.", "kovan update bir şey değiştirmeden önce sorar, bu yüzden terminal gerekir.";
    TurnArchive => "KOVAN_ARCHIVE_DIR must be a whole path.", "KOVAN_ARCHIVE_DIR tam bir yol olmalı.";
    TurnNoPlace => "There is no ready KOVAN for this computer.", "Bu bilgisayar için hazır bir KOVAN yok.";
    TurnAsking => "Asking which version is the newest …", "En yeni sürüm soruluyor …";
    TurnFetching => "Fetching and checking KOVAN {} …", "KOVAN {} indiriliyor ve denetleniyor …";
    TurnNoNumber => "No version number was found there.", "Orada bir sürüm numarası bulunamadı.";
    TurnNewest => "This source offers no newer version of KOVAN. You have {}.", "Bu kaynakta daha yeni bir KOVAN sürümü yok. Sizdeki sürüm: {}.";
    TurnFetch => "Cannot fetch {}.", "Getirilemedi: {}.";
    TurnSignature => "The signature of the release is wrong.", "Sürümün imzası yanlış.";
    TurnList => "The signed list does not name this package.", "İmzalı listede bu paket yok.";
    TurnSum => "The archive is not the signed one.", "Arşiv, imzalanan arşiv değil.";
    TurnUnpack => "The archive cannot be unpacked.", "Arşiv açılamadı.";
    TurnSmoke => "The new KOVAN did not pass its check on this computer: {}", "Yeni KOVAN bu bilgisayardaki denetimden geçmedi: {}";
    TurnGrants => "These files will hold for the version that you change to as well:", "Bu dosyalar geçeceğiniz sürüm için de geçerli olur:";
    TurnMayType => "{} allows an operator desk, also on another computer, to type into the sessions {} on the server {}.", "{}: operatör masasına, başka bir bilgisayardan da olsa, {} oturumlarına yazma izni verir; sunucu: {}.";
    TurnMayLook => "{} allows an operator desk, also on another computer, to look at the sessions {} on the server {}, not to type.", "{}: operatör masasına, başka bir bilgisayardan da olsa, {} oturumlarına yalnızca bakma izni verir; sunucu: {}.";
    TurnMayDesk => "{} allows typing from a desk on the server {}.", "{}: {} sunucusunda masadan yazmaya izin verir.";
    TurnNoDesk => "{} allows no typing from a desk on the server {}.", "{}: {} sunucusunda masadan yazmaya izin vermez.";
    TurnLimits => "{} grants nothing, it limits: without a grant a desk on the server {} is only for looking.", "{} izin vermez, kısıtlar: ayrı bir izin yoksa {} sunucusunda masadan yalnızca bakılır.";
    TurnLimitsAll => "{} grants nothing, it limits, but it cannot be read: without a grant a desk is only for looking.", "{} izin vermez, kısıtlar, ama okunamıyor: ayrı bir izin yoksa masadan yalnızca bakılır.";
    TurnInvalid => "{} cannot be read or is not valid, so it allows nothing.", "{} okunamıyor ya da geçerli değil, bu yüzden hiçbir şeye izin vermez.";
    TurnGoesOn => "What runs goes on: servers, agents and open windows stay.", "Çalışanlar sürer: sunucular, ajanlar ve açık pencereler kalır.";
    TurnAsk => "Change to the new version? y/n:", "Yeni sürüme geçilsin mi? e/h:";
    TurnMoved => "Meanwhile a file of this installation has changed: the program, its tmux or a permission. Run the command again.", "Bu arada bu kurulumun bir dosyası değişti: program, tmux'u ya da bir izin. Komutu yeniden çalıştırın.";
    TurnUnwritten => "A file was not written as it should be.", "Bir dosya olması gerektiği gibi yazılamadı.";
    TurnConflict => "Another file is in the way: {}.", "Yerinde başka bir dosya var: {}.";
    TurnRefused => "KOVAN {} did not pass its check at its place, so the one of before stands there again.", "KOVAN {} yerindeki denetimden geçmedi, bu yüzden önceki yeniden yerinde.";
    TurnStuck => "KOVAN {} did not pass its check at its place and still stands there, because the change back failed: {}.", "KOVAN {} yerindeki denetimden geçmedi ve hâlâ orada duruyor, çünkü önceki sürüme dönülemedi: {}.";
    TurnStuckPlace => "The program of before lies here: {}", "Önceki program burada duruyor: {}";
    TurnStuckBack => "When the reason is gone, type: {} update --back", "Nedeni giderdikten sonra şunu yazın: {} update --back";
    TurnWord => "The word kovan starts version {} from now on.", "kovan sözcüğü artık {} sürümünü açar.";
    TurnPath => "KOVAN {} stands at its place now: {}", "KOVAN {} artık yerinde: {}";
    TurnOther => "The word kovan starts another one here: {}", "Burada kovan sözcüğü başka bir kopyayı açar: {}";
    TurnSidebars => "Open sidebars still belong to the version before this change. This command refreshes them: {} open --all", "Açık kenar çubukları hâlâ bu değişiklikten önceki sürüme ait. Onları bu komut yeniler: {} open --all";
    TurnDesks => "Is a desk open? Press F9, then q to close it, and open it again.", "Açık bir masa varsa F9, sonra q ile kapatıp yeniden açın.";
    TurnNoExchange => "On this disk the program of before was copied aside. Refresh open sidebars now: {} open --all", "Bu diskte önceki program kopyalanarak kenara kondu. Açık kenar çubuklarını şimdi yenileyin: {} open --all";
    TurnBackWay => "The way back, without a network: {} update --back", "Geri dönüş, ağ gerekmeden: {} update --back";
    TurnCache => "The downloaded files are no longer needed and lie here: {}", "İndirilen dosyalara artık gerek yok, burada duruyorlar: {}";
    TurnNoneKept => "No whole version of before is kept here.", "Burada saklanmış eksiksiz bir önceki sürüm yok.";
    TurnBackAlready => "KOVAN {} is back already. To go forward again: {} update", "KOVAN {} zaten geri geldi. Yeniden ileri gitmek için: {} update";
}

/// Status words by pane state: full and compact.
pub(crate) const STATES: [(&str, Msg, Msg); 18] = [
    ("working", Msg::Working, Msg::WorkingShort),
    ("idle", Msg::Idle, Msg::IdleShort),
    ("draft", Msg::Draft, Msg::DraftShort),
    ("background", Msg::Background, Msg::BackgroundShort),
    ("blocked", Msg::Blocked, Msg::BlockedShort),
    ("waiting", Msg::Waiting, Msg::WaitingShort),
    ("done", Msg::Done, Msg::Done),
    ("down", Msg::Down, Msg::Down),
    ("error", Msg::Error, Msg::Error),
    ("unread", Msg::Unread, Msg::UnreadShort),
    ("turn_failed", Msg::TurnFailed, Msg::TurnFailedShort),
    ("unknown", Msg::Unknown, Msg::UnknownShort),
    ("offline", Msg::Offline, Msg::OfflineShort),
    ("shell", Msg::Shell, Msg::Shell),
    ("following", Msg::Following, Msg::Following),
    ("partial", Msg::Partial, Msg::Partial),
    ("approval", Msg::Approval, Msg::ApprovalShort),
    ("stale", Msg::Stale, Msg::Stale),
];

/// Whether the rule that found an open question knows it as a permission. Every other rule also
/// matches a choice or a form, and a window title says only that somebody has to act.
pub(crate) fn is_permission(state: &str, detail: &str) -> bool {
    state == "blocked"
        && matches!(
            detail,
            "bash_permission_prompt" | "generic_permission_prompt"
        )
}

/// What the rule that found a state says beyond it. Display only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Finer {
    #[default]
    Nothing,
    Permission,
    /// The agent rests, and its last turn ended at an error.
    TurnFailed,
}

impl Finer {
    pub(crate) fn of(state: &str, detail: &str) -> Self {
        if is_permission(state, detail) {
            Self::Permission
        } else if state == "unknown" && detail == "last_turn_failed" {
            Self::TurnFailed
        } else {
            Self::Nothing
        }
    }
}

/// The name under which a state is shown: a permission has its own word, and so has a turn that failed.
pub(crate) fn shown(state: &str, finer: Finer) -> &str {
    match (state, finer) {
        ("blocked", Finer::Permission) => "approval",
        // `turn failed` is the name of the inbox for it.
        ("unknown" | "turn failed", Finer::TurnFailed) => "turn_failed",
        _ => state,
    }
}

/// Presentation only. Callers keep the original state for filtering and JSON.
pub(crate) fn pane_label(state: &str, lang: Lang, cells: usize) -> Option<&'static str> {
    let words = match state {
        "blocked" => [Msg::Blocked, Msg::BlockedShort, Msg::BlockedTiny],
        "approval" => [Msg::Approval, Msg::ApprovalShort, Msg::ApprovalTiny],
        "idle" => [Msg::Idle, Msg::IdleShort, Msg::IdleTiny],
        "draft" => [Msg::Draft, Msg::DraftShort, Msg::DraftTiny],
        "unread" => [Msg::Unread, Msg::UnreadShort, Msg::UnreadTiny],
        "unread_draft" => [Msg::UnreadDraft, Msg::UnreadDraftShort, Msg::UnreadShort],
        "turn_failed" => [Msg::TurnFailed, Msg::TurnFailedShort, Msg::TurnFailedTiny],
        "waiting" if lang == Lang::Tr => [Msg::Waiting, Msg::WaitingShort, Msg::WaitingTiny],
        _ => return None,
    };
    words
        .into_iter()
        .map(|word| word.text(lang))
        .find(|word| word.chars().count() <= cells)
}

/// The catalog key for a pane state. `None` for a state the catalog does not know.
pub(crate) fn state(state: &str, roomy: bool) -> Option<Msg> {
    let &(_, full, short) = STATES.iter().find(|entry| entry.0 == state)?;
    Some(if roomy { full } else { short })
}

/// How many panes, in words: one is not many.
pub(crate) fn panes(count: usize, lang: Lang) -> String {
    let word = if count == 1 { Msg::PaneOne } else { Msg::Panes };
    format!("{count} {}", word.text(lang))
}

/// Puts the values into the braces of a catalog text, one after the other. A value is never read as a text with braces.
pub(crate) fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("{}");
    let mut line = parts.next().unwrap_or_default().to_owned();
    for (i, part) in parts.enumerate() {
        line.push_str(values.get(i).copied().unwrap_or("{}"));
        line.push_str(part);
    }
    line
}

/// Event codes stay unchanged in the journal and in machine output.
pub(crate) fn flow_event(kind: &str, lang: Lang) -> &str {
    if lang == Lang::En {
        return kind;
    }
    match kind {
        "submitted" => "gönderildi",
        "recorded" => "kaydedildi",
        "unopened" => "kabul bekliyor",
        "seen" => "görüldü",
        "accepted" => "kabul edildi",
        "decline" => "reddedildi",
        "started" => "başladı",
        "heartbeat" => "ilerleme bildirildi",
        "stalled" => "ilerleme doğrulanamadı",
        "question" => "soru",
        "answer" => "yanıt",
        "cancel" => "iptal talebi",
        "stopped" => "durduruldu",
        "unconfirmed_stop" => "durduğu doğrulanamadı",
        "result" => "sonuç",
        "late_result" => "geç gelen sonuç",
        "subject" => "sürüm",
        "verified" => "doğrulandı",
        _ => kind,
    }
}

/// The state of a Flow task or worker, in capitals. English is the code itself; the Turkish words fit the same columns
/// (8 cells for a worker, 11 for a task). A code that is new here is shown as it is.
pub(crate) fn flow_state(code: &str, worker: bool, lang: Lang) -> String {
    let word = match code {
        _ if lang == Lang::En => "",
        "stale" => "ESKİ",
        "paused" => "DURDU",
        "overdue" => "GECİKTİ",
        "waiting" if !worker => "SIRADA",
        "recorded" => "KAYITLI",
        "seen" => "GÖRÜLDÜ",
        "accepted" => "ALINDI",
        "running" => "SÜRÜYOR",
        "needs_input" => "SORU VAR",
        "uncertain" => "BELİRSİZ",
        "cancelling" => "İPTALDE",
        "cancelled" => "İPTAL",
        "declined" => "REDDEDİLDİ",
        "result" => "SONUÇ VAR",
        "verified" => "DOĞRULANDI",
        "reviewed" => "İNCELENDİ",
        _ => state(code, false).map_or("", |word| word.text(lang)),
    };
    if word.is_empty() {
        code.replace('_', " ").to_uppercase()
    } else {
        word.to_owned()
    }
}

// Preserve the 16 ASCII cells and the three click targets on all terminals.
pub(crate) fn zoom_buttons(lang: Lang) -> &'static str {
    match lang {
        Lang::En => crate::zoom::BUTTONS,
        Lang::Tr => " [-] 100%   [+] ",
    }
}

/// The board and sidebar have different legacy English labels. Preserve those
/// fallbacks while fitting the Turkish state into the available column.
pub(crate) fn panel_label(code: &str, lang: Lang, cells: usize) -> Option<&'static str> {
    pane_label(code, lang, cells).or_else(|| {
        if lang != Lang::Tr {
            return None;
        }
        let full = state(code, true)?.text(lang);
        Some(if full.chars().count() <= cells {
            full
        } else {
            state(code, false)?.text(lang)
        })
    })
}

/// The words that a screen shows in both languages, without the ones that are names or keys: what was left untranslated.
#[cfg(test)]
pub(crate) fn untranslated(en: &str, tr: &str, names: &[&str]) -> Vec<String> {
    let words = |text: &str| -> std::collections::BTreeSet<String> {
        let plain = regex::Regex::new("\x1b\\[[0-9;?]*[A-Za-z]").unwrap();
        plain
            .replace_all(text, " ")
            .split(|c: char| !c.is_alphabetic())
            .filter(|word| word.chars().count() > 2)
            .map(str::to_owned)
            .collect()
    };
    const KEPT: [&str; 13] = [
        "KOVAN", "kovan", "SSH", "GNOME", "tmux", "Enter", "Esc", "Tab", "Home", "End", "PID",
        "demo", "DEMO",
    ];
    words(en)
        .intersection(&words(tr))
        .filter(|word| !KEPT.contains(&word.as_str()) && !names.contains(&word.as_str()))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_goes_into_its_braces_and_is_no_template_itself() {
        assert_eq!(fill("{} in {}", &["{}", "b"]), "{} in b");
        assert_eq!(fill("no braces", &["a"]), "no braces");
        for &key in Msg::ALL {
            let braces = |lang| key.text(lang).matches("{}").count();
            assert_eq!(braces(Lang::En), braces(Lang::Tr), "{key:?}");
            let rows = |lang| key.text(lang).lines().count();
            assert_eq!(rows(Lang::En), rows(Lang::Tr), "{key:?}");
        }
    }

    #[test]
    fn flow_states_fit_their_columns_and_a_new_one_is_not_lost() {
        for code in [
            "stale",
            "paused",
            "overdue",
            "working",
            "idle",
            "blocked",
            "waiting",
            "done",
            "unknown",
            "background",
            "down",
        ] {
            let word = flow_state(code, true, Lang::Tr);
            assert!(
                word.chars().count() <= 8 && word != code.to_uppercase(),
                "{word}"
            );
        }
        for code in [
            "waiting",
            "recorded",
            "seen",
            "accepted",
            "running",
            "needs_input",
            "uncertain",
            "cancelling",
            "cancelled",
            "declined",
            "result",
            "verified",
            "reviewed",
            "stale",
            "overdue",
        ] {
            let word = flow_state(code, false, Lang::Tr);
            assert!(
                word.chars().count() <= 11 && word != code.to_uppercase(),
                "{word}"
            );
            assert_eq!(
                flow_state(code, false, Lang::En),
                code.replace('_', " ").to_uppercase()
            );
        }
        assert_eq!(
            flow_state("some_new_state", false, Lang::Tr),
            "SOME NEW STATE"
        );
    }

    #[test]
    fn every_catalog_key_has_both_languages() {
        for &key in Msg::ALL {
            for lang in [Lang::En, Lang::Tr] {
                assert!(!key.text(lang).trim().is_empty(), "{key:?} {lang:?}");
            }
        }
    }

    #[test]
    fn display_names_leave_state_codes_unchanged() {
        for (code, en, tr, compact_en, compact_tr) in [
            ("blocked", "NEEDS YOU", "SİZİ BEKLİYOR", "NEEDS", "SİZDE"),
            ("approval", "APPROVAL", "ONAY BEKLİYOR", "APPR", "ONAY"),
            ("idle", "STANDBY", "HAZIR", "STANDBY", "HAZIR"),
            ("draft", "STANDBY ✎", "HAZIR ✎", "DRAFT", "TASLAK"),
            ("unread", "NEW RESULT", "YENİ SONUÇ", "NEW", "YENİ"),
            (
                "turn_failed",
                "TURN FAILED",
                "HATADA DURDU",
                "FAILED",
                "HATA",
            ),
        ] {
            let full = state(code, true).unwrap();
            let short = state(code, false).unwrap();
            assert_eq!(full.text(Lang::En), en);
            assert_eq!(full.text(Lang::Tr), tr);
            assert_eq!(short.text(Lang::En), compact_en);
            assert_eq!(short.text(Lang::Tr), compact_tr);
        }
        assert!(state("standby", true).is_none());
    }

    #[test]
    fn only_a_known_reason_has_a_word_of_its_own() {
        for (state, detail, word) in [
            ("blocked", "bash_permission_prompt", "APPROVAL"),
            ("blocked", "generic_permission_prompt", "APPROVAL"),
            // A question with choices, a plan or an edit, the title of Codex, a pane report.
            ("blocked", "live_blocked_form", "NEEDS YOU"),
            ("blocked", "legacy_no_prompt_blocker", "NEEDS YOU"),
            ("blocked", "osc_title_blocked", "NEEDS YOU"),
            ("blocked", "pane_report", "NEEDS YOU"),
            ("blocked", "", "NEEDS YOU"),
            ("idle", "bash_permission_prompt", "STANDBY"),
            ("unknown", "last_turn_failed", "TURN FAILED"),
            ("idle", "last_turn_failed", "STANDBY"),
            ("blocked", "last_turn_failed", "NEEDS YOU"),
        ] {
            let name = shown(state, Finer::of(state, detail));
            assert_eq!(
                pane_label(name, Lang::En, 13),
                Some(word),
                "{state} {detail}"
            );
        }
    }

    #[test]
    fn what_is_not_known_stays_unknown_and_an_older_reading_stale() {
        for detail in ["", "no_match", "composer_has_text", "last_turn"] {
            assert_eq!(shown("unknown", Finer::of("unknown", detail)), "unknown");
        }
        // The desk marks a session that did not answer in time, whatever was read of it before.
        let failed = Finer::of("unknown", "last_turn_failed");
        assert_eq!(failed, Finer::TurnFailed);
        for state in ["stale", "shell", "working", "down"] {
            assert_eq!(shown(state, failed), state);
        }
    }

    #[test]
    fn fixed_columns_hold_every_word() {
        for (state, full, short) in STATES {
            let narrow = match state {
                "background" => "BG".to_owned(),
                "blocked" => "NEEDS".to_owned(),
                "approval" => "APPR".to_owned(),
                "idle" => "STANDBY".to_owned(),
                "draft" => "DRAFT".to_owned(),
                "waiting" => "WAIT".to_owned(),
                "unread" => "NEW".to_owned(),
                "turn_failed" => "FAILED".to_owned(),
                _ => state.to_uppercase(),
            };
            let expected = match state {
                "blocked" => "NEEDS YOU".to_owned(),
                "idle" => "STANDBY".to_owned(),
                "draft" => "STANDBY ✎".to_owned(),
                "unread" => "NEW RESULT".to_owned(),
                "turn_failed" => "TURN FAILED".to_owned(),
                _ => state.to_uppercase(),
            };
            assert_eq!(full.text(Lang::En), expected);
            assert_eq!(short.text(Lang::En), narrow);
            let limit = if matches!(state, "blocked" | "approval" | "draft" | "turn_failed") {
                13
            } else {
                10
            };
            assert!(full.text(Lang::Tr).chars().count() <= limit, "{state}");
            assert!(short.text(Lang::Tr).chars().count() <= 7, "{state}");
        }
        for lang in [Lang::En, Lang::Tr] {
            assert!(Msg::External.text(lang).chars().count() <= 8);
            assert!(Msg::Host.text(lang).chars().count() <= 8);
            assert_eq!(Msg::ReadOnly.text(lang).chars().count(), 3);
            assert_eq!(Msg::MachineOff.text(lang).chars().count(), 3);
        }
    }

    #[test]
    fn only_an_explicit_system_choice_uses_locale() {
        let pick = Lang::select;
        assert_eq!(pick("tr", ["", "", "en_US.UTF-8"]), Lang::Tr);
        assert_eq!(pick("en", ["tr_TR.UTF-8", "", ""]), Lang::En);
        assert_eq!(pick("", ["", "", "tr_TR.UTF-8"]), Lang::En);
        assert_eq!(pick("system", ["", "tr_TR", "en_US.UTF-8"]), Lang::Tr);
        assert_eq!(pick("system", ["C", "", "tr_TR.UTF-8"]), Lang::En);
        assert_eq!(pick("system", ["", "", "tr"]), Lang::Tr);
        assert_eq!(pick("system", ["", "", "trv_TW"]), Lang::En);
        assert_eq!(pick("de", ["", "", "tr_TR.UTF-8"]), Lang::En);
        assert_eq!(pick("", ["", "", ""]), Lang::En);
    }

    #[test]
    fn the_machine_welcome_has_the_same_keys_in_both_languages() {
        // #175: the welcome screen was English only after 12-18; Turkish must list the same keys.
        let en: Vec<&str> = Msg::Welcome.text(Lang::En).split("\r\n").collect();
        let tr: Vec<&str> = Msg::Welcome.text(Lang::Tr).split("\r\n").collect();
        assert_eq!(en.len(), tr.len());
        let key = |line: &str| line.split_whitespace().next().map(str::to_owned);
        for (e, t) in en.iter().zip(&tr) {
            assert_eq!(e.is_empty(), t.is_empty(), "{e:?} / {t:?}");
            if [
                "1–9", "c", "C", "/", "Enter", "F9", "F10", "q", "f", "−", "=",
            ]
            .iter()
            .any(|k| key(e).as_deref() == Some(k))
            {
                assert_eq!(key(e), key(t), "{e:?} / {t:?}");
            }
        }
        assert!(en[0].contains("Machines") && tr[0].contains("Makineler"));
        assert!(tr.iter().any(|l| l.contains("Yalnız izleme")));
    }

    /// The list of screens comes out of the code. One that was written by hand had left out `kovan review`.
    #[test]
    fn whoever_opens_a_whole_screen_has_both_languages() {
        fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.display().to_string();
                if path.is_dir() {
                    walk(&path, found);
                } else if name.ends_with(".rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    // In two pieces, so that this file is not one of them.
                    if text.contains(concat!("Enter", "AlternateScreen")) {
                        assert!(text.contains("Lang"), "{name} speaks one language");
                        found.push(name);
                    }
                }
            }
        }
        let mut found = Vec::new();
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        walk(&here.join("src"), &mut found);
        assert!(found.len() >= 8, "{found:?}");
    }
}
