[English](../settings.md)

# Ayarlar

KOVAN'ın size ait tek bir küçük dosyası vardır; orada [neler yapabileceği](#kovan-neler-yapabilir) yazar. Geri kalan her şey için aşağıdaki değişkenleri bir komut başlarken okur, kendi işaretlerini de tmux'ta tutar. [Belge haritası](wiki/README.md) bu sayfanın İngilizcesindeki adları programla karşılaştırır: orada eksik bir ayar testi düşürür. Ayarların açıklamalarını ise programı yazanlar okuyup denetledi.

## Her gün için

| Değişken | Değerler | Neyi değiştirir? |
| --- | --- | --- |
| `KOVAN_LANGUAGE` | `en`, `tr` | Ekranların dilini; [`kovan language`](cli.md#dil) ile yaptığınız kalıcı seçimin önüne geçer. İkisi de yoksa, sisteminiz başka bir dilde olsa da ekranlar İngilizcedir. JSON iki dilde de aynıdır |
| `KOVAN_CHECKPOINTS` | `off` | Bununla açılan kenar çubuğu [düzeni kendiliğinden kaydetmez](wiki/checkpoint.md). Elle kaydetme yine çalışır |
| `KOVAN_HANDOFF_EXPIRE_HOURS` | `1` ile `8760` arası, yoksa 72 | Açık bir [devir](wiki/handoff.md) bu kadar saat sonra kabul edilemez. Geçmişte kalır |
| `NO_COLOR` | boş olmayan herhangi bir değer | Bütün ekranları renksiz yapar |

## KOVAN neler yapabilir?

`kovan settings` üç anahtarı, `worktrees`, `links` ve `clipboard`, ve her birine kimin karar verdiğini gösterir. Hepsi `forbidden` (yasak) ile başlar. İlk ikisinin neye izin verdiğini [çalışma ağaçları sayfası](worktrees.md) anlatır; üçüncüsü [bir panelde kopyalanan metnin](cli.md#ayarlar) onu gösteren terminale ulaşmasına izin verir. `~/.config/kovan/settings.toml` dosyasında dururlar. Dosyanın nasıl okunduğunu ve bilgisayarın sahibinin bunları nasıl kilitlediğini [komutun sayfası](cli.md#ayarlar) anlatır.

| Değişken | Değerler | Neyi değiştirir? |
| --- | --- | --- |
| `KOVAN_WORKTREES`, `KOVAN_LINKS`, `KOVAN_CLIPBOARD` | `forbidden` | Bu değişkenle çalışan her şey için yasaklar. Hiçbir zaman izin veremez: başka her söz de yasaklar ve `kovan settings` bunu söyler |

`kovan settings` ayrıca [Flow](flow.md) için otomatik uyandırma ayarını ve nedenini gösterir. Yalnız bilgisayar sahibi `[flow]` altında `auto_wake` ayarını açabilir. Bu sürüm kimseyi otomatik uyandırmaz.

## Masa ve başka bilgisayarlar için

| Değişken | Değerler | Neyi değiştirir? |
| --- | --- | --- |
| `KOVAN_DESK_TITLE` | en çok 40 karakterlik metin | Bir [masanın](desk.md) pencere başlığının ilk bölümünü; penceresini başlığından arayan bir başlatıcı için |
| `KOVAN_SSH_CONFIG` | tam yol | [Makineler dosyasındaki](machines.md) bilgisayarlar için KOVAN'ın `ssh -F` ile verdiği SSH ayar dosyasını. `kovan remote` bunu okumaz. Başkasının gönderdiği bir dosyayı asla kullanmayın. Bulunduğunuz klasördeki ya da deponun içindeki dosyayı KOVAN kabul etmez. Ev klasörünüz bir depoysa bu kural, doğrudan orada dururken de geçerlidir |
| `KOVAN_ACTIVITY_FILE` | tam yol | Bir programınızın [arka plandaki işleri](cli.md#etkinlik-dosyası) bildirdiği dosyayı. Bu dosya verilince her sunucu yönetilen sayılır: `kovan desk --interactive` reddedilir ve dosyada adı geçmeyen, boşta duran bir ajan BELİRSİZ görünür. [Daha fazlası](troubleshooting.md) |
| `KOVAN_ASK_BY_PROGRAM` | herhangi bir değer | KOVAN bir tmux sunucusuna sorularını soketinden kendisi sorar. Bu verilirse her soru için bir tmux istemcisi başlatır; 0.9.0-alpha.10'dan önceki sürümler böyle yapardı. Karşılaştırmak için, ya da KOVAN ile çekirdeği arasında başka bir şey durduğunda |

## Dosyalar nereye yazılır?

| Değişken | Verilmezse | Orada ne durur? |
| --- | --- | --- |
| `KOVAN_STATE_HOME` | sonraki satırdaki klasörün içinde `kovan/` | Aynı dosyalar, ama doğrudan bu klasörde ve yalnız KOVAN için. Sizinkinin yanında kendi KOVAN'ını çalıştıran bir program içindir: altındaki kabukların `XDG_STATE_HOME` değeri değişmez. Tam yol olmalıdır: KOVAN boş ya da göreli bir değeri reddeder ve hiçbir yere yazmaz |
| `KOVAN_SERVER_SOCKET` | `kovan` adlı sunucu | KOVAN'ın başlattığı ve kendi saydığı sunucunun soketi; `kovan launch` için de geçerlidir. Sizinkinin yanında kendi KOVAN'ını çalıştıran bir program içindir: içindeki kabuklar için `TMUX_TMPDIR` değerini değiştirmesi gerekmez. Sizin olan ve başkasının yazamadığı bir klasörde, tam yol olmalıdır; başka her değer reddedilir. `kovan check-up --json` bu değişkeni ve bir üsttekini `places` içinde sayar: saymayan bir KOVAN, haber vermeden sizin kendi sunucunuza giderdi |
| `XDG_STATE_HOME` | `~/.local/state` | `kovan/`: devir defteri, kayıt noktaları, Flow'un adımları ve üstlenmeleri, açık görünümlerin listesi. Tam yol olmalıdır, değilse yok sayılır |
| `XDG_RUNTIME_DIR` | `~/.cache` | `kovan/`: iki başlatma birbirine girmesin diye kilit yerine geçen boş klasörler. Tam yol olmalıdır, değilse yok sayılır |
| `CLAUDE_CONFIG_DIR` | `~/.claude` | Hiçbir şey. Claude Code'un kendi değişkenidir: KOVAN bir panelde hangi konuşmanın açık olduğunu, [onu geri getirmek için](workspace-recovery.md#bir-ajanı-geri-getirin) oradan okur. Tam yol olmalıdır, değilse yok sayılır |
| `CODEX_HOME` | `~/.codex` | Hiçbir şey. Codex’in kendi değişkenidir: KOVAN bir Codex konuşmasını, [geri getirmek için](workspace-recovery.md#bir-ajanı-geri-getirin) yalnızca oradan alır |
| `TMUX_TMPDIR` | `/tmp` | tmux'un bir ayarı: soketlerinin klasörü, `tmux-UID/AD`. KOVAN, `-L AD` ile verilen [sunucuyu](wiki/server.md) orada arar. Klasör yerinde olmalı: KOVAN silinmiş bir klasörü ve boş bir değeri kabul etmez. tmux tek başına o zaman haber vermeden `/tmp` klasörünü, yani başka bir sunucuyu alır |

## Kurarken ya da derlerken

| Değişken | Kim okur? | Neyi değiştirir? |
| --- | --- | --- |
| `KOVAN_PREFIX` | kurulum betikleri | KOVAN'ın [kurulacağı](install.md) yeri. Tam yol olmalıdır; verilmezse `~/.local` |
| `KOVAN_ARCHIVE_DIR` | bir sürümün kurulum betiği ve `kovan update` | İnternetsiz bir bilgisayar için, indirilmiş dosyaların durduğu klasörü |
| `KOVAN_BUILD_REVISION`, `KOVAN_BUILD_ID` | derleyici | `kovan --version` çıktısında numaradan sonra yazanı |

## Programın yanındaki dosyalar

`lib/kovan` içindeki üç dosya gündelik kullanım için değil, kurulumun sahibi içindir ve başlangıçta hiçbiri yoktur: `activity.toml` ([arka plandaki işler](cli.md#etkinlik-dosyası)), `operator.toml` ([yönetilen tek bir sunucu için klavye](../desk.md#local-operator-keyboard)) ve `machine-operator.toml` ([aynısı, iki bilgisayar arasında](../machines.md#an-operator-desk-across-two-hosts)).

## Panel seçenekleri

KOVAN'ın tmux'ta tuttuğu işaretlerdir. Kullandığınız KOVAN ile gelen tmux'u kullanın. `kovan doctor` çalıştırın; `kovan` sözü başka bir kopyayı açıyorsa programın tam yolunu yazın. Sonunda `Runtime ready` görürseniz **Core** yanındaki yol o tmux'tur. Yolun tamamını tırnakların arasına yazın, her terminalde bir kez. Sonra bir işarete bakın:

```sh
core="/home/siz/.local/lib/kovan/tmux"
"$core" -L kovan show-options -p -t %0
```

Sunucuyu bu yol değil, burada da tabloda da `-L kovan` belirler.

**Sizin yazabilecekleriniz**, örneğin ajanı başlatan kendi betiğinizden:

| Seçenek | Ne söyler? |
| --- | --- |
| `@kovan-agent` | Burada hangi ajan çalışıyor: `claude`, `codex` ve benzerleri. KOVAN'ın kendi gördüğünün önüne geçer; `kovan launch` da bunu yazar |
| `@kovan-name` | Listelerin bu panel için gösterdiği ad |
| `@kovan-window-sidebar` | Yeni pencerelerde kenar çubuğunun kendiliğinden açılmasını önlemek için `"$core" -L kovan set-option -t SESSION @kovan-window-sidebar off` komutunu çalıştırın. Güncellemeden sonra `kovan start SESSION` komutunu yeniden çalıştırın. KOVAN kendi kancasını aynı sırada yeniler. Yeni oturumlarda ve kancası olmayan eski oturumlarda `after-new-window[5682]` kullanılır. Kişisel ve devralınan kancalar olduğu gibi kalır. |
| `@kovan-sidebar-width` | Oturumun kenar çubuğu genişliğini sütun cinsinden ayarlayın. Örneğin `"$core" -L kovan set-option -t OTURUM @kovan-sidebar-width 30`. 12 ile 65535 arasında bir tam sayı kullanın. Değer yoksa veya geçersizse üst sınır 26 sütundur. Kenar çubuğu yer elverdiğinde pencerenin en çok %40’ını kaplar. KOVAN bu ayarı açılışta ve standart iki panelli pencereyi yeniden boyutlandırırken uygular. Ayırıcıyı sürükleyerek seçtiğiniz genişlik, pencerenin genişliği değişene kadar korunur. Örneğin 183 sütunluk bir pencerede 300 sütun isterseniz kenar çubuğu 73 sütun olur. Sıfırlamak için `"$core" -L kovan set-option -u -t OTURUM @kovan-sidebar-width` komutunu çalıştırın |

Güncellemeden sonra `kovan open --all` geçerli sunucudaki tüm KOVAN pencerelerini denetler. tmux dışındaysanız `kovan` adlı sunucuyu kullanır. Sunucuyu seçmek için `open` önüne `-L AD` ya da `-S YOL` ekleyin. Tek oturumla sınırlamak için `open` önüne `-t OTURUM` ekleyin.

Başka bir kopyayla çalışan kenar çubuklarını genişliklerini ve odağı koruyarak yerinde yeniler. `@kovan-window-sidebar` değeri `off` ise mevcut kenar çubuklarını yeniler ama yenisini açmaz. Sayılar pencere başınadır. Seçim dışındaki bir oturumla paylaşılan pencereler sayılmaz. Tek başına `kovan open` yalnızca geçerli pencerede eksik kenar çubuğunu açar.

Komut, hangi programın çalıştığını doğrulayamadığı kenar çubuğuna dokunmaz. Birinin görüntülediği pencerede klavye odağı eski kenar çubuğundaysa onu da atlar. Aramanızı bitirin, odağı çalıştığınız panele taşıyın ve `kovan open --all` komutunu yeniden çalıştırın.

**KOVAN'ın yazdıkları.** İsterseniz okuyun; değiştirmek için elle yazmayın, yanındaki komutu kullanın:

| Seçenek | Ne tutar? | Komut |
| --- | --- | --- |
| `@kovan-task`, `@kovan-lane` | [Panodaki](wiki/board.md) başlık ve sütun | `kovan task`, `kovan lane` |
| `@kovan-report`, `@kovan-report-owner` | Bir programın bildirdiği durum ve o programın adı | `kovan report` |
| `@kovan-hook`, `@kovan-timeline` | [Ajanın kendi kancalarının](live-events.md) söyledikleri | `kovan hook` |
| `@kovan-counted` | Claude Code’un arka plan görevlerini listelediği `Stop` olayının zamanı. Bilgisayarın açılışından itibaren milisaniye olarak ölçülür. Liste yoksa, boşsa veya geçersizse sıfırdır. | `kovan hook` |
| `@kovan-begun`, `@kovan-begun-home` | Başka bir bilgisayardaki pencerenin bu kabuğu açarken verdiği ID ve kabuğun onun yerine ev klasöründe durduğu | `kovan machine-begin` |
| `@kovan-sidebar`, `@kovan-session` | Bu panel bir kenar çubuğudur; bu oturum KOVAN'ındır | `kovan open`, `kovan start` |
| `@kovan-sidebar-pid` | Kenar çubuğunun süreç kimliği. Panelde başka bir program başladığında eski kenar çubuğu işareti bu programı gizlemez. | `kovan open`, `kovan start` |
| `@kovan-unsaved` | Bu oturumun düzeni neden kaydedilmiyor | `kovan checkpoints` |
| `@kovan-answered` | Bir görünümün bu ajanın sorusuna verdiği son rakam: hangi soru, bölmenin o ana dek ne yazdığı, ne zaman | `kovan machine-join … --answer` |
| `@kovan-saying` | `kovan say` ile bu panele bir metin gönderiliyor: o gönderimin rastgele sözcüğü ve başladığı an. Gönderim bitince kalkar, yarım dakikadan sonra sayılmaz | `kovan say` |
| `@kovan-ends` | Bu oturumun programları nasıl bitti: `seen`, birini bir sinyal bitirdiyse `lost` | yok |
| `@kovan-sample`, `@kovan-ending` | Örneğin bir paneli; kapanmakta olan bir örnek | `kovan demo` |
| `@kovan-rang` | Bu pencerenin zili kaç kez çaldı; KOVAN'ın başlattığı sunucuda `alert-bell[5682]` kancası sayar | yok |
| `@kovan-copied`, `@kovan-copies` | `clipboard` açıkken KOVAN'ın başlattığı sunucuda bu panelin ve bütün panellerin toplam kaç kez kopyaladığı; `pane-set-clipboard[5682]` kancası sayar | yok |
| `@kovan-copied-as` | Bu panelin son kopyasının tmux tamponu; aynı kanca yazar | yok |
| `@kovan-look` | Bu paneli gösteren pencerenin renkleri, `#yazı,#zemin`; `--look` ile açılan görünüm yazar. KOVAN ile gelen tmux, renklerini soran programa bağlı bir terminal kendi rengini bilmiyorsa bunlarla yanıt verir | yok |
| `@kovan-title` | Bir masanın pencere başlığı, masanın kendi sunucusunda | `kovan desk` |

<!-- en: d797e3097a56 -->
