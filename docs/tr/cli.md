[KOVAN](../../README.tr.md) / [Belgeler](README.md) / [English](../cli.md)

# Komut başvurusu

Bu sayfa KOVAN 0.9.0-alpha.26 sürümünde `kovan --help` çıktısındaki tüm komutları, alt komutların yardım ekranlarını (`kovan flow --help`, `kovan inbox --help`, `kovan review --help`) ve KOVAN’ın kendi çalıştırdığı iç komutları açıklar. JSON alanları için [json-api.md](json-api.md), süreçlerin birlikte nasıl çalıştığı için [architecture.md (İngilizce)](../architecture.md) sayfasına bakın.

Yazım: köşeli ayraç isteğe bağlı bölümü, `A | B` ikisinden birini gösterir. Büyük harfli sözcüklerin yerine kendi değerinizi yazarsınız. `%ID`, `%5` gibi bir tmux panel kimliğidir. Kutulardaki yardım metinleri ve hata iletileri, programın İngilizce yazdığı biçimdedir.

## Genel biçim

Bir ajan programının yalnızca okunan görüntüsü için `claude agents --json` çıktısını `kovan observe claude` komutuna bağlayın ya da tek bir App Server bildirimini `kovan observe codex` komutuna gönderin. Ortak biçim için programın adından önce `--v2` ekleyin. `kovan observe --catalog`, herkese açık durumları ve istedikleri kanıtı listeler. `kovan observe --replay claude|codex`, çağıranın bağladığı tek bir olay geçmişini denetler. `kovan observe --timeline SOURCE`, tek bir konunun sıralı örneklerini okur; kaynaklar `kovan`, `herdr`, `orca`, `ruflo`, `ruflo-task` ve `t3`. Bkz. [yirmi etiketin haritası ve yeniden oynatma örneği (İngilizce)](../agent-state-v2.md).

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] VERB [ARGS...]
```

Sıra sabittir: önce sunucu seçimi, sonra `-t`, sonra komut. Başka bir yere yazılan seçenek sıradan bir değer olarak okunur ve çoğu zaman kullanım hatasıyla biter.

| Seçenek | Anlamı |
| --- | --- |
| `-L NAME` | KOVAN'ın kendi tmux çekirdeğiyle, `NAME` adlı tmux sunucusunu kullanır. |
| `-S SOCKET` | `SOCKET` yolundaki tmux sunucusunu kullanır. Yol tam olmalı, klasörü size ait olmalı ve grup ya da başkaları için yazma izni bulunmamalı; var olan soket de sizin olmalıdır. Henüz olmayan bir yol kabul edilir (ilk başlatma, çevrimdışı `history`). |
| `-t SESSION` | Tek bir oturumu tam adıyla seçer. `list`, `preview`, `open`, `next`, `desk`, `board`, `task`, `lane`, `wait`, `inbox`, `handoff`, `accept`, `cancel`, `restore`, `save-workspace` ve `history` komutlarından önce kabul edilir. |

Oturum adları, bilgisayar etiketleri, proje adları, çalışan adları, beceriler, görev ve istek kimlikleri aynı kurala uyar: 1–48 ASCII harf, rakam, `_` ya da `-`; `-` ile başlayamaz.

`-t` nasıl çözülür: `wait` ve `history` için KOVAN, aramadan doğrudan tam adı (`=NAME:`) hedefler. Öteki bütün komutlarda seçilen sunucudaki oturumları listeler ve tam o adda bir oturum yoksa `target session not found` ile biter.

`-L` ya da `-S` olmadan, tmux içinde çalıştırılan komut kendisini çağıran panele (`$TMUX_PANE`) bağlanır. tmux dışında, çekirdeğin varsayılan sunucusuyla konuşur.

KOVAN, `PATH` üzerinde `tmux` aramaz. Her sorgu çekirdeği `-u` ile çalıştırır; bu yüzden tmux çıktısı dil ayarından bağımsız olarak UTF-8'dir. Kullandığı çekirdek, programın yanına kurulmuş olandır (`bin/kovan` için `../lib/kovan/tmux`, değilse programın yanındaki ya da üstündeki `core/tmux`). [`kovan update`](#güncelleme) ile gelen bir sürümün kendi tmux'u vardır: `../lib/kovan/tmux-SÜRÜM`. O eksikse KOVAN bunu söyler ve yerine başkasını almaz.

### Çıkış kodları

| Kod | Anlamı |
| ---: | --- |
| 0 | Başarılı. |
| 1 | Herhangi bir hata. İleti standart hataya `kovan: MESSAGE` olarak yazılır. Bilinmeyen komut adıyla söylenir; yakın bir komut varsa o da yazılır. Yanlış biçimde verilen değerler, o komutun kullanımını yazdırır. İkisi de yardımın tamamını yazmaz. |
| 124 | `wait` ve `launch --wait`: istenen durum görülmeden süre doldu. |

Bazı komutlar eksiksiz bir rapor yazar *ve ardından*, raporun bir bölümünün eksik olduğunu bildirmek için 1 ile biter: `inbox` (eksik), `machines` (bir bilgisayara ulaşılamadı) ve `fleet` (eksik bir anlık görüntü). İçeriğe güvenmeden önce her zaman çıkış koduna bakın.

Her tmux sorgusunun 3 saniyelik bir sınırı vardır. Bir şey oluşturan ya da değiştiren `start`, `launch` ve `task` gibi komutlarda, standart hata bir terminalse `list`, `inbox`, `checkpoints` ve `board --print` komutlarında da sınır 10 saniyedir; böylece insan bekler, betik erken haber alır. Bir ajanın ekranı her durumda 3 saniyede okunmalıdır. Süre dolunca komut `the tmux server did not answer in time` ile biter.

## Komut dizini

| Komut | Ne için? | Programların okuyacağı çıktı |
| --- | --- | --- |
| *(yok)* | tmux dışında Home, içinde kenar çubuğu | — |
| `home` | Çalışma alanı seçici | `home --groups FILE --json` |
| `desk` | Bağlanmadan izleme. Kişisel sunucuda canlı terminal için `--interactive` | — |
| `desk --clients` | Şu an bir sunucuya kaç terminalin bağlı olduğu | — |
| `desk --machines` | Ayarlanmış bilgisayarlar için tek liste | — |
| `start`, `demo` | Yönetilen bir oturum oluşturma ya da sürdürme | — |
| `open`, `next` | Kenar çubuğu ekleme, ilgi bekleyen bir sonraki panele geçme | — |
| `list` | Tek bir oturumun panelleri | her zaman JSON |
| `snapshot` | Bir sunucudaki her panelin kimliği, durumu, nedeni ve okunma zamanı | her zaman JSON |
| `timeline` | Bir ajanın başladığından beri yaptıkları, kendi kancalarından | her zaman JSON |
| `question` | Bir ajanın şu anda sorduğu, ekranında durduğu gibi | her zaman JSON |
| `preview` | Bir panelin son satırlarını okuma | `--json` zorunlu |
| `classify` | Standart girdiden okunan ekranı sınıflandırma ya da içindeki soruyu alma | her zaman JSON |
| `report` | Çağıran panel için 30 saniyelik durum bildirme | — |
| `board`, `task`, `lane` | Yerel görev panosu ve panel bilgileri | — |
| `wait` | Bir panelin durumunu bekleme | `--json` |
| `inbox` | İlgi bekleyenler ve bekleyen devirler (dört saat ve daha eski devirler için `--stale`) | `--json` |
| `handoff`, `accept`, `cancel`, `restore`, `history` | Yerel devir defteri | `--json` |
| `fleet` | Kaydedilmiş gelen kutularını birleştirme | metin ya da `--html` |
| `machines`, `roster` | Ayarlanmış bilgisayarların canlı listesi, isteğe bağlı kadro (`--local` kayıtsız yerel ajan pencerelerini ekler) | `--json` |
| `transfer` | Bilgisayarlar arasında görev önerme | her zaman JSON |
| `flow` | Kişisel görev kuyruğu | JSON (`desk`, `watch`, `serve` dışında) |
| `review`, `browse`, `remote` | İsteğe bağlı git/GitHub, WebKit ve SSH yardımcıları | — |
| `worktrees` | [Çalışma ağaçları](worktrees.md): listeler, birini kaldırır | `--json` |
| `modules` | Hangi modülleri eklediğiniz ve her birinin cevap verip vermediği | `--json` gerekli |
| `settings` | KOVAN'ın neler yapabileceği ve buna kimin karar verdiği | `--json` |
| `update` | Bu kurulum için en yeni imzalı sürüm ve geri dönüş | — |
| `--version`, `-V`, `--help`, `-h`, `help` | Sürüm ve yardım | — |
| `COMMAND --help`, `COMMAND -h` | O komutun genel yardımdaki kullanım satırları, kod 0. `demo`, `inbox`, `flow`, `machines`, `review` ve `doctor` kendi yardımlarını yazar | — |

---

## Oturumlar ve gezinme

### `kovan` (komutsuz)

```text
kovan
kovan -L NAME | -S SOCKET
```

- tmux içinde (`$TMUX_PANE` varsa ve `-L`/`-S` yoksa): `open` ile aynı.
- tmux dışında, sunucu seçeneği yoksa: `home` ile aynı.
- `-L` ya da `-S` ile, komut yoksa: `start` ile aynı (`main` oturumu, bağlanarak).

Örnek: `kovan`

### `home`

```text
kovan home
kovan [-L NAME | -S SOCKET] home --groups FILE [--json]
```

Yerel oturumlar ve paneller için önizlemeli, etkileşimli seçici. Home, paylaşılan sunucular için her genişlikte izleme görünümü açar. `kovan` ve `kovan-demo` sunucuları, soketlerini bir etkinlik dosyası yönetmiyorsa doğrudan yazmaya açılır.

`--groups FILE`, en çok 256 KiB'lik bir TOML dosyasıdır:

```toml
[[group]]
name = "Belgeler"      # benzersiz, dolu, denetim karakteri içermez
session = "studio"     # tmux oturumunun tam adı
windows = ["docs"]     # isteğe bağlı; gösterim sırasıyla pencere adları
```

Bir grubun almadığı paneller sonda, kendi oturum adlarının altında listelenir.

`--json`, gruplanmış listeyi bir kez yazıp çıkar: `{group, session, panes, unavailable}` nesnelerinden oluşan bir dizi; her panel `list` biçimindedir. Bu seçenek en sonda olmalıdır.

Örnek: `kovan home --groups workspaces.toml --json`

### `desk`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] desk [--groups FILE]
kovan [-L NAME | -S SOCKET] [-t SESSION] desk --interactive [--groups FILE]
kovan -S SOCKET desk --groups FILE --monitor
```

tmux dışında çalıştırın. Varsayılan kaynak `default` sunucusudur. `-t` verilirse etkileşimli kipte başlangıç paneli o oturumdan gelir.

- **Varsayılan izleme.** Kaynağa hiçbir istemci bağlanmaz. **/** ile arayın, **q** ile çıkın. **Enter** hiçbir zaman girdi göndermez.
- **Etkileşimli düzen.** En az 60 sütun bırakın. **F9** listeye, **F10** terminale geçer.
- **`--interactive`** seçili paneli gösterir. **F9** ve ardından **w** ile pencerenin tamamını `ignore-size` ile açabilir veya tek panele dönebilirsiniz. Kaynak soketi bir [etkinlik dosyası](#etkinlik-ve-yalnızca-okunan-masa) yönetiyorsa `Managed desks are read-only. Use the authorized input client.` ile reddedilir. Yalnızca kişisel bir sunucuda kullanın.
- **`--monitor`**, `-S` ve `--groups` ister ve her zaman yalnızca listeyi gösterir. Hiçbir zaman bağlanmaz, 60 sütun istemez ve masa kilidi almaz.

Bir tmux sunucusu ve kullanıcı için tek masa olur: masa çalışırken `$XDG_RUNTIME_DIR/kovan/desk-PID` (ya da `~/.cache/kovan/desk-PID`; PID, kaynak sunucununkidir) kilit klasörü tutulur. İkinci bir masa `A KOVAN desk is already open for this server` ile biter.

**Pencere başlığı.** Etkileşimli ve yönetici düzenleri, terminalin pencere başlığını sağda görünen panelin adıyla `KOVAN • Desk — GROUP / PANE` yapar. Başlık açık paneli izler. Tam pencerede kaynak istemcinin geçişlerini de izler. Grup ve panel adları yazdırılabilir metne ve 40'ar karaktere indirilir. Panelin kendi başlığı asla aktarılmaz. Masa kapanınca, başlık yığını olan terminallerde önceki başlık geri gelir. Yalnızca listeyi gösteren izleme görünümü başlık koymaz.

**`KOVAN_DESK_TITLE`.** ` — ` işaretinden önceki bölüm sabit bir ön ektir, varsayılanı `KOVAN • Desk`. Etkileşimli ve yönetici düzenlerinde başka bir ön ek için `kovan desk` sürecinde `KOVAN_DESK_TITLE` ortam değişkenini ayarlayın. Değer yazdırılabilir metne ve 40 karaktere indirilir. Boş değer varsayılan demektir.

Masa, başlatıcısının pencereye verdiği başlığı değiştirir; örneğin `gnome-terminal --title` ile verileni. Açık bir masayı, ikincisini başlatmak yerine öne getirmek için pencere başlığından arayan bir başlatıcı, aradığı metni bu yüzden `KOVAN_DESK_TITLE` olarak vermelidir. Yoksa pencerenin adı `KOVAN • Desk — …` olur, eşleşme tutmaz ve ikinci bir başlatma denenir. Panel bölümü değiştiği için yalnızca ön eki eşleştirin.

Bu komut açık masayı öne getirir ya da aynı adla bir masa başlatır:

```sh
wmctrl -a 'KOVAN • Teams' ||
    gnome-terminal --title='KOVAN • Teams' -- env KOVAN_DESK_TITLE='KOVAN • Teams' \
        kovan -S /absolute/path/to/your/socket desk --operator --groups teams.toml
```

Hatalar: `Run desk from a regular terminal outside tmux`, `Widen terminal to 60 columns for desk`, `No live pane. Start a shell first.`, `Exit copy mode first`, `A KOVAN desk is already open for this server`, `Managed desks are read-only. Use the authorized input client.`

Örnek: `kovan -L kovan -t studio desk --groups workspaces.toml`

### `desk --clients`

```text
kovan -S SOCKET desk --clients
kovan -L NAME desk --clients
```

O anda bir tmux sunucusuna bağlı terminalleri sayar: bütün oturumlarda, yalnızca izleyenler de içinde. KOVAN'ın kendi okuyucuları sayılmaz. Sunucuyu belirtin; `-S` ya da `-L` olmadan komut çalışmaz. İlk satır sunucuyu ve saati, ikincisi yanıtı yazar:

| Yanıt | Anlamı | Çıkış kodu |
| --- | --- | --- |
| `Bağlı terminal yok.` (`No terminal clients attached.`) | Sunucu yanıt verdi ve o anda bağlı terminal yok. Orada programlar yine de çalışıyor olabilir | 0 |
| `1 terminal bağlı.` · `3 terminal bağlı.` (`3 terminal clients attached.`) | Bu kadar terminal var; kişi sayısı değildir | 0 |
| `Bu adreste sunucu bulunamadı. Sunucu adını ya da soket yolunu denetleyin.` (`No server found at this address …`) | Bu adda ya da yolda yanıt veren yok | 1 |
| `Bağlı terminal sayısı doğrulanamadı.` (`Could not confirm the number of attached terminal clients.`) | Sunucu yanıtını tamamlamadı. Sayı bilinmiyor; sıfır saymayın. Yeniden deneyin | 1 |

**Sıfır, orada kimsenin yazamayacağı anlamına gelmez.** Tek panel görünümü sayılmaz; o, her tuştan önce izne bakar. Askıya alınmış bir terminal de sayılmaz; geri dönebilir.

Başka bir hata da, örneğin yoldaki dosya soket değilse, 1 ile biter ve sayı vermez. Bir terminal hemen sonra bağlanabilir ya da ayrılabilir.

Örnek: `kovan -L kovan desk --clients`

### `desk --machines`

```text
kovan desk --machines FILE [--mesh]
```

Bir [makineler dosyasındaki](#machines) bilgisayarların hepsi için tek liste. tmux dışında, `-L`, `-S` ya da `-t` olmadan, en az 60 sütunluk bir terminalde çalıştırın. `--mesh`, yalnızca okunan [kadroyu](#roster) ekler. Her `[[machine]]` kaydı başlangıçta yalnızca izler. `input = true` ayarını yalnızca yazmak istediğiniz kişisel bir bilgisayar için yapın. Yönetilen bilgisayarlar etkileşimli bağlanmayı her zaman reddeder.

Örnek: `kovan desk --machines machines.toml --mesh`

### `start`

Bir ajan başlatmak için tmux dışında `kovan launch AGENT DIR [TASK] [--session NAME]` kullanın. `shell`, `codex` ya da `claude` seçin. Yeni oturumu açmak için önizlemede Enter'a basın. `--wait` ile [ajanın başlayıp başlamadığını](workspace-recovery.md#ajanın-başlayıp-başlamadığını-bilin) da söyler. `--worktree [NAME]` ile ajan [kendine ait bir klasör ve dal](worktrees.md) alır. Var olan bir oturumu kaydetmek için `kovan -L SERVER -t SESSION save-workspace NAME`, yeniden kurmak için `kovan -L SERVER recover-workspace NAME NEW_SESSION` kullanın. İki komut da `-L SERVER` yerine `-S SOCKET` kabul eder. Bkz. [başlatma ve kurtarmanın sınırları](workspace-recovery.md).

```text
kovan [-L NAME | -S SOCKET] start [--detach] [NAME]
```

`NAME` oturumunu (varsayılan `main`) oluşturur ya da sürdürür ve ilk penceresinde bir kenar çubuğu açar.

- Sunucu seçeneği yoksa oturum, boş ayarla (`-f /dev/null`) başlayan ayrı `kovan` sunucusunda yaşar. `-L` ya da `-S` ile o sunucuyu ve onun olağan ayarını kullanır.
- Sunucu seçeneği verilmedikçe tmux içinde reddedilir (`already inside tmux; use kovan open in this window`).
- `--detach` yoksa standart girdi de çıktı da terminal olmalıdır. KOVAN sonra oturuma bağlanır.
- Son sunucu gitmiş ve `NAME` düzeni saklanmışsa önce onu [geri getirmeyi önerir](workspace-recovery.md#bir-çökmeden-sonra).
- O anki pencerede kenar çubuğu varken oturumun durum satırı oraya götüren tuşları yazar: `Ctrl-b ←  Sidebar`. Pencerede kenar çubuğu yoksa, ister kapatılmış ister paneli sonlandırılmış olsun, `kovan open  Sidebar` yazar. Kenar çubuğu gelince ipucu kalkar. `kovan start NAME` ile sürdürmek, o anki pencerede kenar çubuğunu yeniden açar. Eski bir oturumun satırı ancak hâlâ KOVAN'ın yazdığı satırsa yenilenir. Değiştirdiğiniz `status-right-length` korunur; ipucu yalnızca bu uzunluk en az 48 hücreyse eklenir. Ölmüş ama ekranda duran bir kenar çubuğu paneli, kenar çubuğu sayılmaz.
- KOVAN'ın oluşturmadığı bir oturumun kullandığı ad `name already in use by an unmanaged session` ile reddedilir. Bütün panelleri kapanmış yönetilen bir oturumu sürdürmek yeni bir kabuk paneli ekler.

`--detach` ile çıktı: `KOVAN session NAME ready`.

Örnek: `kovan start --detach studio`

### `demo`

```text
kovan demo [--detach]
kovan demo --help
```

`kovan-demo` sunucusundaki çevrimdışı `demo` oturumunu başlatır ya da onarır: üç örnek panel (`design-system`, `api-tests`, `release-notes`) ve her pencerede bir kenar çubuğu. Ağ erişimi yoktur, ajan başlatılmaz.

Örnek: `kovan demo --detach`

### `open`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] open
```

Yoksa, o anki (ya da hedeflenen) pencerenin soluna bir kenar çubuğu ekler. tmux dışında ya `-t` verin ya da tek oturumu olan bir sunucu kullanın; yoksa `use -t SESSION or run kovan open inside tmux` ile biter. Aynı andaki başlatmalar `$XDG_RUNTIME_DIR/kovan` (ya da `~/.cache/kovan`) altındaki bir kilitle sıraya girer; en çok 4 saniye beklenir.

Kapatılan kenar çubuğu kendiliğinden açılmaz. **q** ya da **Esc** ile kapatmak, bağlı bir istemcinin tmux ileti satırında `Sidebar closed. Run kovan open to bring it back` yazar. Dışarıdan sonlandırılan bir kenar çubuğu bu iletiyi gösteremez. `kovan start` ile yapılan oturumlar onun yerine durum satırındaki ipucunu tutar.

Örnek: `kovan -L kovan -t studio open`

### `next`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] next
```

Etkin panelden sonra gelen ve `blocked` durumunda olan ilk panele geçer. Yoksa `done` durumundaki bir sonraki panele geçer. O da yoksa `No other pane needs attention.` yazar ve 0 ile biter. Geçmek, seçili paneli ve pencereyi değiştirir; hiçbir panele yazmaz.

Örnek: `kovan next`

### `list`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] list
```

Tek bir oturumun kenar çubuğu dışındaki panellerini tek bir JSON dizisi olarak yazar (`--json` seçeneği yoktur). Her öğede `id`, `name`, `window`, `agent`, `kind`, `state`, `detail`, `active`, `task`, `lane` ve etkinlik alanları `pane_state`, `codename`, `job_count`, `activity_status`, `activity_observed_at`, `state_source`, `state_reason` bulunur. Bkz. [json-api.md](json-api.md#list) ve [etkinlik ve yalnızca okunan masa](#etkinlik-ve-yalnızca-okunan-masa).

```sh
$ kovan -L kovan -t studio list
[{"pane_state":"unknown","codename":null,"job_count":null,"activity_status":"disabled","activity_observed_at":null,"state_source":"pane","state_reason":"terminal process","id":"%0","name":"bash %0","window":"0 work","agent":null,"kind":"terminal","state":"unknown","detail":"terminal process","active":true,"task":"","lane":""}]
```

### `snapshot`

```text
kovan [-L NAME | -S SOCKET] snapshot [--names] [--clients] [--views] [--operator] [--follow]
```

Varsa isteğe bağlı `host` alanı, bağlantılar ve sunucu yeniden başlatmaları arasında bilgisayarları ayırmaya yardım eder. Yönetici görüntüleri de, izin tek oturumla sınırlı olsa bile aynı ipucunu içerir. Alan yoksa bu okuma için bilgisayar bilinmiyordur; bilgisayarın değiştiği anlamına gelmez. Kopyalanmış bilgisayarlar KOVAN'a özgü ipucunu paylaşabilir ve uzak bir uç yalan söyleyebilir. SSH anahtarlarını denetlemeyi sürdürün.

Canlı terminallerin yanında ajan durumlarını çizen bir istemci için, sunucunun tamamını anlatan sürümlü tek bir JSON nesnesi yazar. Her panel tam kimliğini (sunucu, oturum, pencere, panel ve ajanın süreci), nedeniyle birlikte durumunu, okunma zamanını ve kanıtın yaşını taşır; hepsi tek geçişten gelir. Hiçbir şeyi değiştirmez. `--names`, içinde her metin bulunabilen oturum, pencere ve panel etiketlerini, her panelin klasörünün son parçasını ve öndeki programın adını ekler; görev başlığı, bildirim metni, ekran satırı, yolun tamamı ya da bir komutun sözleri hiçbir zaman yer almaz. Çıktı her zaman JSON'dur, `--json` de kabul edilir. `-t SESSION` almaz. Başarısızlıkta JSON yazmadan 1 ile biter. [Alanlar](json-api.md#snapshot)

Bağlı bir terminalin o anki panelini, yerel tmux istemcisinin PID'siyle bulmak için `--clients` kullanın. İstemciye uyan satır yoksa bir sonraki eşleşmeye kadar durum göstermeyin. Bu seçenek adları açmaz ve girdiye izin vermez.

Bir insanın görebileceklerini sınırlayan bir [yönetici izni](../machines.md#an-operator-desk-across-two-hosts) varsa `--operator` kullanın. Belgede, `operator-inventory` çıktısındaki gibi yalnızca izin verilen oturumların panelleri ve istemcileri bulunur. Tam bu soket için okunabilir özel bir izin yoksa komut 1 ile biter ve hiçbir şey yazmaz.

### `timeline`

```text
kovan [-L NAME | -S SOCKET] timeline PIN
```

Bir ajanın başladığından beri yaptıklarını; durumu, başlangıcı ve bitişi olan bölümler halinde yazar. Ajanın [kancalarını](live-events.md#açın) ister. Onlar yoksa bütün süre tek bir `unknown` bölümüdür. `PIN`, [`snapshot`](#snapshot) çıktısındaki `pin` alanından gelir: `SERVER.STARTED.SESSION.WINDOW.PANE.PID`. [Alanlar](json-api.md#timeline)

### `question`

```text
kovan [-L NAME | -S SOCKET] question PIN
```

Claude Code ya da Codex'in şu anda gösterdiği soruyu yazar: bir izin, bir seçim ya da başlangıçtaki bir soru; komutu ve seçenekleriyle birlikte. Kanca istemez, yalnızca okur ve yanıt verme yolu yoktur. `PIN`, [`timeline`](#timeline) için olanın aynısıdır. Kopyalama kipi, kaydırılmış bir ajan, okunamayan bir ekran ve bilinen ajanı olmayan bir panel, JSON yazmadan 1 ile biter; çünkü orada bekleyen bir soru olabilir. [Alanlar ve sınırlar](json-api.md#question)

### `find`

```text
kovan [-L NAME | -S SOCKET] find PIN [--follow-pane] [--operator]
```

Panelin yazdığı her şeyi gösteren ve içinde arayan bir sayfa. Bir terminal ister. `PIN`, [`timeline`](#timeline) için olanın aynısıdır. Satırları tmux'tan ister, panele tuş göndermez. `--follow-pane` yoksa panelde başka bir program çalışmaya başlayınca okumayı bırakır. [Kendine ait bir görüntünün](machines.md) kuralları geçerlidir: pencerede tek çalışma paneli, kopyalama kipi yok, `synchronize-panes` yok. Yönetilen bir sunucuda, [`machine-join`](machines.md) gibi, `--operator` ve oturumu adıyla sayan bir izin dosyası ister. [Tuşları](wiki/find.md)

### `name`

```text
kovan [-L NAME | -S SOCKET] name PIN TEXT [--operator]
kovan [-L NAME | -S SOCKET] name PIN --clear [--operator]
kovan [-L NAME | -S SOCKET] name PIN --input BYTES [--operator]
```

`name` ile bir panele ad verebilirsiniz. Böylece aynı klasörde çalışan altı ajanı birbirinden ayırt edebilirsiniz. Bu ad kenar çubuğunda, masada, [`list`](#list) ve `snapshot --names` çıktılarında görünür. `PIN`, [`timeline`](#timeline) komutundakiyle aynıdır. tmux sunucusu adı panelin `@kovan-name` seçeneğinde saklar. Panel taşındığında ad da onunla taşınır. Paneldeki programa hiçbir şey gönderilmez. Ad en çok 64 karakter olabilir. Denetim karakteri veya yazı yönünü değiştiren bir işaret içeremez ve `;` ile bitemez. Ad geçersizse komut nedenini bildirir, önceki adı korur ve 1 koduyla çıkar. Panel kapanmışsa ya da panelde başka bir süreç başlatılmışsa komut yine reddedilir. Yönetilen bir sunucuda [`machine-join`](machines.md) komutunda olduğu gibi `--operator` gerekir. İzin dosyasında oturumun adı ve `keyboard = true` ayarı bulunmalıdır.

`--input` seçeneğiyle ad standart girdiden okunur. Böylece ad işlem listesinde görünmez ve aradaki kabuk tarafından yorumlanmaz. `BYTES` adın bayt cinsinden uzunluğudur ve 1 ile 256 arasında olmalıdır. Bir bayt bile eksik veya fazlaysa ya da girdi 5 saniye içinde sona ermezse önceki ad korunur.

### `say`

```sh
kovan say PIN --agent PID.STARTED --input BYTES [--look] [--operator]
```

Bir ajana tek bir metin gönderir. Ajandan emin olana kadar hiçbir şey yazmaz. İlk bayttan sonra yeniden denemez; neyi bildiğini, neyi bilmediğini söyler. Karşısında bir insan olan programlar içindir, `kovan --help` henüz listelemez. PIN ve ajanın kendi süreci [`snapshot`](#snapshot) çıktısından alınır. Metin girdiden okunur: tek satır, en çok 800 harf. Harfler Claude Code'un saydığı gibi (UTF-16) sayılır, bir emoji iki ya da daha fazla eder. `/`, `!`, `#`, `&` ya da `?` ile başlayan metin reddedilir. Son sözcüğü `@` ya da `$` ile başlayan veya ters eğik çizgiyle biten metin de reddedilir: ajan bunları komut, seçim ya da yeni satır sayabilir.

KOVAN ajana 1,5 saniye arayla iki kez bakar. Ajan ikisinde de boşta ve yazı kutusu boşsa `{"said":"ready","go":"WORD"}` gelir. Bir saniye içinde girdiden `go WORD MS` satırı beklenir. WORD her seferinde yenidir. MS, çağıranın ölçtüğü gidiş dönüş süresidir, en çok iki saniyesi eklenir. Metin tek bir yapıştırma olarak gider. Enter ancak kutuda bir süre yalnız bu metin durduktan sonra gider. tmux ikisini de panel KOVAN'ın son bakışından beri hiçbir şey yazmadıysa kabul eder.

| Yanıt | Anlamı |
| --- | --- |
| `{"said":"sent"}` | Metin kutuda göründü, Enter gitti, kutu yeniden boş |
| `{"said":"not_sent","why":...}` | Tek bir bayt yazılmadı. `why` ajan için `gone`, `not_allowed`, `other_send`, `late`, `closed`, `scrolled`, `asks`, `works`, `mode`, `no_box`, `text` ya da `no_room`; metin için `nothing`, `lines`, `signs`, `long`, `command`, `list` ya da `backslash` olur |
| `{"said":"unknown","typed":"text"}` | Metin kutuda duruyor olabilir, Enter gitmedi. Orada yazmadan önce bakın |
| `{"said":"unknown","typed":"all"}` | Enter gitti ya da gitmiş olabilir, sonucunu kimse bilemiyor. Yeniden göndermeden önce bakın |

Bağlantı `go` satırından sonra yanıtsız biterse bunu `"typed":"all"` sayın. `--look` ile yalnız bakar: `ready` ya da `not_sent` der, `go` beklemez, hiçbir şey yazmaz.

Claude Code ve Codex kutularını tanır. ssh, docker, sudo ya da tmux gibi başka bir terminali gösteren bir programın ardındaki ajana, panelde onun etiketi olsa bile buradan yazmaz; yanıt `gone` olur. Başka bir bilgisayardaki ajana oradaki KOVAN yazar. Göremedikleri: ajanın KOVAN'ın son bakışı ile Enter arasındaki anda açtığı bir soru ve o anda birinin yazdığı bir harf. Ekranda hiçbir şey değiştirmeyen ya da uzak bir pencereden hâlâ yolda olan bir tuş hiç görülmez. Claude Code'da vim tuşlarının NORMAL kipini de göremez: iki denememizde de metin orada bütün olarak gitti, ama buna söz vermiyoruz. Ajan yapıştırmanın ortasında kapanırsa ardındaki kabukta satırın bir parçası Enter'sız kalabilir. Her saniye kendiliğinden ekran çizen bir ajana hiç yazılmaz.

### `preview`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] preview %ID --json [--lines N]
```

[list](#list) çıktısından bir panel kimliği kullanın. Varsayılan olarak en çok 40 mantıksal satır okunur; `--lines` ile 1–500 arasında bir sayı verebilirsiniz. Önizleme ekran geçmişini ve hassas terminal çıktısını içerebilir. Odağı ve kopyalama kipini değiştirmez, tuş göndermez. Bulunamayan panel, kenar çubuğu ya da seçilen oturumun dışındaki panel, JSON yazmadan 1 ile biter. Bkz. [JSON alanları](json-api.md#preview).

### `classify`

```text
kovan classify --agent NAME [--title TITLE]
kovan classify --agent NAME --question
```

Standart girdiden görünen bir ekranı (UTF-8, en çok 1 MiB) okur ve yerleşik algılama kurallarıyla `{"state": ..., "detail": ...}` yazar. `NAME`; `claude`, `codex` ya da `gemini` gibi bir ajan adı veya kısa adıdır. Bilinmeyen ajan `unknown`/`unknown_agent` verir. Seçeneklerin sırası sabittir.

```sh
$ printf 'Allow command?\n' | kovan classify --agent codex
{"detail":"live_strong_blocker","state":"blocked"}
```

`--question` ile o ekrandaki [soruyu](json-api.md#question) ya da `null` yazar. Bilinmeyen ajan ve konuşmanın eski bir bölümünü gösteren ekran 1 ile biter. Claude Code için ekran, `tmux capture-pane -e` çıktısındaki biçim bilgilerini içerebilir.

### `report`

```text
kovan report AGENT STATE
kovan report clear
```

Komutu, durumunu bildirdiğiniz panelin içinde `-L` ve `-S` kullanmadan çalıştırın. Aksi hâlde `run this command in the relevant tmux pane` iletisini alırsınız. `AGENT` tanınan bir ajan adı olmalıdır. `STATE` için `working`, `blocked`, `idle` veya `done` kullanın. KOVAN bildirimi panelde `@kovan-report` seçeneğine `UNIX_MS/AGENT/STATE` biçiminde kaydeder ve 30 saniye boyunca dikkate alır. `clear` bildirimi kaldırır. `idle` veya `done` bildirimi, yazı alanının boş olduğunu göstermez. Gönderilmemiş bir satır varsa bildirim yokmuş gibi durum `unknown`, gerekçe `composer_has_text` olur. Ekran o anda okunamıyorsa durum yine `unknown` olur.

Örnek: `kovan report codex blocked`

### `hook`

```text
kovan hook claude|codex
kovan hook --print claude|codex
```

İlk biçimi, ajanın kancası kendi panelinin içinden çağırır. Standart girdiden tek bir kanca belgesi (JSON, en çok 4 MiB) okur ve paneldeki tek bir kaydı, `@kovan-hook`, günceller. Kayıtta sayılar ve sabit sözcükler vardır: istek, yanıt, araç adı, yol ya da programa ait kimlik yoktur. Ajan kancalarını beklediği için komut hiçbir şey yazmaz, en geç 200 ms sonra biter ve tanımadığı belgeler için de 0 döner. Panelin ajan süreci kendi üst süreçlerinden biri değilse hiçbir şey kaydetmez.

`--print`, bir insanın ekleyeceği ayarı gösterir; hiçbir dosyaya yazmaz. `snapshot` bu kaydı ekranla birleştirir. Kurallar, eşleme ve ölçülenler [canlı olaylar](live-events.md) sayfasındadır.

## Görev panosu

### `board`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] board [--print]
```

Yapılacak, yapılıyor, inceleme ve bitti sütunlu etkileşimli pano. Tuşlar: seçmek için oklar ya da **h**/**j**/**k**/**l**, panele geçmek için **Enter**, sütun sabitlemek için **1**–**4**, kendiliğinden yerleşime dönmek için **0**, yenilemek için **r**, çıkmak için **q** ya da **Esc**. `--print` ya da terminal olmayan bir girdi/çıktı, onun yerine düz metin özet yazar. Kendiliğinden yerleşim: çalışan → yapılıyor, sizi bekleyen ya da kapalı → inceleme, biten → bitti, kalan her şey → yapılacak.

Örnek: `kovan board --print`

### `task`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] task %ID TITLE
kovan [-L NAME | -S SOCKET] [-t SESSION] task --clear %ID
```

Oturumdaki canlı bir panelde `@kovan-task` seçeneğini yazar ya da kaldırır. `TITLE`: 1–120 karakter, denetim karakteri yok. Baştaki ve sondaki boşluklar atılır.

Örnek: `kovan task %3 "Kurulum rehberini denetle"`

### `lane`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] lane %ID todo|doing|review|done|auto
```

Panodaki sütunu (`@kovan-lane`) sabitler. `auto` sabitlemeyi kaldırır.

Örnek: `kovan lane %3 review`

## Bekleme ve ilgi

### `wait`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] wait %ID --until STATE[,STATE...] [--timeout-ms N] [--json]
```

Bir panele, durumu verilenlerden biri olana kadar her 100 ms'de bir bakar. `%ID` sonrasındaki seçenekler her sırada, ama her biri yalnızca bir kez yazılabilir.

| Seçenek | Anlamı |
| --- | --- |
| `--until` | Zorunludur. `idle`, `working`, `background`, `waiting`, `paused`, `blocked`, `done`, `down` ve `unknown` değerlerinden birini veya birkaçını seçin. Durumları virgülle ayırın. Aynı durumu iki kez yazmayın. |
| `--timeout-ms N` | Milisaniye olarak süre, yalnızca rakam, varsayılan 30000. `0` hemen süre dolmuş sayılır. |
| `--json` | Metin yerine JSON nesnesi yazar. |

Ana ekranda ve `inbox` ile `wait` komutlarının metin çıktısında `blocked` için `SİZİ BEKLİYOR` (İngilizce `NEEDS YOU`), `idle` için `HAZIR` (İngilizce `STANDBY`) görünür. `blocked` durumundaki bir panelde yalnızca soruyu algılayan kural bunun bir izin isteği olduğunu belirleyebiliyorsa `ONAY BEKLİYOR` (İngilizce `APPROVAL`) yazar. Şu anda Claude Code için iki kural bunu yapar. Süre dolduğunda gösterilen son gözlemde de bu adlar kullanılır. Aramalarda, `--until` seçeneğinde ve JSON çıktısında özgün durum adlarını kullanın. Betiklerde `--json` kullanın. Çıkış kodları değişmez.

Bekleme; panelin sunucusuna (PID, başlama zamanı, oturumun oluşturulma zamanı), oturuma, pencereye, panelin PID'sine ve Linux'ta sürecin başlama zamanına bağlıdır. Panel değiştirilir, yeniden başlatılır ya da taşınırsa bekleme 1 ile biter. İzlenirken kapanan panel `down` sayılır. Eşleşme, bildirilmeden önce ikinci bir okumayla doğrulanır: panel aynı kimliği, komutu, kipi, başlığı, pencere adını, oturum adını ve çıktı sırasını korumalı ve yeniden aynı duruma girmelidir. Bir bakıştan kısa süren değişiklikler kaçabilir.

Durum, [etkinlik ve yalnızca okunan masa](#etkinlik-ve-yalnızca-okunan-masa) bölümündeki birleşik durumdur: arka planda süren bir iş, boşta görünen bir paneli `working` yapabilir; etkinlik kanıtı eksik ya da eski olan boş bir panel `unknown` görünür. Açıkça yazılan `--until unknown`, durumu doğrulanamayan canlı bir panelle eşleşebilir. Okunamayan ekran (`snapshot unavailable`) hiçbir zaman eşleşmez, `--until unknown` ile bile: bekleme sürer ve süre dolunca bu ayrıntıyı bildirir. `unknown` eşleşmesini asla iş verme izni saymayın.

Kapsam: `-t` ile o oturum. tmux içinde seçenek yoksa çağıran panelin oturumu. Öteki durumda sunucudaki bütün oturumlar.

| Kod | Çıktı |
| ---: | --- |
| 0 | Standart çıktıda `%ID STATE` metni ya da JSON nesnesi. |
| 124 | Standart hatada `%ID timed out (last observation: STATE)` metni, panel bildirdiyse `, DETAIL` ile; ya da standart çıktıda JSON nesnesi. |
| 1 | Hatalı değerler, olmayan panel, kenar çubuğu paneli, değiştirilmiş hedef. JSON yazılmaz. |

```sh
$ kovan -L kovan -t studio wait %0 --until idle --timeout-ms 300 --json
{"detail":"terminal process","elapsed_ms":300,"id":"%0","matched":false,"state":"unknown","timed_out":true}
$ echo $?
124
```

### `inbox`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] inbox [--all] [--stale] [--json]
kovan inbox --help
```

`kovan inbox --help` şunu yazar:

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] inbox [--json] [--all]
Show blocked panes, exited panes, pending handoffs and completed work.
Use --all for every session on this socket, or -t SESSION for one session.
Reading this report leaves focus, tasks and handoff acknowledgements unchanged.
```

Gelen kutusu önce sizi bekleyen panelleri, sonra kapananları, devirleri, ardından biten işleri, başarısız turları ve gönderilmemiş yazıyı listeler. Her grup içinde oturuma ve kimliğe göre sıralar. Taslağın metnini, özel notları ya da sınıflandırma ayrıntılarını hiçbir zaman içermez. `--all` sunucudaki bütün oturumları kapsar ve `-t` ile birlikte kullanılamaz. Her seçenek, sırası önemli olmadan bir kez yazılabilir.

Her devir yaşını (`age_ms`, oluşturulmadan okunmaya kadar) ve `needs_review` bilgisini taşır. `pending` bir devir dört saat sonra, `assigning`, `expired` ya da `orphaned` bir devir hemen bakılmalıdır. `--stale` yalnızca bakılması gereken devirleri bırakır ve panel satırlarını çıkarır; çalışan, boşta ve belirsiz sayılarını korur. Hiçbir isteği geri çevirmez, kabul etmez ya da silmez. Fleet için dışa aktarırken `--stale` kullanmayın.

Eksiksizse 0 ile biter. Bir oturum, bir panelin görüntüsü ya da defter okunamadıysa rapor yine `complete: false` ile yazılır (metinde `INCOMPLETE` ve `!` satırları), sonra komut 1 ile biter.

```sh
$ kovan -L kovan -t studio inbox
KOVAN  INBOX   ·   studio   ·   1 item
PENDING   studio  h1797375551939000001  %0 → %2  ·  verify  ·  0h 0m  ·  Write the CLI reference
0 working   ·   0 STANDBY   ·   3 unknown   ·   * active pane
```

### `fleet`

```text
kovan fleet HOST=FILE [HOST=FILE...] [--html]
```

Kaydedilmiş 1–64 `inbox --json` dosyasını çevrimdışı birleştirir. `HOST` oturum adı kuralına uyar ve benzersiz olmalıdır. `FILE`, en çok 4 MiB'lik sıradan bir dosya olmalıdır (bağlantı olamaz). Sona yazılan `--html`, kısıtlayıcı Content-Security-Policy içeren tek başına bir sayfa üretir. Yaş, görüntünün `captured_ms` alanından ve yerel saatten hesaplanır. Herhangi bir görüntüde `complete: false` varsa yazdıktan sonra 1 ile biter.

```sh
kovan -L kovan inbox --all --json > studio.json
kovan fleet studio=studio.json
```

Her bilgisayar, görüntüsünün kapsamını (`all` ya da `session`) gösterir. Bekleyen devirler `age_ms` ve `needs_review` bilgisini, alındığı andaki haliyle gösterir. Eski görüntülerde bulunmayan bilgi `unknown` görünür.

## Devir defteri

Bu komutlar görev bilgisini özel, yerel bir deftere yazar. Hiçbir zaman bir panele yazmazlar. Kabul yalnızca panelin `@kovan-task` seçeneğini yazar. `--json` kullanılırsa **son** değer olmalıdır. Değişiklik yapan komutlar değişen tek kaydı, `history` bir dizi yazar. Metin biçimi `ID STATE STAGE SESSION FROM → TO TASK`, ardından girintili ikinci satırda nottur. Durumların geçişi [architecture.md (İngilizce)](../architecture.md#handoff-states) sayfasındadır.

### `handoff`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] handoff %FROM %TO --note TEXT [--stage STAGE] [--json]
```

Gönderen panelin o anki görev başlığını alıcı panele öneren `pending` bir kayıt oluşturur.

- `%FROM` ve `%TO`: oturumdaki iki farklı canlı panel, kopyalama kipinde olmayan.
- Gönderenin bir görev başlığı olmalıdır (1–120 yazdırılabilir karakter, `;` ile bitmeyen). Alıcının görevi ve açık başka bir devri olmamalıdır.
- `--note`: 1–1000 yazdırılabilir karakter (denetim ya da yazı yönünü değiştiren karakter olmaz).
- `--stage`: `discover`, `build` (varsayılan), `verify` ya da `decide`.

Örnek: `kovan -t studio handoff %0 %2 --note "Seçenekleri denetle" --stage verify --json`

### `accept`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] accept ID [--json]
```

Kayıtlı başlığı alıcı panele yazar ve kaydı `accepted` olarak kapatır; `restore` ile oluşturulmuş kayıtta `restored` olur. Kayıt kapalıysa, alıcı panel, pencere, sunucu ya da süreç değiştiyse veya panelin zaten başka bir başlığı varsa reddedilir. Niyet (`assigning`) panele yazılmadan önce saklanır; bu yüzden yarıda kalan bir kabul güvenle yinelenebilir.

Örnek: `kovan -t studio accept h1797375551939000001`

### `cancel`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] cancel ID [--json]
```

Açık (`pending` ya da `assigning`) bir kaydı `cancelled` yapar. Hiçbir panel değişmez. `-L`, `-S` ya da `-t` ile kayıt o sunucuya ve oturuma ait olmalıdır (`wrong server or session`). Onlar olmadan, sunucusu kapanmış olanlar da içinde, her kayıt için çalışır.

Örnek: `kovan cancel h1797375551939000001`

### `restore`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] restore ID %TO [--json]
```

Bitmiş bir devrin başlığını başka bir panele yazar; tmux sunucusu yeniden başlatıldıktan sonra da çalışır. Başlık, not, aşama ve gönderen yeni bir kayda geçer. Bu kayıt `restored` olarak kapanır ve `parent` alanında eskisini gösterir; eski kayıt olduğu gibi kalır. Eski kayıt `accepted` ya da `restored` değilse, `%TO` oturumun canlı bir paneli değilse, görevi varsa ya da ona giden açık başka bir devir varsa reddedilir. Yalnızca başlık yazılır, önceki panelin konuşması gelmez.

Örnek: `kovan -t studio restore h1797375551939000001 %3 --json`

Bir geri getirme yarıda kalırsa `kovan history --json` çalıştırın. `parent` alanı ilk kimliğe eşit olan alt kaydı bulun ve alıcı paneline bakın. Hâlâ `assigning` ise aynı yazmayı tamamlamak için `kovan -t studio accept CHILD_ID` çalıştırın. İstekten vazgeçmek için `cancel CHILD_ID` kullanın; zaten yazılmış bir başlık yerinde kalır. İkinci bir geri getirme, açık bir isteğin yerini alamaz.

### `history`

```text
kovan [-L NAME | -S SOCKET] [-t SESSION] history [ID] [--json]
```

Defteri, çalışan bir tmux sunucusu olmadan okur. `-t` ile yalnızca saklanan oturum adı `SESSION` olan kayıtlar gelir. `ID` ile yalnızca o kayıt gelir (yoksa `handoff not found` ve 1). JSON her zaman bir dizidir.

Örnek: `kovan history --json`

## Makineler

### `machines`

```text
kovan machines FILE [--json]
kovan machines FILE --config --json
kovan machines --help
```

Ayarlanmış her uca aynı anda sorar (her isteğin 7 saniyelik sınırı vardır) ve her birindeki bütün oturumların panellerini yazar. Bir bilgisayara ulaşılamadıysa yazdıktan sonra 1 ile biter. Metin biçimi önce `NAME · online|unavailable`, ardından `NAME/PIN SESSION LABEL STATE` satırlarını yazar. İlk sütun, `transfer` komutunun kullandığı hedeftir.

`--config --json` dosyayı aynı biçimde okuyup denetler, kayıtlarını yazar ve kimseye bağlanmaz. Kendisi bağlanan bir istemcinin dosya için ikinci bir ayrıştırıcıya ihtiyacı kalmaz. [Alanlar](json-api.md#machines-file---config---json)

`FILE`; 64 KiB'den küçük, sıradan bir TOML dosyasıdır ve 1–16 `[[machine]]` tablosu içerir:

| Anahtar | Kural |
| --- | --- |
| `name` | Zorunlu; oturum adı kuralı; büyük-küçük harf ayrımı olmadan benzersiz. |
| `ssh` | İsteğe bağlı SSH hedefi: `host` ya da `user@host`; ASCII harf, rakam, `.`, `_`, `-`; harf ya da rakamla başlar. |
| `program` | İsteğe bağlı, yalnızca `ssh` ile. `/kovan` ile biten tam yol; karakterler `A-Z a-z 0-9 / . _ -`; `.` ya da `..` bölümü olmaz. |
| `socket` | İsteğe bağlı yerel soket yolu. Tam yol; `;` ve denetim karakteri olmaz. `ssh` ya da `server` ile birlikte kullanılamaz. |
| `server` | İsteğe bağlı tmux sunucu adı, varsayılan `kovan`. |
| `input` | İsteğe bağlı doğru/yanlış. Varsayılan `false`. Bu uca etkileşimli bağlanmak için `true` yapın. |
| `start` | İsteğe bağlı doğru/yanlış, yalnızca `input` ile ve `operator` olmadan. Bir pencerenin [orada kabuk açıp açamayacağı](machines.md#öteki-bilgisayarda-bir-kabuk). Varsayılan `false`. Eski bir KOVAN, içinde bu anahtar olan dosyayı reddeder. |
| `keep` | İsteğe bağlı doğru/yanlış, yalnızca `ssh` ile. Masanın [tek bir bağlantıyı](machines.md#masanın-açık-tuttuğu-tek-bağlantı) açık tutup tutmayacağı. Yazılmazsa tutar; dokunma isteyebilecek bir anahtar için tutmaz. |

Bilinmeyen anahtarlar reddedilir. Her yol (ssh, socket, server) benzersiz olmalıdır. SSH, `BatchMode=yes`, `ConnectTimeout=4` ve canlı tutma iletileriyle çalışır. `KOVAN_SSH_CONFIG` verilirse bir dosyanın tam yolu olmalıdır ve `ssh -F` olarak iletilir.

Örnek: `kovan machines machines.toml --json`

### `roster`

```text
kovan [-L NAME | -S SOCKET] roster [--local] [--json]
```

`PATH` üzerindeki `mesh-list --json` komutunu çalıştırır (7 saniyelik sınır) ve her koltuğu `codename · role · backend · offline|ready|present` olarak ya da temizlenmiş satırları JSON dizisi olarak yazar. Kadro satırı hiçbir zaman seçilemez ve ona bağlanılamaz.

`--local` (iki seçenek her sırada olabilir) ayrıca yerel tmux sunucusunun bütün oturumlarını tarar (`-L`/`-S`, yoksa varsayılan sunucu) ve adı `T` + sayı + `-` + kod adı olan her pencere için bir satır ekler; örneğin `T3-reviewer`. Bunun için kod adı oturum adı kuralına uymalı, kadroda zaten bulunmamalı, panel erişilebilir olmalı ve `shell` dışında tanınan bir ajan çalıştırmalıdır. Bu satırlar `CODENAME · local only · unregistered` yazar. JSON'da `registered: false`, `agent_ready: false`, `alive: false`, `role: "local-only"`, `terminal_backend: "tmux"`, `pane_present: true` ve `session` taşırlar; kadro satırları `registered: true` alır. `--local` yine `mesh-list` ister. Yerel satır hiçbir yetki vermez: seçilemez ve hiçbir zaman hazır sayılmaz.

Örnek: `kovan roster --local --json`

### `transfer`

```text
kovan transfer FILE FROM TO --id REQUEST --note TEXT [--stage STAGE]
```

Gönderen panelin görev başlığını başka bir bilgisayardaki boş bir panele önerir. `FROM` ve `TO`, `machines` çıktısındaki tam `MACHINE/PIN` hedefleridir ve iki farklı bilgisayarda olmalıdır. `REQUEST` oturum adı kuralına uyar ve komutun yinelenebilmesini sağlar: aynı kaynak, aynı istek kimliği ve aynı içerikle yinelemek saklanan alındıyı döndürür; farklı içerik reddedilir. Öneri, alıcı tarafa standart girdiden JSON olarak gider. Alıcı, orada kabul edilmesi gereken `pending` bir devir saklar.

Tek bir alındı yazar: `{"request","id","to","state"}`. Alıcı reddettiyse (`destination refused the proposal; ...`) ya da alındı gelmediyse (`no confirmed receipt; check destination history before retrying with the same ID`) 1 ile biter.

Örnek: `kovan transfer machines.toml east/123.1700000000.0.0.0.456 west/789.1700000001.0.0.2.999 --id review-01 --note "Toplamları karşılaştır" --stage verify`

## Flow

`kovan flow --help` şunu yazar:

```text
kovan [-S SOCKET | -L SERVER] flow [--via FILE HOST] PROJECT ACTION
  enroll NAME SKILL %PANE        Register one current pane for one skill
  pause NAME | resume NAME       Control new assignments
  submit ID ORIGIN SKILL TITLE [--priority P0|P1|P2|P3]
                                 Request a level. Only the computer owner assigns it.
  status | tick | show ID        Inspect, refresh scheduling, or open a thread
  status --page N                Read page N (from 1) of a large report
  mail NAME | read ID NAME SEQ   List unread events or acknowledge through SEQ
  quiet NAME FROM TO             Mute alerts between UTC hours (0 0 clears)
  seen|accept|decline|started|heartbeat|cancel|stopped ID ACTOR ATTEMPT
  verify ID ACTOR ATTEMPT [--subject WORD]  For the version that the result names
  ask|answer ID ACTOR ATTEMPT TEXT
  result ID WORKER ATTEMPT ok|failed|partial SUMMARY EVIDENCE [--subject WORD]
  retry ID ORIGIN ATTEMPT NEW_ID  Reassign closed unsuccessful work once
  watch NAME SECONDS             Refresh queue and show new alerts
  serve NAME SECONDS             Opt in to fixed inventory checks only
  jump NAME                      Focus an enrolled local pane
  desk                           Compact read-only project view
No automatic wake in this build, even when enabled. See docs/flow.md.
```

Değer verilmeden çalıştırılan `kovan flow` da bu yardımı yazar ve 0 ile biter. Her eylem, durum klasöründe özel bir kilit altında çalışır ve yalnızca okumuyorsa defteri tek adımda kaydeder. Adım adım anlatım [flow.md](flow.md) sayfasındadır.

| Eylem | Kurallar | Çıktı |
| --- | --- | --- |
| `enroll NAME SKILL %PANE` | `NAME` ≠ `system`. Panel canlı olmalı ve kenar çubuğu olmamalıdır. Bağlı pencereler yüzünden iki kez görünen panel reddedilir. Yeniden kaydetmek, çalışanın açık bir görevi yoksa bağlantıyı değiştirir. | Çalışan |
| `pause NAME`, `resume NAME` | `resume` bağlı paneli yeniden denetler. | Çalışan |
| `submit ID ORIGIN SKILL TITLE [--priority LEVEL]` | `LEVEL` (P0–P3) istenen önceliktir. `ORIGIN` ≠ `system`. `TITLE` 1–120 yazdırılabilir karakter. Aynı isteği yinelemek saklanan işi döndürür. Farklısı `request ID conflict` ile biter. | İş |
| `status [--page N]` | Yalnızca okur. [Uzun raporun](flow.md) sonraki bölümü için yanıttaki `next_page` değerini kullanın. | Rapor |
| `tick` | Geciken işleri işaretler, sonra bekleyenleri dağıtır. | Rapor |
| `show ID` | Yalnızca okur. | İş |
| `mail NAME` | Yalnızca okur. | Posta |
| `read ID NAME SEQ` | `NAME` için `ID` işindeki okuma yerini `SEQ` numarasına ilerletir. `SEQ`, `NAME` adına yazılmış bir olay olmalıdır. | İş |
| `quiet NAME FROM TO` | UTC saatleri 0–23. `FROM > TO` gece yarısını aşar. `0 0` hiç susturulmaz demektir. | `[FROM,TO]` |
| `seen`, `accept`, `decline`, `started`, `heartbeat`, `cancel`, `stopped`, `verify` `ID ACTOR ATTEMPT` (`verify` ayrıca `--subject WORD`) | `ATTEMPT`, işin denemesine eşit olmalıdır. `accept` ve `started`, çalışanın panelinin hâlâ boşta ve bağlı olduğunu da denetler. `verify`, sonuçtaki `WORD` sözünün aynısını ister; sonuçta yoksa verilmez. | İş |
| `ask`/`answer ID ACTOR ATTEMPT TEXT` | `TEXT` 1–1000 yazdırılabilir karakter. | İş |
| `result ID WORKER ATTEMPT STATUS SUMMARY EVIDENCE [--subject WORD]` | `STATUS`; `ok`, `failed` ya da `partial`. `SUMMARY` en çok 1000, `EVIDENCE` en çok 512, `WORD` en çok 128 karakter. Kayıtlı bir başlangıç gerekir. Aynısını yinelemek kabul edilir, farklısı reddedilir. | İş |
| `retry ID ORIGIN ATTEMPT NEW_ID` | Yalnızca işi veren, yalnızca `cancelled`, `declined` ya da `verified` olup `ok` olmayan deneme için. İş başına tek yeniden deneme. | İş |
| `jump NAME` | Çalışanın paneline geçer. Yalnızca yerel. | `{"pane":"%N"}` |
| `desk` | Terminalde etkileşimli görünüm (2 saniyede bir yenilenir; **Tab** sütun değiştirir, **Enter** konuşmayı açar, **Esc** döner, **r** yeniler, **q** çıkar). Terminal değilse ya da `--via` ile düz metin tablo. | metin |
| `watch NAME SECONDS`, `serve NAME SECONDS` | 1–3600 saniye çalışır: saniyede bir `tick`, ardından sessiz saatler dışında `NAME` için gelen her yeni iletiyi tek bir JSON satırı olarak yazar. `serve`, `inventory` becerisi olan etkin bir çalışan için yerleşik sayım işini de yapar. Yalnızca yerel. | JSON satırları |

İşin durum geçişleri ve her eylemi kimin yapabileceği [architecture.md (İngilizce)](../architecture.md#flow-ledger) sayfasındadır.

`--via FILE HOST`, eylemi bir makineler dosyasındaki `HOST` bilgisayarına, `machines` ile aynı kanaldan, standart girdide JSON dizisi olarak gönderir. Yanıt isteği geri okumalı, iş eylemlerinde aynı projeyi ve iş kimliğini taşımalıdır. Yoksa komut `delivery unconfirmed; inspect the same task ID before retrying` ile biter. Uzaktaki düzenleyicinin reddi `coordinator refused request` verir; düzenleyici nedeni söylüyorsa ardından `conflict`, `busy`, `unavailable` ya da `repeated` gelir. Eski bir düzenleyici daha az neden söyler. `watch`, `serve` ve `jump` uzaktan reddedilir.

Örnek: `kovan -L kovan flow studio submit docs1 author review "Kurulum rehberini denetle"`

## İsteğe bağlı araçlar

### `review`

```text
kovan review [--staged] [--json]
kovan review --pr NUMBER [--repo OWNER/REPO] [--json]
kovan review --prs [--repo OWNER/REPO] [--json]
kovan review --open [BRANCH] [--base BRANCH] [--repo OWNER/REPO] [--title TEXT] [--body-file FILE] [--draft]
kovan review --pr NUMBER --comments [--after PLACE] [--wait [--timeout-ms N]] [--everybody] [--repo OWNER/REPO] [--json]
kovan review --help
```

`kovan review --help` şunu yazar:

```text
kovan review                     Unstaged changes, and the names of new files
kovan review --staged            Staged changes
kovan review --pr NUMBER [--repo OWNER/REPO]   GitHub pull request
kovan review --prs [--repo OWNER/REPO]         Up to 50 open pull requests
kovan review --pr NUMBER --comments [--wait]   What was written about it, for the agent that opened it
kovan review --open [BRANCH]     Read a branch that is on GitHub, then open a pull request
Add --json to any review command for one JSON document without the viewer.
Local reviews cover the entire repository. ␉ marks a tab and ␍ marks a carriage return.
GitHub views use the configured gh CLI. Pipe output for plain text.
```

İnceleme ekranı yalnızca okur. Git'in henüz tanımadığı **yeni dosyalar** değişikliklerin üstünde durur; yalnızca adları yazılır, içlerindekiler hiçbir zaman gösterilmez. En çok 200 ad ve geriye kaç tane kaldığı görünür. `.gitignore` ile dışarıda bırakılan dosyalar burada da yoktur. GitHub biçimleri `gh` CLI'yi çağırır. `--json` ile komut, terminalde bile [tek bir JSON belgesi](json-api.md#review---json) yazar. Çıktı bir boruya gidiyorsa `KOVAN · ...` başlıklı düz metin yazılır.

Örnek: `kovan review --staged | less`

#### Pull request açma

`kovan review --open`, bir pull request'in göstereceğini gösterir ve onu siz `yes` yazdıktan sonra açar. Yalnızca terminalde çalışır; sizin yerinize yanıt veren bir seçenek yoktur.

1. **KOVAN hiçbir şeyi göndermez (push).** Dal GitHub'da olmalıdır. `BRANCH` verilmezse bu klasörün dalıdır; GitHub'da sizdekinden başka bir commit varsa komut bunu söyler ve biter.
2. **GitHub'ın kendi farkını okursunuz**: taban (`--base` ya da varsayılan dal) ile dal arasında. Ekrandan **q** ile çıkın. Ctrl-C durdurur.
3. **Sonra dışarı gidecek her şey ekranda durur:** depo ve onu kimlerin okuyabildiği, taban ve dal, commit'in tam numarası, commit'ler, dosyalar, başlık ve metin. Ne kadarına baktığınızı ve GitHub'ın satırlarını göstermediği dosyaları da söyler.
4. **`yes` yazın.** Başka her şey hiçbir şey açmaz ve sorudan önce yazılan sayılmaz. Siz okurken dal değişirse hiçbir şey açılmaz.

Tek commit başlığı ve metni verir. Birden çoksa `--title` yazın. Görünmeyen işaretler içeren başlık ya da metin reddedilir. İki dal da aynı depoda olmalıdır; çatal (fork) için `gh pr create` kullanın. Bu, gözü açık bir yoldur, kilit değildir: `gh` kullanabilen bir ajan, isteği bu yol olmadan da açabilir.

#### Açan ajan için yorumlar

`kovan review --pr NUMBER --comments`; incelemeleri, satır yorumlarını ve isteğin altındakileri en eskiden başlayarak yazar. Son satırında devam edilecek yer durur: `--after PLACE` ile her biri bir kez gelir. Düzenlemeler ve bir konuşmanın çözülüp çözülmediği bildirilmez.

Ajan bunu `--wait` ile arka planda kendisi çalıştırır. Yeni bir şey gelince ya da istek birleştirilince veya kapanınca biter; bunu ajana kendi programı söyler. KOVAN 45 saniyede bir bakar ve ajanın paneline hiçbir şey yazmaz.

| Kod | Anlamı |
| ---: | --- |
| 0 | Yazıldı. `--wait` ile: yeni bir şey var ya da istek birleştirildi veya kapandı. |
| 124 | Süre dolana kadar yeni bir şey yok (`--timeout-ms`; verilmezse bir saat). |
| 1 | Böyle bir istek yok ya da GitHub art arda üç kez yanıt vermedi. |

- Yalnızca depoya yazabilenler gösterilir ve beklemeyi yalnızca onlar bitirir. `--everybody` hepsini gösterir; o yoksa ötekiler sayılır.
- Dışarıdan gelen her satır `| ` ile başlar. Bu, GitHub'dan gelen bir bilgidir, bu bilgisayarın başındaki kişinin sözü değildir.
- Ajanın kendi yanıtları da geri gelir. Yanıt verdikten sonra yeni yeri kullanın.

Örnek: `kovan review --pr 17 --comments --wait --after 20261223100000.3-20261223110000.9`

### `browse`

```text
kovan browse [URL]
```

Yalnızca Linux. Birlikte gelen GTK/WebKit penceresini `python3 -I -B` ile çalıştırır. HTTPS'yi ve bu bilgisayardaki HTTP adreslerini kabul eder. Python 3, GTK 3 ya da WebKit2GTK 4.1 eksikse neyin gerektiğini söyleyerek biter.

Örnek: `kovan browse https://example.org`

### `remote`

```text
kovan remote [--print] HOST [NAME]
```

`ssh -t -- HOST kovan start NAME` çalıştırır (varsayılan `main`). `HOST`; ASCII harf, rakam, `.`, `_`, `-` içeren bir kısa ad ya da `user@host` olmalıdır. `--print` komutu yalnızca yazar.

Örnek: `kovan remote --print build-box studio`

### `modules`

```text
kovan modules add PATH
kovan modules on NAME
kovan modules off NAME
kovan modules forget NAME
kovan modules --json
kovan modules count NAME [--as LABEL] --json
kovan modules questions NAME --json
kovan modules turns NAME --json
kovan modules recent NAME --json
```

Linux'ta kurulu arşivi tam yoluyla ekleyin. İlk kayıt kapalıdır.
`on`, sonraki denetimlerde programın sizin yetkilerinizle çalışmasına izin vermeden önce sorar.
`off` arşiv kaldırılmış olsa da sormadan kapatır.
`forget` yalnızca kapalı bir kaydı listeden çıkarır. Dosyalar ve kayıtlar kalır.
[Liste yönetimi ve güncelleme](modules.md) sayfasında onay ve çıkış kodları açıklanır.

Modül, KOVAN'a sizin eklediğiniz ve geri çıkarabildiğiniz ayrı bir programdır. Bu komut modüllerinizi listeler ve açık olan her birine kim olduğunu sorar. `count` ile bunlardan birine kaç mesajın beklediğini sorar, `questions` ile birkaç ada sorulan sorular hakkında üç sayı ister. `turns` ile açık görevlerin hangi adımı beklediğini, `recent` ile kaç karar bulunduğunu ve son 24 saatte ne eklendiğini sorar. KOVAN yalnızca sayıları alır; mesajı, başlığı, göndereni ve uzunluğu almaz. Hiçbir şeyi değiştirmez. Şimdilik yalnızca Linux'ta çalışır.

Listeniz `~/.config/kovan/modules-v1.json` dosyasıdır. KOVAN başka bir yere bakmaz ve başka bir şey başlatmaz:

```json
{"version": 1, "modules": {"mesh-ADI": {"path": "/home/siz/ADI/active/mesh-ADI.pyz", "sha256": "64 onaltılık basamak", "enabled": true}}}
```

- Listeyi ve programı yalnızca siz okuyup yazabilmelisiniz ve her birinin tek bir adı olmalıdır. Onlara giden yoldaki klasörlere başkası yazamamalı, hiçbir adım bağlantı olmamalıdır.
- Program ancak SHA-256 değeri listedekiyle aynıysa başlatılır. Bu değer hangi program olduğunu söyler, kimin yaptığını söylemez.
- Başlattığınız her program gibi sizin yetkilerinizle çalışır. Kabuğunuzun değişkenlerinden yalnızca ev klasörünü alır ve cevap için iki saniyesi vardır.

JSON dizisiyle 0 döner; modül eklemediyseniz dizi `[]` olur. Listenin kendisi okunamıyor ya da ona güvenilemiyorsa komut nedenini söyler ve 1 ile çıkar; buna hiçbir zaman "yok" demez. Başlatılmayan bir modülde standart hata klasörü ya da dosyayı söyler. [Alanlar](json-api.md#modules---json)

**`count`**, satırındaki `counts` alanında `unread` bulunan bir modülle çalışır. Modül kendi kayıtlarında sayar.

- `--as LABEL` ile sayı tek bir ad içindir, örneğin `--as codex`; bu seçenek olmadan bütün adların toplamıdır. Ad bir harf ya da rakamla başlar; ardından harf, rakam, `-` ve `_` gelebilir. En çok 48 karakterdir ve yalnızca a-z arası büyük ya da küçük harfler kullanılır; ç, ğ, ı, ö, ş, ü olmaz.
- Bu adı herkes yazabilir. Kimsenin kullanmadığı bir ad, bütün mesajları okunmuş bir ad gibi 0 verir. Hesabınızdaki her program bu sayıyı sorabilir ve bu bilgisayardaki diğer hesaplar adı o anda görebilir; bu yüzden bir kişinin tam adını kullanmayın.
- `"unread": null`, sayının **bilinmediğini** söyler; nedeni `why` alanındadır. Bu, 0'dan farklıdır.

**`questions`**, satırındaki `counts` alanında `questions` bulunan bir modülle çalışır. Böyle bir modül, aynı anda birkaç ada sorulan soruları saklar. Yanıtta bütün adlar için birlikte üç sayı vardır: `waiting` (beklemesi süren sorular), `unhandled` (beklemesi biten, ama soranın sonucunu henüz işaretlemediği sorular) ve `newer` (bekleme bittikten sonra gelen ve henüz işaretlenmeyen yanıtlar, tek tek). Bu sayıları toplamayın: Bir soru `unhandled` içinde sayılırken geç gelen yanıtları `newer` içinde sayılabilir. `null`, sayının **bilinmediğini** söyler; nedeni `why` alanındadır. Çıkış kodları `count` ile aynıdır. Burada `--as` yoktur; verilirse komut 2 ile çıkar. [Alanlar](json-api.md#modules-questions)

Bunun, bir ajanın ekranında ne sorduğunu gösteren [`kovan question`](#question) ile ilgisi yoktur.

**`turns`** ve **`recent`** aynı yoldan çalışır; her biri, satırındaki `counts` alanında o sözcük bulunan bir modül ister. `turns` altı sayı verir: açık görevler, bekledikleri adıma göre; her görev bir kez sayılır. `recent` üç sayı verir: `decisions` (bütün kararlar), `posts_24h` (son 24 saatin kararları; ilk sayının içindedir) ve `replies_24h` (son 24 saatin yanıtları). `null`, sayının **bilinmediğini** söyler; nedeni `why` alanındadır. Çıkış kodları `count` ile aynıdır; burada `--as` yoktur. Alanlar: [turns](json-api.md#modules-turns), [recent](json-api.md#modules-recent).

Tek bir JSON nesnesiyle 0 döner; sayı bilinmediğinde de öyle. Modül listenizde yoksa ya da listeye güvenilemiyorsa 1 ile çıkar. Modülün adı ya da `--as` ile verilen ad geçerli değilse 2 ile çıkar. [Alanlar](json-api.md#modules-count)

## Kurulum denetimi

```text
kovan doctor [--json] [--smoke]
kovan check-up [--json] [--smoke]
```

İki ad da aynı çevrimdışı denetimi yapar. Varsayılan rapor; birlikte gelen tmux sürümünü, kabuğun komutu bulup bulmadığını, etkileşimli terminali ve isteğe bağlı araçların olup olmadığını denetler. İnsan için yazılan rapor programların yollarını gösterir, JSON göstermez. Ayrı tek bir tmux oturumunu başlatmak, incelemek ve kapatmak için `--smoke` ekleyin. Hiçbir zaman kullanıcının bir oturumuna bağlanmaz. Ortamda, bir ajanın oturumuna benzeyen ve KOVAN'ın tanımadığı bir ad varsa `session` bildirimi adı söyler, değeri asla söylemez. [Neden? (İngilizce)](../../SECURITY.md#the-session-of-an-agent) `connection` satırı, makine masasının her bilgisayara [tek bir SSH bağlantısını](machines.md#masanın-açık-tuttuğu-tek-bağlantı) açık tutup tutamayacağını ve neyin eksik olduğunu söyler.

JSON şeması 1; `version`, `os`, `arch`, `ready` ve bir `checks` dizisi içerir. Her öğede `id`, `status`, `message` ve `fix` bulunur. Yalnızca `fail` durumu `ready` alanını yanlış yapar ve 1 kodunu döndürür. Bilgi ve isteğe bağlı bildirimlerle kod 0 olur. PATH'te bulunan bir program yine de oturum açmanızı isteyebilir. [Dağıtım rehberi (İngilizce)](../distribution.md)

## Güncelleme

Komut tek başına, bir şey değiştirmeden önce sorar. **`--back` ile hemen, soru sormadan değiştirir** ve internet istemez.

```text
kovan update [--back]
kovan update --check [--json]
```

`kovan update`, en yeni imzalı sürümü çalıştırdığınız programın kurulumuna getirir, başka bir kuruluma dokunmaz. Soru sorduğu için terminal ister. İmza, çalışan KOVAN'ın içindeki anahtarla denetlenir; daha eski ya da aynı sürüm alınmaz. `kovan update --back` önceki sürüme döner. Yinelemek bir şey değiştirmez. `kovan update` geri dönüş komutunu ekrana yazar; onu yazdığı gibi kopyalayın. `kovan` sözü başka bir kopyayı açacaksa ya da bulunamıyorsa komutta programın tam yolu yer alır. Yeniden ileri gitmek için de aynı yolu kullanın.

Size ait bir klasördeki kurulumda çalışır. Ubuntu paketi, Homebrew ve npm için bir şey değiştirmez, orada nasıl güncelleneceğini söyler. Hayır dediğinizde ya da daha yeni bir sürüm yoksa da çıkış kodu 0, durduğunda 1 olur. `KOVAN_ARCHIVE_DIR` tam bir yol olarak verilirse sürümün dosyalarını o klasörden alır: `install.sh`, `SHA256SUMS`, `SHA256SUMS.sig` ve bu sisteme uygun arşiv. İmzayı yine denetler. [Adım adım](install.md#kovan-update-ile)

`kovan update --check` yalnızca bakar: imzalı ve bu bilgisayar için paketi olan daha yeni bir sürüm sunuluyor mu? Bir şey değiştirmez, soru sormaz, terminal istemez. Bu kopyanın nasıl güncelleneceğini de söyler. "Daha yeni bir sürüm sunulmuyor", sayfanın daha yenisini göstermediği anlamına gelir; olmadığını kanıtlamaz. Öğrenemezse nedenini söyler; bu, "güncelsiniz" demek değildir. Bir bakış en çok 20 saniye sürer. Bu yanıtların her birinde çıkış kodu 0, komut yanlış yazıldığında 2 olur. `--json` programlar içindir: [alanlar](json-api.md#update---check)

GitHub'dan üç küçük dosya ister, o da yalnızca siz istediğinizde. GitHub, her indirmede olduğu gibi bu bilgisayarın adresini ve zamanı görür. KOVAN buna ad, kendi sürümünü ya da bir sayım eklemez.

## Dil

```text
kovan language [en|tr|system]
kovan language --json
kovan language --if-unset en|tr|system
```

KOVAN İngilizce açılır. `kovan language tr` sizin için Türkçeyi, `en` İngilizceyi kalıcı yapar. `system` derseniz `LC_ALL`, `LC_MESSAGES` ve `LANG` içinden ilk dolu olan belirler: Türkçeyi gösteriyorsa Türkçe, değilse İngilizce. Seçiminiz bundan sonra açtıklarınız için geçerlidir. Çalışanlar kendi dilinde kalır, hiçbir ajana dokunulmaz.

Sözcük yazmazsanız hangi dilin açık olduğunu ve bunu neyin belirlediğini söyler: `KOVAN_LANGUAGE`, sizin seçiminiz ya da hiçbiri. `KOVAN_LANGUAGE=en` ya da `tr`, onunla çalışan her şey için seçiminizin önüne geçer.

Seçiminiz `~/.config/kovan/language` dosyasında tek bir sözcüktür. Dosya okunamazsa ve değişkenle dil seçilmemişse KOVAN İngilizce açılır. `kovan language` nedenini söyler. Çalışan oturum dilini `kovan start NAME` komutuna kadar korur. Her bilgisayarın kendi seçimi geçerlidir.

Komut terminal istemez. `--json` çıktısında `language` geçerli dili, `decided_by` kararın kaynağını (`variable`, `choice` veya `default`), `choice` kayıtlı seçimi, `fault` hata kodunu gösterir. Kayıt veya hata yoksa ilgili değer null olur. Bu alanlar her dilde aynıdır. İlk aktarımda `--if-unset` yalnızca henüz seçim yoksa kaydeder. Başka ekranda yapılan seçimi değiştirmez.

## Ayarlar

```text
kovan settings [--json|--screen]
kovan settings worktrees|links|clipboard use|forbidden
```

Üç anahtar vardır: `worktrees`, `links` ve `clipboard`. **Hepsi `forbidden` (yasak) ile başlar.** Birincisi, `kovan launch --worktree` komutunun bir ajana [kendine ait bir git worktree](worktrees.md) açmasına izin verir. İkincisi, `--link` seçeneğinin oraya büyük klasörlere bağlantı koymasına izin verir.

Üçüncüsü olan `clipboard`, bir panelde kopyalanan metnin o paneli gösteren terminalin panosuna ulaşmasına izin verir. Değişiklikten sonra KOVAN'ın başlattığı sunucularda geçerlidir; çalışmakta olan bir sunucu, açarken de kapatırken de bitene kadar olduğu gibi kalır. Bir sunucu çalışıyorsa komut bunu, son boş satırının ardındaki ilk satırda söyler; `forbidden` yazdığınızda çalışan sunucudaki kopyaları hemen durduran satırı da verir. KOVAN böyle bir sunucuda tmux'ın `set-clipboard on` ayarını yapar. Bunun KOVAN'ın kendi [görünümleri](#bağımsız-klavye-görünümü) dışında da etkileri vardır:

- KOVAN'ı açtığınız ya da tmux'a bağlandığınız bir terminal, gösterdiği panellerin kopyalarını alır; başka pencerelerdekileri almaz. Bunları kabul edip etmeyeceği o terminalin ayarıdır ve size bir bildirim çıkmaz.
- Ayar açıkken tmux'un yapıştırma tuşu en son kopyayı verir; bunu bir program yapmış olsa da.
- Terminaline panoda ne olduğunu soran bir program yanıt almaz: önce `get-clipboard off` ayarı yapılır. tmux'ta bu ayar yoksa, örneğin 3.4 sürümünde, anahtarın etkisi olmaz. O sunucuda `tmux` komutu çalıştırabilen biri tamponları önceden olduğu gibi okuyabilir.
- Bazı programlar kendi yoluyla kopyalar ve bu anahtar onları değiştirmez. Codex kopyasını tmux'un iletmediği bir biçimde gönderir. Önünüzdeki bilgisayarda panoyu doğrudan kullanır; ekranı olmayan bir oturumda, örneğin ssh üzerinden, Codex gönderildiğini söylese de kopya hiçbir yere ulaşmaz. Mac'te Claude Code panoya doğrudan yazar; bu ayar açık da olsa kapalı da olsa. Aralık 2026'da Codex 0.180 ve Claude Code 2.1.356 ile görüldü.

**Kendi tmux sunucunuz** buna dahil değildir ve KOVAN onu değiştirmez. Başka bir sunucu çalışıyorsa `kovan settings clipboard use`, orada bir kabuğa yazabileceğiniz iki satırı gösterir. Bu iki satırın etkisi orada da KOVAN'ın kendi sunucusundakiyle aynıdır: o sunucuya bağlı her terminal, gösterdiği panellerde kopyalananı bildirim olmadan alır; tmux'un yapıştırma tuşu en son kopyayı verir, bunu bir program yapmış olsa da. Kalıcı olması için bunları şu biçimde `~/.tmux.conf` dosyasına koyun:

```text
set-option -sq get-clipboard off
if-shell -F '#{==:#{get-clipboard},off}' {
    set-option -s set-clipboard on
    set-option -s @kovan-copies 0
    set-hook -g pane-set-clipboard[5682] "set-option -pF @kovan-copied '#{e|+:0#{@kovan-copied},1}' ; set-option -pF @kovan-copied-as '#{buffer_name}' ; set-option -sF @kovan-copies '#{e|+:0#{@kovan-copies},1}'"
}
```

Geri almak için orada şu satırı yazın. Satır tmux'ın başlangıç değerlerini koyar; sizin değerleriniz farklıysa onların yerine kendinizinkileri yazın:

```text
tmux set-hook -gu 'pane-set-clipboard[5682]' && tmux set-option -su @kovan-copies && tmux set-option -s set-clipboard external && tmux set-option -s get-clipboard buffer
```

Seçeneksiz yazılan komut, her anahtar için neyin geçerli olduğunu ve buna kimin karar verdiğini gösterir; hiçbir şey yazmaz. İkinci biçim bir anahtarı sizin için değiştirir. Bir terminal ister ve onu bir ajan başlattıysa reddeder. Dosyada tek bir sözcüğü değiştirir. Notlar, sıra ve KOVAN'ın tanımadığı anahtarlar olduğu gibi kalır.

**Sizin dosyanız**, bilgisayarın hesabınız için kayıtlı tuttuğu ev klasöründeki `.config/kovan/settings.toml` dosyasıdır:

```toml
worktrees = "forbidden"
links = "forbidden"
clipboard = "forbidden"
```

`HOME` ve `XDG_CONFIG_HOME` değişkenlerine bakılmaz; çünkü bir proje, içinde çalışan herkes için değişken belirleyebilir. Bir depodaki, görevdeki ya da ajan raporundaki hiçbir şey bir anahtarı değiştirmez.

**Bilgisayarın sahibi**, root'a ait `/etc/kovan/settings.toml` dosyasına `forbidden` yazarak bir anahtarı kilitleyebilir. Orada `use` yazması hiçbir şeye izin vermez. KOVAN'ın tanımadığı bir anahtar hepsini kilitler; çünkü yazım hatası olan bir satır da kilit niyetiyle yazılmıştır. `KOVAN_WORKTREES=forbidden`, `KOVAN_LINKS=forbidden` ve `KOVAN_CLIPBOARD=forbidden` aynı işi tek bir komut için yapar. Bu değişkenlerdeki başka her söz de yasaklar.

**Kuşku varsa yasaktır ve nedeni söylenir:** TOML olmayan, başka bir hesaba ait olan, başkalarının yazabildiği, 64 KiB'tan büyük olan ya da bir bağlantı (link) olan dosya sayılmaz. `kovan` klasörü de bağlantı olamaz. Mac'te bir erişim listesi (`ls -le`), dosya izinlerinde görünmediği hâlde başka bir hesaba yazma hakkı verebilir; KOVAN bu listelere bakmaz. `~/.config` klasörünün kendisini bir git deposunda tutuyorsanız dosyada ne yazacağına o depo karar verir.

`worktrees` yasakken `links` anahtarının etkisi yoktur.

Bu anahtarlar KOVAN'ı bağlar. Ajan ise sizin haklarınızla çalışır: dosyanızı kendisi yazabilir, bu komutu başka bir panelinize yazabilir ve `git worktree` komutunu kendisi çalıştırabilir. Root'un kilidi ilk ikisine karşı dayanır, üçüncüsüne karşı dayanmaz.

`--json`; `version`, `path`, `owner_path`, `flow_auto_wake`, `unknown` ve `switches` alanlarını yazar. Her anahtarda `name`, `state` (`use` ya da `forbidden`), `in_effect` (KOVAN'ın bunu şu anda yapıp yapamayacağı), `held_by` (`nobody`, `person`, `owner` ya da `variable`), `fault` ve `variable` bulunur. `fault` ya null'dır ya da dosyanın neden sayılmadığını söyler: `link`, `not_a_file`, `wrong_owner`, `others_can_write`, `too_large`, `not_toml`, `unknown_word`, `unknown_key`, `unreadable` ya da `no_home`.

[Home](keyboard.md) ekranında **,** tuşu aynı anahtarları bir ekran olarak gösterir. `--screen` yalnızca o ekranı açar; kendisine ayrılmış bir terminali olan pencereler içindir. **q** ya da **Esc** onu kod 0 ile bitirir. Terminal yoksa kod 1 olur.

Örnek: `kovan settings worktrees forbidden`

## Sürüm ve yardım

```text
kovan --version | -V      # "kovan 0.9.0-alpha.26" yazar. KOVAN_BUILD_REVISION ile derlenmişse sonuna " (COMMIT)",
                          # KOVAN_BUILD_ID de verildiyse " (COMMIT, build ID)", revizyon yoksa " (build ID)";
                          # ID = 1-64 karakter, A-Z a-z 0-9 . _ + -; başka her şey dışarıda bırakılır
kovan --help | -h | help  # genel yardımı standart çıktıya yazar, kod 0
```

## İç komutlar

KOVAN bu komutları kendisi için başlatır. Beklenen ortamda çalışıp çalışmadıklarını denetlerler ve değişmez bir arayüz değildirler.

| Komut | Başlatan | Görevi |
| --- | --- | --- |
| `sidebar $SESSION:@WINDOW` | `open` | Kenar çubuğunu çalıştırır. Kendi PID'si panelin PID'si değilse reddeder. |
| `sample N` | `demo` | Çevrimdışı tek bir örnek paneli (N = 0, 1, 2). |
| `internal-rail SOCKET FILE` | `desk` | Özel masa sunucusundaki liste. |
| `internal-machines FILE local\|mesh` | `desk --machines` | Makinelerin listesi. |
| `machine-welcome` | `desk --machines` | Sağda yer tutan panel. |
| `machine-inventory` | `machines`, makine masası | Seçilen sunucunun listesini JSON olarak yazar. |
| `operator-site-list --json [--expect INSTANCE]` | site listesi protokolü | Soketin bulunduğu bilgisayarda, izin verilmiş KOVAN'ı tam yoluyla ve `-S PATH` ile çağırın. Her okuma için o programın yanında, `PREFIX/lib/kovan/machine-operator.toml` içinde bu sokete uyan bir izin gerekir. Kod 0; `kovan.site-list.v1`, sunucuyu belirten ve içeriği yorumlanmaması gereken bir metin ve yalnızca izin verilen panelleri döndürür. Boş liste başarılı bir gözlemdir. Kod 1 ulaşılamadığını, 3 başka bir sunucu olduğunu, 4 aynı sunucunun soketini yeniden oluşturduğunu söyler. Kod 5'te izin yoktur, okunamaz, başkalarına da açıktır, içinde oturum adı yoktur ya da başka bir soket içindir. Kod 5'in nedenini ve kurulu izin dosyasını yalnızca standart hata söyler; ayarlı soketi ve oturum adlarını yazmaz. Geçersiz TOML kod 1 ile reddedilir. Geçerli bir izne o anda uyan oturum yoksa kod 0 ve boş liste döner. Hata kodlarının hepsinde çıktıyı atın. Kullanıcı siteyi kendisi yeniden seçene kadar beklenen `INSTANCE` değerini bırakmayın. Bu komut istemci bağlamaz ve yazma izni vermez. |
| `machine-join PIN --interactive` | makine masası | Açık bir yazma isteği ister. PIN'i yeniden denetler, yönetilen soketleri reddeder ve `-E -f ignore-size` ile bağlanır. `detach-on-destroy` ayarı `on` olmayan oturumu reddeder: tmux, oturum bitince terminali ve sonraki tuşu başka bir oturuma taşırdı. KOVAN buna bağlanma başlarken bakar; ayarı sonra biri değiştirirse eski tehlike geri gelir. Kendi görünümü buna bağlı değildir. |
| `machine-join PIN --interactive --own-window` | terminal | PIN'i verilen tek bir panelin özel görünümünü açar. Asıl oturumun yönetici klavye izni varsa `--interactive` yerine `--operator` kullanın. |
| `machine-join PIN --interactive --own-window --follow-pane` | terminal | Bir kabuk için aynısı: içinde programlar gelip giderken görünüm panelde kalır. |
| `machine-join PIN --interactive --own-window --fit` | terminal | Aynısı; başka kimse bakmıyorken panel bu terminalin boyutunu alır. |
| `machine-join PIN --interactive --own-window --beside` | terminal | tmux penceresini başka panellerle paylaşan bir panel için aynısı. |
| `machine-receive PIN` | `transfer` | Standart girdiden bir öneri okur, alındı ya da kod 0 ile `refused` yazar. |
| `machine-begin PIN ID` | başka bir bilgisayardaki pencere | O panelin klasöründe, aynı sunucuda bir kabuk açar ve tek satır yazar: `{"format":1,"id":ID,"pin":PIN,"session":NAME,"folder":PATH,"home_instead":false,"new":true}`. Yanıttaki `PIN` yeni paneldir. `ID`, `0-9a-f` işaretlerinden 32 tanedir ve her istek için yenidir; aynısı ikinci bir kabuk açmaz, `"new":false` ile ilkini verir. O klasörde artık program başlatılamıyorsa kabuk ev klasöründedir ve `home_instead` `true` olur. Sunucu başlatmaz, çağrının ortamından kabuğa hiçbir şey taşımaz; yönetilen bir sunucuyu ve artık uymayan bir PIN'i reddeder. Yolda kaybolan bir yanıt hiçbir şey söylemez: `machine-begun` ile sorun. |
| `machine-begun ID` | başka bir bilgisayardaki pencere | Hiçbir şey açmaz. Bu ID'nin kabuğu çalıştığı sürece aynı satırı, yoksa `"pin":null` yazar. Birden çok panelde duran ya da kabuk çalışmayan bir panelde duran ID hatadır. |
| `machine-flow` | `flow --via` | Standart girdiden JSON dizisi okur ve Flow'un yanıtını yazar. |

### Bağımsız klavye görünümü

Listedeki altı sayılık PIN ile `kovan -S SOCKET machine-join PIN --interactive --own-window` kullanın. Çıkmak için Ctrl-] tuşlarına basın; bir yapıştırmanın ortasındaysa önce onun bitiş işareti gönderilir. `--own-window` olmadan, paylaşılan olağan bağlanma değişmez.

Bağımsız görünüm paneli renkleri, biçimleri, çizgileri ve şekliyle birlikte imleciyle, terminalin genişliğine kesilmiş olarak gösterir. Daha küçük bir terminalde panelin sonunu ve her zaman imleci gösterir; dar terminal imleçle birlikte yana kayar. Okunan metindeki bağlantılar, başlıklar ve pano istekleri geçmez; bağlantılar için `--links`, pano için `--copies` vardır, ikisi de aşağıda anlatılır. Görünüm, bir tuştan birkaç milisaniye sonra kaynağa yeniden bakar; hiçbir şey değişmiyorken daha seyrek, ama en az 0,4 saniyede bir. Yalnızca program yazarken saniyede en çok on iki, `--smooth` ile yaklaşık otuz görüntü gösterir. Bu, hatta iki kat veri demektir. SSH üzerinden görünüm açıp bunu isteyen program `ssh` için sıkıştırmayı da açmalı (`Compression=yes`) ve daha hızlı çıktıyı yalnızca aşağıda anlatılan görüntü alındılarıyla istemelidir. Bir tuş ya da terminalin yeni boyutu onu hemen uyandırır. Bir program ekranı çizmeyi sürdürdüğünü söylediği sürece (`ESC [ ? 2026 h`) son tamamlanmış görüntü kalır; görünüm bunu gördüğü andan başlayarak en çok 400 ms. tmux sunucusu yanıt vermezken, örneğin bilgisayar yük altındayken, son görüntü en çok 30 saniye kalır. Yanıtı gelmeyen bir tuş ise görünümü bitirir, çünkü ulaşıp ulaşmadığını kimse bilemez. Klavye baytlarını doğrudan bağlı panele iletir. Terminalinizden, programın istediği imleç tuşu ve fare kipleri istenir; üstte satır ya da solda sütun kesilmişse fare kipleri kapalı kalır. Kaynakta oturum ya da bağlı istemci oluşturmaz, seçimi ya da boyutu değiştirmez ve tmux ön ek komutu sunmaz. Başka bir istemci, bu klavyenin yönünü değiştirmeden pencere değiştirebilir.

Shift+Page Up, panelin geçmişini yalnızca sizin görünümünüzde açar. Shift+Home ilk satıra, Shift+End güncel ekrana gider. Ctrl+Shift ile yukarı veya aşağı ok birer satır ilerler. Geçmişte Page Up, Page Down, oklar, Home ve End tuşlarını Shift olmadan da kullanabilirsiniz. Son satır ne kadar geride olduğunuzu gösterir.

**Yazmadan veya yapıştırmadan önce Shift+End ile güncel ekrana dönün ve komut istemini kontrol edin.** Normal bir tuş geçmişten çıkmanızı sağladığında, aynı anda okunan tuşların arasında Enter varsa KOVAN bu grubun tamamını atar. Komut istemini gördüğünüzde yanıtı tekrar yazın. Ctrl-C ve işaretli yapıştırmalar iletilir.

Geçmişe bakarken program geçmişi temizler veya alternatif ekrana geçerse siz dönene kadar son satır kalır. Yeni çıktı geldikçe satırlar yerlerini korur. Genişlik değişirse satırların bölündüğü yer değişebilir. Düzenleyiciler gibi alternatif ekran kullanan programlar kendi tuşlarını işler. Bazı terminaller Shift+Page Up tuşunu kendilerine ayırır. GNOME Terminal bu tuşu görünüme iletir.

İşaretsiz yapıştırma ile hızlı yazılan metin birbirine benzeyebilir. Tek okumada gelen kısa metnin boş olmayan ilk iki satırında da boşluk dışında en az ikişer görünür karakter varsa KOVAN bunu yapıştırma olarak algılar. Örneğin `one` + Enter + `two` panele eksiksiz ulaşır. `yes` + Enter + `x` ise panele gönderilmeden güncel ekrana döndürür. Ayrı bir okumada gelen tuşlar programa ulaşabilir.

Bu görünümün kullandığı öteki ekranda pek çok terminal fare tekerleğini ok tuşuna çevirir; ajan da bunu bir seçim sanabilir. Görünüm bunu kapatır (`?1007` kipi); tekerlek orada bir şey yapmaz. Görünümü saran bir pencere, program fareyi istememişken tekerleği fare bildirimi olarak verebilir: bir adım yukarı için `ESC [ < 64 ; column ; row M`, aşağı için 65. KOVAN Desktop böyle yapar. Her bildirim üç satır kaydırır. Bir program öteki ekrandayken bir şey yapmaz ve hiçbir zaman yazılmaz.

Görünüm, panelin parantezli yapıştırma kipini izler. Hem uygulama hem terminaliniz destekliyorsa yapıştırılan satırlar tek bir yapıştırma işareti çiftinin içinde gelir. Yoksa her satır sonu Enter gibi davranabilir. Bir program iki bakış arasında yapıştırma kipini değiştirirse, bir komut satırının her satırda ve `vi`'nin her iki noktada yaptığı gibi, yazılanlar yeni kiple gönderilir. Bir yapıştırma ise hiçbir zaman yapıldığı kipten başka bir kiple gönderilmez; bu, görünümü durdurur. Yalnız bir komutun hemen ardından gelen işaretli yapıştırma bekler: Kabuk, işaretleri yalnız komut satırında ister; bu yüzden yapıştırmanın ilk parçası bir sonraki komut satırını en çok 300 ms bekler ve oraya eksiksiz varır. Kipi bilmek için görünüm her böyle değişikliğin ardından bir durum sorusu (`ESC [5n`) koyar ve terminalinizin yanıttan önce gönderdiğini eski kipte yapılmış sayar. O zamana kadar Escape tuşu bekler, çünkü kesilmiş bir yapıştırma işareti aynı baytla başlar. İki saniye içinde yanıt vermeyen terminal, hiç vermeyecek sayılır. İşaretsiz metin; içindeki bir satır sonunun ardından başka metin geliyorsa, tek okumada 32'den çok harf geldiyse ya da böyle bir yapıştırmanın bir bölümünden hemen sonra satır sonu geldiyse yapıştırma sayılır. Bu yüzden sonuyla birlikte kopyalanmış tek bir kısa satır, elle yazılmış gibi görünür.

Böyle bir metin, terminaliniz programın işaret istediğini öğrenmeden önce gönderilmişse, örneğin bir komut çalışırken bağlantı duraklamış ve siz iki satır daha yazmışsanız, işaretleri görünüm kendisi koyar. Program metni yapıştırma olarak alır: Metin komut satırında durur, hiçbir bölümü kendiliğinden çalışmaz, bir sonraki Enter çalıştırır. Bunun için kabuğun komut satırında yapıştırma işareti istemesi gerekir; zsh ve yeni bash ister. macOS'un eski bash'i (3.2) bu işaretleri tanımaz ve böyle satırları hemen çalıştırır. Bu yüzden bir programın okuması için önceden yazdığınız satır, örneğin bir parola, program o arada bitmişse komut satırında herkesin göreceği biçimde durabilir: Enter tuşuna basmadan önce bakın. İçindeki denetim tuşları, örneğin Ctrl-C, tuş olarak gider. İçinde Escape bulunan metin reddedilir ve bu, görünümü durdurur.

Görünüm, `snapshot` ile aynı süreç kimliğine (PID ve başlama zamanı) bağlanır. Bu kimlik değişince ya da okunamaz olunca durur; öndeki bir iş terminali kabuğuna geri verince de. Linux'ta ve macOS'ta çalışır. `snapshot` bir süreci tanıyamıyorsa `--own-window` girdiyi reddeder.

`--follow-pane` ile görünüm, bir terminal gibi yalnızca panele ve onun ilk sürecine bağlanır. Bunu bir kabuk için kullanın: panelde programlar gelip gider, görünüm kabukla birlikte biter. **Bir ajan için kullanmayın.** Ajan bitince ona yazdığınız, arkasındaki kabuğa ulaşır ve kabuk onu çalıştırır. `snapshot --views` böyle bir görünümü, gösterdiği panelle birlikte listeler ve tuşlarını alan program hakkında bir şey söylemez: pencere, iki okuma arasında panelin `process` alanını karşılaştırır. `less` ve `vim` gibi öteki ekranı kullanan bir program varken terminal tekerleği ok tuşuna çevirir ve program kayar.

`--sight` ile terminal, görünümün ekranda olup olmadığını bildirir. Örneğin başka bir sekmeye geçince `ESC [ 2 t`, geri dönünce `ESC [ 1 t` gönderir. Terminaller bu dizileri pencere simge durumuna küçültüldüğünde ve yeniden açıldığında kullanır. Tek seferde yazılan her dizi paneldeki programa ulaşmadan işlenir. Yapıştırılan metnin içindeyse metin olarak kalır. Gizli görünüm beş saniyede bir, yeniden görünür olduğunda ise hemen güncellenir. Terminali göstermeden ve tuş göndermeden önce `ESC [ 1 t` gönderin. Bu bildirim olmadan gelen bir tuş da görünümü uyandırır. Ekran değişmişse tuş yalnızca yeni görüntüyü getirir. Böylece henüz görmediğiniz bir soruyu yanıtlamazsınız. Bu seçeneği yalnızca bu dizileri gönderen bir programda kullanın. Elle açtığınız terminal bunları göndermez.

`--sight --present` ile görünüm, güncel ekranı çizdiğinde `ESC ] 5682 ; present ESC \` gönderir. Her `ESC [ 1 t` için geliş sırasıyla bir kez yanıt verir. Ekran değişmemiş olsa da yanıt gelir. Başka bir bilgisayardaki görünümü gösteren program bu yanıt gelene kadar tuşları bekletebilir. Aksi hâlde yavaş bir bağlantıda ekranda hâlâ görünen ama panelden kalkmış bir soru için Enter’a basabilirsiniz. Başka baytların gelmesi ekranın güncel olduğunu kanıtlamaz. Boyut değiştiğinde eski görüntü de yeniden çizilir. Panelde çalışan program bu yanıtı üretemez. Görünüm, programın çıktısından yalnızca metni ve renkleri aktarır.

`--sight --present --sizes` ile görünüm, paneli kendi terminalinden küçük kaldığında bunu bildirir; örneğin aynı ajana bir telefon da bakıyordur: `ESC ] 5682 ; size ; COLUMNS ; ROWS ESC \`. Değerler panelin boyutudur. Bildirim yarım saniye sonra bir kez, boyut yeniden değişirse bir kez daha gelir. `ESC ] 5682 ; size ; 0 ; 0 ESC \` panelin yeniden sığdığını söyler. Her şey yolundayken ve panel penceresini başka panellerle paylaşırken bir şey söylenmez. Boyutu kimin belirlediğini tmux bildirmediği için görünüm de söylemez.

`--sight --look` ile görünümün çevresindeki terminal kendi renklerini bildirir: `ESC ] 5682 ; look ; TEXT ; GROUND ESC \`. Önce yazının, sonra zeminin rengi gelir; her biri küçük harfli altı onaltılık basamaktır. Bildirim başlangıçta bir kez, renkler değişince yeniden gönderilir. Birçok program kendi renklerini seçmek için bunları sorar (`OSC 10`, `OSC 11` ya da açık veya koyu kip için `CSI ? 996 n`). tmux bu renkleri yalnızca bağlı bir istemcinin terminalinden bilir; görünüm ise istemci değildir. Bu yüzden görünüm renkleri `@kovan-look` panel seçeneğine yazar. KOVAN ile gelen tmux, bağlı bir terminal kendi rengini bilmiyorsa bu değerle yanıt verir. Değişikliği duymak isteyen programa (kip 2031), önde çalıştığı sürece haber verilir. Henüz hiçbir pencerenin göstermediği paneller, o sunucuda en son bildirilen renkleri alır; `--operator` ile açılan görünüm yalnızca kendi panelini değiştirir. Bunun için hiçbir şey başka renge boyanmaz. Bu yaması olmayan bir tmux ve daha eski bir KOVAN'ın başlattığı sunucu eskisi gibi yanıt vermez.

`--own-window --sight --smooth --frame-ack` ile değişen her görüntü, varsa `present` yanıtından önce, `ESC ] 5682 ; frame ; N ESC \` ile biter. Pencere görüntüyü aldığında klavye girdisinin içinde, tuşlarla aynı sırada ve yapıştırılan metnin dışında `ESC ] 5682 ; ack ; N ESC \` gönderir. `N` 1'den başlar; başında sıfır olmayan, 64 bitlik pozitif bir ondalık sayıdır. Yalnızca yanıtı beklenen görüntünün numarası sayılır. Görünüm beklerken de tuşları okur ve panele bakmayı sürdürür, sonra en yeni görüntüyü gönderir. En çok 400 ms bekler, ardından olağan hızına döner ve görüntüleri numaralamaya devam eder. Hızlı çıktı ancak son görüntünün alındısı zamanında gelirse geri döner. Alındı; çizimin yapıldığı, odağın orada olduğu ya da yazma izni verildiği anlamına gelmez. Görünürlük değişince `--present` kullanmayı sürdürün. `own_view` bu iki seçenekten birini içermiyorsa uzaktaki bir görünüm için `--smooth` ve `--frame-ack` seçeneklerinin ikisini de vermeyin.

`--sight --past` ile terminal, kullanıcının geçmişte ne kadar geriye gittiğini gösteren bir kaydırma çubuğu sunabilir. Kullanıcı çubuğu sürükleyebilir. Konum veya geçmişin uzunluğu değiştiğinde görünüm `ESC ] 5682 ; past ; BELOW ; MOST ESC \` gönderir. `BELOW`, ekranda görünen son satırın altında kalan satır sayısıdır. `MOST` bu sayının alabileceği en büyük değerdir. İlk değer sıfırsa güncel ekran görünür. İkisi de sıfırsa görüntülenecek geçmiş yoktur.

`ESC ] 5682 ; past ; N ESC \` ile `N` satır geriye gidin. `N` bir ile dokuz basamak arasında bir sayıdır. Sıfır güncel ekranı, geçmişin uzunluğunu aşan bir sayı en eski satırı gösterir. Fare tekerleğinde olduğu gibi yalnızca bu görünüm kayar. Paneldeki programa hiçbir şey gönderilmez. Görünüm gizliyse veya program alternatif ekranı kullanıyorsa kaydırma yapılmaz.

Görünüm her isteğe, ilgili ekranı çizdikten sonra bir kez yanıt verir. Konum değişmese bile yanıtın sonunda istenen değer bulunur (`ESC ] 5682 ; past ; BELOW ; MOST ; N ESC \`). Her iki ileti biçimi de geçerli konumu bildirir. İlk ileti gelene kadar iki değeri de sıfır sayın. Önceki isteğin yanıtını almadan yenisini göndermeyin. Kapanan görünüm yanıt vermez. Sıfır istediğinizde yanıt gelene kadar tuşları bekletin. Güncel ekranda henüz görmediğiniz bir soru olabilir. Sıfır dışındaki bir isteğin ardından ilk tuş yalnızca güncel ekrana döner. Bu dizileri yapıştırma işaretlerinin arasına koymayın. Orada metin sayılırlar.

`--sight --copies` verildiğinde görünümü gösteren terminal, panelde kopyalanan metni alır; bunu bir program ya da tmux'ın kopyalama kipinde bir kişi kopyalamış olabilir: `ESC ] 52 ; c ; BASE64 ESC \`. Metin bir kez ve eksiksiz gelir; görünümün iki bakışı arasında birden çok kopya yapıldıysa sonuncusu gelir. Bunun için [`kovan settings clipboard use`](#ayarlar) ve KOVAN'ın bundan sonra başlattığı bir sunucu gerekir; başka her yerde görünüm bir kez `ESC ] 5682 ; copied ; off ESC \` der ve metin gelmez. Görünüm yalnızca kendi panelinin metnini verir. Metin veremediğinde nedenini aynı biçimde söyler: Aynı anda başka bir panel de kopyaladıysa ya da tampon artık yoksa metnin kime ait olduğu bilinemez ve `unsure` gelir. Görünüm gizliyken kopyalananlar için `unseen`, bir mebibaytlık bir iletiye sığmayan, 786.426 bayttan uzun metinler için `long` gelir. Bir programın daha uzun iletisini tmux'ın kendisi atar ve bunu kimse öğrenemez. Görünüm açılmadan önce kopyalananlar sonradan gönderilmez. Bu yol yalnızca yazmak içindir: KOVAN hiçbir terminale panosunda ne olduğunu sormaz. Kopyanın panonuza geçip geçmeyeceğine görünümü gösteren program karar verir ve geçtiğini size göstermelidir.

`--sight --escape` ile terminal, Escape baytının ne zaman bir tuşu temsil ettiğini bildirir. Baytları Escape ile biten her tuşun hemen ardından aynı yazma işleminde `ESC ] 5682 ; escape ESC \` gönderir. Ok tuşları ve `ESC [ 1 t` gibi diziler de bu baytla başlar. Yavaş bir bağlantıda dizinin geri kalanı gecikebilir. Seçenek yoksa tek kalan Escape baytı 25 ms sonra tuş sayılır ve ajanın o anki işini keser. Seçenek açıksa görünüm kalan baytları en çok bir saniye bekler. Gerçek bir Escape tuşu, bildirimiyle birlikte geldiği için hemen iletilir.

`--links` ile görünüm, programın metne eklediği bağlantı adresini terminale iletir (`ESC ] 8 ; ; ADDRESS ESC \`). Terminal adresi açmadan önce kullanıcıya göstermelidir. Yalnızca eksiksiz `http` ve `https` adresleri iletilir. Adres en çok 2.048 karakter olabilir. Bir sunucu adı içermeli, bu adın önünde kullanıcı adı veya parola bulunmamalıdır. Yalnızca adreslerde geçerli karakterler kabul edilir. Diğer bağlantılarda yalnızca metin görünür. Bu seçenek kapalıyken hiçbir adres iletilmez. Bağlantı metni başka bir yeri işaret edebileceği için bu seçeneği açan program gerçek adresi kullanıcıya göstermelidir.

`--sight --answer` ile terminal, belirli bir soruya bir rakamla yanıt vermek için `ESC ] 5682 ; answer ; HASH ; N ESC \` gönderir. `HASH`, `kovan question` komutunun döndürdüğü `hash` değeridir. `N` ise 1 ile 9 arasında bir rakamdır. Görünüm soruyu yeniden okur. tmux yalnızca o okumadan sonra ajandan yeni çıktı almadıysa rakamı gönderir. Amaç, kullanıcının okuduğu soru yerine daha sonra gelen başka bir soruyu yanıtlamasını önlemektir. Zamanlamanın sınırları tablonun altında açıklanmıştır. Görünüm `ESC ] 5682 ; answered ; HASH ; WORD ESC \` ile karşılık verir.

| `WORD` | Anlamı |
| --- | --- |
| `sent` | Rakam ilgili soruya gönderildi. |
| `changed` | Soru değişti veya artık ekranda yok. Hiçbir şey gönderilmedi. |
| `moving` | Soru aynı kaldı ancak ekranın başka bir bölümü bir saniye boyunca sürekli değişti. Hiçbir şey gönderilmedi. |
| `refused` | Rakam seçenekler arasında yok, sorunun tamamı görünmüyor, panel kopyalama kipinde, görünüm gizli, ajan aynı soruya daha önce gönderilen rakama henüz karşılık vermedi veya tmux panelin çıktısını saymıyor (`pane_output_generation`). Hiçbir şey gönderilmedi. |

Bu bilgisayardaki herhangi bir görünümden bir rakam gönderildikten sonra ajan yeni çıktı verene kadar başka rakam gönderilmez. Aynı soruya ikinci bir rakam göndermek için ayrıca üç saniye geçmelidir. Bu sırada yeni bir soru geliyor olabilir. Panelin boyutu değişse de ekrandaki soru aynı kabul edilir. Panel son rakamı `@kovan-answered` seçeneğinde tutar. Bu görünümde klavyeden girilen tuşlar da ajan yeni çıktı verene kadar yanıt sayılır. Fare tıklamaları sayılmaz. Başka bir görünümden veya terminalden gelen tuşlar algılanmaz. Yanıt gelmezse rakamın gönderilip gönderilmediği bilinemez. Terminali kontrol edin.

Ajanın henüz yazmadığı bir kararı veya tmux’a ulaşmamış bir çıktıyı hiçbir program bilemez. Aralık 2026’da her 1–50 ms’de bir yeni soru gösteren bir test ajanıyla ölçüm yapıldı. Linux’ta 1.181 rakamdan 17’si en fazla 0,75 ms önce beliren bir soruya gitti. Yoğun bir Mac’te 188 rakamdan 4’ü en fazla 7,1 ms önce beliren bir soruya gitti. Ajan eski soruyu ve hareketli bir göstergeyi ekranda tutarak üç saniyeden uzun süre düşünürse kullanıcı ikinci bir rakam gönderebilir.

Yanıt iletisini yalnızca klavye odağına sahip görünüm kabul eder. Paneldeki bir program bu yolla yanıt veremez. Bu ileti gibi başlayan bir dizi yarım kalsa veya tanınmasa bile tuş sayılmaz. Yapıştırılan metnin içindeyse metin sayılır.

Yanıtı bekleyen program bir süre sınırı koymalıdır. Yapıştırma işaretleri arasındaki ileti metin sayılır. Bağlantıda bölünen bir ileti ise tuş olarak işlenebilir. Her iki durumda da yanıt gelmez. Birkaç saniye içinde yanıt alamazsanız görünümü kapatıp yeniden açın.

Kendi görünümü, panelin tmux penceresinde tek başına ya da KOVAN'ın kenar çubuğuyla durmasını ister. `--beside` ile birinin böldüğü bir penceredeki paneli de açar: yan yana iki ajan, her biri kendi görünümünde. Yalnızca bu paneli okur ve yalnızca ona yazar; siz yazarken yanında ne olursa olsun: başkaları bölünebilir, yer değiştirebilir, büyütülebilir, kapanabilir. `synchronize-panes` panelleri birbirine bağladığında, ister pencerede ister panelde, hiçbir şey göstermez ve yazmaz. Komşusu varken görünüm, `--fit` ile de hiçbir boyutu değiştirmez; panel yeniden tek başına kalınca `--fit` baştan başlar.

Görünüm hiçbir boyutu değiştirmez: terminalinizden küçük bir panel kalanını boş bırakır, büyüğünün bir bölümünü görürsünüz. `--fit` ile panel, terminalinizin her boyutu için bir kez ve başka bir görünüm değiştirdikten sonra siz yazınca yeniden, terminalinizin boyutunu alır. Bu yalnızca başka kimse bakmıyorken olur: bu pencerenin bulunduğu bir oturuma bağlı tmux istemcisi yoktur, pencerede bu panel tek başına ya da genişliğini koruyan KOVAN kenar çubuğuyla durur ve görünüm başlamadan önce ya da sonra kimse pencereye kendi boyutunu vermemiştir (`resize-window` ile olduğu gibi pencerede `window-size`). 40 sütundan ya da 10 satırdan küçük terminal hiçbir şeyi değiştirmez. Görünüm arkasında bir ayar bırakmaz: bağlanan bir sonraki istemci boyuta her zamanki gibi karar verir. Çıktığınızda panel son boyutunu korur.

Çıkmak için Ctrl-] kullanın ya da görünümü durdurmak için TERM gönderin. TERM, HUP, INT ve QUIT de içinde, çıkarken görünüm okunmamış girdiyi atar ve terminali eski haline getirir. Terminale imlecinin yerini sorar ve yanıta kadar, açık bir yapıştırmanın sonuna kadar ve bir an hiçbir şey gelmeyene kadar her şeyi atar. Bu, terminal gönderdiği sürece devam eder; ekrandaki bir satır bunu söyler. Hiç yanıt vermeyen terminalde, 2 saniye bir şey gelmeyince biter.

Bir duraklama, yapıştırmanın bittiğini kanıtlamaz; işaretsiz bir yapıştırmanın da görünümün görebileceği bir sonu yoktur. Bu yüzden görünüm, ancak yolda bir şey olmadığını kanıtlayabiliyorsa kendiliğinden çıkar:

| En son ne geldi? | Çıkarken |
| --- | --- |
| Hiçbir şey ya da yalnızca adı olan tuşlar, denetim tuşları ve fare | çıkar |
| Metin; hepsi program yapıştırma işareti isterken geldi ve terminaliniz bunları koyduğunu söyledi | çıkar |
| İşaretlerinin arasında bir yapıştırma ve sonunun ardında hiçbir şey | çıkar |
| Bu kanıt olmadan, ne kadar az olursa olsun herhangi bir metin; görünüm kendiliğinden ya da TERM ile bitse de | sorar |
| Terminal artık yanıt vermiyor | 2 saniye sonra sorar |
| Bitiş işareti gelmemiş bir yapıştırma | işareti bekler |
| `--last` ile açılmış ya da KOVAN Desktop gibi bir programın kendisi için açtığı görünümde ne gelirse gelsin | hemen çıkar: terminal onunla birlikte biter |

`--last` ile görünümü başlatan, ondan sonra terminali kimsenin okumayacağını söyler. Bunu yalnızca başlatan bilebilir: klavyeye giden yolun tamamı görünümle birlikte bitmelidir. Onu elle SSH üzerinden ya da bir çoğullayıcı panelinin ilk programı için kullanmayın; orada bir kabuk ya da komşu okumayı sürdürür. `--last` olmadan son satır, `--view` ile açılmış ve terminalinin ilk programı olan bir görünüm için geçerlidir; `SSH_CONNECTION`, `SSH_TTY`, `TMUX`, `STY` ve `ZELLIJ` değişkenlerinin hiçbiri, tuşların başka bir terminalden geldiğini söylemiyorsa.

Görünüm başlarken terminalinizden yapıştırma işareti ister ve bunları şu anda koyup koymadığını sorar (`ESC [?2004$p`). Hayır diyen ya da bu soruyu bilmeyen terminal kanıt vermez; orada görünüm her metinden sonra sorar. GNOME Terminal, tmux 3.8 ve KOVAN Desktop yanıtlar. Hiçbir soru, görünümle terminaliniz arasındaki bir programın ötesini göremez: işaretleri bilen bir çoğullayıcı, çevresindeki terminal hiç koymasa da kendi adına yanıt verir.

Son satırda sorar: `Çıkmak için 4821 yazın`. Rakamlar her seferinde yenidir. Yarım saniye başka bir şey gelmedikten sonra sayılırlar; Enter dışında başka bir tuş onları siler. Rakamlar yazılmazsa görünüm, 30 saniye hiçbir şey gelmeyince çıkar. macOS'ta görünüm Linux'takinden daha sık sorabilir, çünkü oradaki terminal bir seferde daha az verir ve görünüm bir yapıştırmanın bittiğini her zaman anlayamaz. Bundan sonra gelen, görünümün arkasındaki programa ulaşır; bir kabuk onu satır satır çalıştırır. Metnin ardından TERM gönderen bir betik terminali kapatmalı, beklemeli ya da KILL kullanmalıdır. Büyük bir metni bu görünüme değil, programın kendi penceresine yapıştırın.

Görünümün çevresindeki terminali artık kimse okumuyorsa, örneğin penceresi donmuşsa, TERM, HUP, INT ve QUIT onu yine de bitirir: Orada iki saniye hiçbir şey kımıldamazsa okunmadan kalan atılır. Yavaş okunan bir terminal ise hepsini alır.

SIGKILL temizlik yapamaz. Görünüm 256 baytlık parçalarla önceden okur (süreçte en çok 16 KiB sırada bekler), ama zorla sonlandırma terminali ham kipte ve okunmamış metni çağıranın girdi kuyruğunda bırakabilir. Çıkıştan sonra gelen baytlar da çağırana gider.

Pencerede girdisi açık tam bir canlı panel bulunmalıdır; yanındaki KOVAN kenar çubuğu sayılmaz. Hem pencerede hem panelde `synchronize-panes` ayarını `off` yapın. Panele özel bir ayar, eşitlenmiş bir pencereyi geri açamaz. Pencereyi bölmek ya da eşitlemeyi açmak görünümü bitirir ve bekleyen girdiyi atar. Kopyalama kipine girmek, bağlı sürecin değişmesi ya da panelin kapanması da görünümü bitirir. Yönetilen sunucu etkileşimli erişimi yine reddeder. Yönetici erişimi, asıl soketi ve oturum adını kullanır. Bir değişiklikten sonra yeni bir PIN ile açıkça yeniden bağlanın.

## Panel seçenekleri

KOVAN panel başına durumunu tmux kullanıcı seçenekleri olarak saklar. Ajanı başlatan betikler `@kovan-agent` (algılamada kullanılan ajan adı) ve `@kovan-name` (gösterilen etiket) yazabilir. Ötekileri KOVAN yazar: `@kovan-sidebar`, `@kovan-session`, `@kovan-ending`, `@kovan-sample`, `@kovan-report`, `@kovan-task`, `@kovan-lane`, `@kovan-unsaved` (düzenin neden kaydedilmediği).

## Etkinlik ve yalnızca okunan masa

Olağan masa, kaynak sunucu başına tek kopya kilidi tutar. `desk` de `desk --monitor` da panelleri bağlanmadan listeler. Etkinlik dosyası, etkileşimli bağlanmayı önleyebilir. Her `[[machine]]` kaydı başlangıçta yalnızca izler. `input = true` ayarını yalnızca yazmak istediğiniz kişisel bir bilgisayar için yapın. Yönetilen bilgisayarlar etkileşimli bağlanmayı her zaman reddeder.

### Etkinlik dosyası

Arka plandaki bir işi bildirmek için `KOVAN_ACTIVITY_FILE` ile verilen tam yolda tek bir özel JSON nesnesi yayımlayın. Kurulu bir KOVAN onun yerine kurulum ön ekindeki (`kovan` programını tutan klasörün üstü) `lib/kovan/activity.toml` dosyasını okuyabilir; içinde ikisi de tam yol olan `socket` ve `file` metin alanları bulunur ve kuralı yalnızca eşleşen soket için geçerlidir. `KOVAN_ACTIVITY_FILE` önce gelir ve bütün soketler için geçerlidir. Sıradan bir dosya olmayan, 8 KiB'yi aşan ya da okunamayan bir `activity.toml` yine de etkinlik denetimini, veri olmadan, açar; yani güvenli tarafta kalır.

JSON dosyası en çok 64 KiB'lik sıradan bir dosya olmalı (bağlantı olamaz) ve tam üç üye içermelidir: saniye olarak Unix zamanı (`observed_at`), tmux sunucusunun tam soket yolu (`socket`) ve iş sayıları 0–40 arasında olan benzersiz oturum/pencere çiftlerinin listesi (`seats`). Oturum ve pencere adları yazdırılabilir, en çok 256 karakterdir ve tmux'taki adlarla birebir eşleşir. Aşağıdaki örneğin süresi bilerek geçmiştir.

```json
{"observed_at":1,"socket":"/example/server.sock","seats":[{"session":"studio","window":"review","jobs":1}]}
```

Bir gözlem, ancak soketi panelin sunucusuyla eşleşiyorsa, en çok 30 saniyelikse ve gelecekten değilse sayılır. Bilinmeyen üye, yinelenen çift ya da 40'ın üzerinde bir sayı dosyanın tamamını geçersiz yapar.

### Birleşik durum

- `state`; `list`, `board`, `inbox`, `wait`, Home, kenar çubuğu ve masa listesi için kanıtları birleştirir. Arka planda süren herhangi bir iş (`jobs` 0'dan büyük), boşta, belirsiz, çalışan ya da bitmiş bir paneli `working` yapar. Sizi bekleyen ve kapalı durumları önceliğini korur. Etkinlik denetimi açıkken penceresi için taze sayısı olmayan `idle` bir panel `unknown` görünür. 0 sayısı `idle` durumunu değiştirmez.
- `pane_state` terminalden okunanı korur. Nedeni için `state_source` (`pane`, `report`, `background` ya da `activity`), `state_reason` (algılama kuralı ya da `active_background_jobs`, `unmapped_worker`, `activity_unavailable`, `idle_title_without_empty_composer`), `activity_observed_at`, `job_count` ve `activity_status` (`disabled`, `fresh`, `unmapped`, `unavailable`) alanlarına bakın. Bulunmayan sayı (`null`) sıfırla aynı değildir.
- Listede olmayan bir çalışan ya da ulaşılamayan etkinlik dosyası boşta sayılmayı engeller: Flow, işi yalnızca terminal durumu da birleşik durumu da boşta olan ve etkinlik denetimi kapalı ya da sıfır işle taze olan bir panele verir. Hazır satırı eşleşmeyen bir başlık kesin değildir (`unknown`). Codex'te `↓ Back to bottom` ya da `↓ Bottom` gibi bir kaydırma işareti varken eski bir soruyu okuyor olabilirsiniz. Güncel bir işaret yoksa KOVAN `unknown` (`codex_scrolled`) bildirir. Başlık Codex'in çalıştığını gösteriyorsa `working`, `Action Required` diyorsa `blocked` görünür. En alta dönüş işaretinin altında bir soru tüm seçenekleriyle görünüyorsa Codex yanıtınızı bekler (`blocked`). Güncel yazı alanını görmek için en alta dönün. Eksik ya da eski bir etkinlik dosyası işe izin veremez.
- `roster --local --json` ayrıca adı T, sayı, tire ve kod adından oluşan kayıtsız yerel pencereleri bildirir; bunlarda `registered=false` ve `agent_ready=false` olur. `list` içindeki isteğe bağlı `codename`, böyle bir pencere adından alınan aynı gösterim etiketidir ve hiçbir yetki vermez.
- `list` ve `inbox`, açıkça seçilmedikçe o anki oturumu kullanır. `inbox --all --stale` en az dört saatlik bekleyen devirleri gösterir. Milisaniye olarak yaş ve `needs_review` işareti yalnızca bilgidir. KOVAN eski bir isteği sessizce silmez ya da kabul etmez.

### Listede

Arka planda işi olan satırda `N İŞ` yazısı görünür (İngilizce `N JOB` veya `N JOBS`). Dar listede `N◆` görünür. Tanınan bir ajanın etiketinden önce `◇` varsa pencere geçerli etkinlik dosyasında yoktur. Etiketten önce `?` varsa etkinlik dosyasına ulaşılamamıştır. Etiketten sonra `?` varsa başlık ajanın boşta olduğunu belirtir ancak yazı alanının boş olduğu doğrulanamamıştır. En alttaki satır seçili işaretin anlamını açıklar.

<!-- en: a88d6ac7d7e0 -->
