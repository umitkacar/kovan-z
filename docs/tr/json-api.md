[KOVAN](../../README.tr.md) / [Belgeler](README.md) / [Komut başvurusu](cli.md) / [English](../json-api.md)

# Otomasyon için JSON arayüzleri

## Kurulumun hazır olması

`kovan doctor --json` ve `kovan check-up --json`; `schema` (1), `version`, `os`, `arch`, `ready`, `checks` ve KOVAN'a kendi yerlerini veren [değişkenleri](settings.md#dosyalar-nereye-yazılır) sayan `places` alanlarını bildirir. `checks` öğelerinde `id`, `status` (pass, info, optional, fail), `message` ve `fix` bulunur. Başarısızlık 1 kodunu döndürür, JSON belgesi yine yazılır. İsteğe bağlı `--smoke`, ayrı bir tmux oturumuyla yapılan denetimi ekler. [Kurulum denetimi](cli.md#kurulum-denetimi)

Bu sayfa KOVAN 0.9.0-alpha.24 sürümünün makine tarafından okunabilen çıktılarını alan alan açıklar. Alanlar `src/` içindeki kodun ürettiği biçimde gösterilmiştir. Komutların yazımı ve çıkış kodları için [cli.md](cli.md) sayfasına bakın.

## Ortak kurallar

- **Komut başına tek belge.** Her komut tek bir JSON değeri ve ardından satır sonu yazar. Ayrıksı olanlar, satır başına bir JSON nesnesi yazan `flow watch` ve `flow serve` komutlarıdır (JSON Lines).
- **Önce çıkış koduna bakın.** `inbox`, `machines` ve `fleet`, eksik bir sonucu bütünüyle yazar ve sonra 1 ile biter. `wait --json`, 0 ve 124 için sonuç yazar, 1 için hiçbir şey yazmaz. Öteki her başarısızlık standart hataya yalnızca `kovan: MESSAGE` yazar.
- **Zamanlar**, başka türlü belirtilmedikçe Unix başlangıcından beri geçen milisaniyedir (`captured_ms`, `created`, `updated`, `at_ms`, `heartbeat_ms`, `sampled_ms`). Makine PIN'leri tmux sunucusunun başlama zamanını saniye olarak taşır; `activity_observed_at` da saniyedir.
- **Anahtar sırasının anlamı yoktur.** Bazı nesneler tanım sırasıyla, bazıları anahtara göre sıralı çıkar.
- **Kimlikler:** paneller `%N`, pencereler `@N`, oturumlar `$N`, devirler `h` + rakamlar. Adlar (oturum, bilgisayar, proje, çalışan, beceri, görev ve istek kimlikleri) şu kurala uyar: 1–48 ASCII harf, rakam, `_`, `-`; `-` ile başlayamaz.
- **Metin alanları veridir.** tmux, panel bilgilerinden C0 denetim karakterlerini çıkarır; `inbox`, `fleet`, `machines` ve `roster` öteki denetim ve yön karakterlerini de U+FFFD ile değiştirir. `list` ve `home --json` bu ikinci geçişi yapmaz. Bu alanları bir terminalde ya da sayfada göstermeden önce temizleyin.
- **`detail` tanı içindir.** Bir kural kimliği ya da kısa bir nedendir. Sözleri sürümler arasında değişebilir. Kararlarınızı `state` alanına göre verin.

## Sürümler

`kovan observe claude|codex`, en çok 2 MiB'lik tek bir JSON belgesi okur. Önizleme; `version: 1`, `provider`, `dispatch: false` ve sıralı bir `observations` dizisi döndürür. Claude satırlarında `kind`, `process`, `job` ve `attention` bulunur. Codex, `scope` ve `signal` içeren tek satır döndürür. Eksik ya da bilinmeyen alan hiçbir zaman hazır olmak anlamına gelmez. Bkz. [programların anlamları (İngilizce)](../agent-state-v2.md).

| Arayüz | Sürüm işareti | Not |
| --- | --- | --- |
| `list`, `classify`, `inbox`, `wait`, `home --json` | yok | KOVAN'ın kendi sürümü geçerlidir (`kovan --version`). |
| Devir kayıtları (`handoff`, `accept`, `cancel`, `restore`, `history`, `handoffs.json`) | yok | İsteğe bağlı `transfer` üyesi yalnızca `transfer` ile oluşturulmuş kayıtlarda bulunur. |
| `snapshot` | `version: 1` | Bir alanı ya da anlamını kaldıran değişiklik sürümü yükseltir. Bilinmeyen sürümü veri yok sayın. |
| `machines --json`, uç listesi, aktarma önerisi | `version: 1` | Uçlar, başka sürümdeki bir listeyi ya da öneriyi reddeder. |
| `flow --via` alışverişi | `version: 1` | Çağıran denetler. |
| Flow defteri | dosya adı `flow-v1.json` | İç saklama, API değildir. |

0.9.0-alpha.24 bir ön sürümdür. Aşağıdaki alanlar ileride değişebilir. Alpha.2 ile `list` çıktısına etkinlik alanları, gelen kutusundaki devirlere `age_ms` ve `needs_review`, kadro satırlarına `registered`, Flow çalışanlarına `server` eklendi. Çıktıyı okuyan programlar bilmedikleri alanları yok saymalıdır. KOVAN bilgisayarlar arasında daha katı kurallar uygular. Makineler dosyasında, önerilerde, alındılarda ve PIN’lerde bilinmeyen alanları reddeder. Bu yüzden her uçta aynı KOVAN sürümünü çalıştırın.

## `list`

`kovan [-L|-S] [-t SESSION] list`, oturumun kenar çubuğu dışındaki her paneli için bir nesne içeren **Pane** dizisi yazar.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `id` | metin | Panel kimliği, `%N`. Yalnızca bu sunucuda ve yalnızca o yeniden başlayana kadar geçerlidir. |
| `name` | metin | Varsa `@kovan-name`, yoksa `AGENT %N`, o da yoksa `COMMAND %N` (komut yoksa `shell %N`). |
| `window` | metin | `WINDOW_INDEX WINDOW_NAME`. |
| `report` | metin ya da null | Temizlenmiş `@kovan-report` metni (`TIMESTAMP_MS/AGENT/STATE`); yoksa ya da boşsa null. Saklanan bildirim, durum üzerindeki 30 saniyelik etkisinden uzun yaşayabilir. |
| `agent` | metin ya da null | Ajanın ortak adı (`claude`, `codex`, `gemini`, …) ya da null. |
| `kind` | metin | Panelde neyin çalıştığı, sürecinden tanınır: `agent` varsa `agent`; öndeki komut bilinen bir kabuk (`bash`, `zsh`, `fish`, …) ya da bilinen bir terminal aracı veya göstergeyse (`htop`, `top`, `watch`, `less`, `vim`, `k9s`, …) `terminal`; değilse `unknown`. Terminal komutlarının listesi kapalıdır (`src/detect/mod.rs` içinde `terminal_command`): `node`, `python` ya da `ssh` gibi yorumlayıcılar ve sarmalayıcılar listede yoktur; bu yüzden bir sarmalayıcının ardındaki ajan `terminal` değil `unknown` görünür. `kind`, `state` alanından bağımsızdır: `terminal` bir panel çoğunlukla `unknown` (`terminal process`), arka plan işi varken `working`, süreci kapanınca `down` okunur. Kenar çubuğu, Home ve masadaki **TERM** etiketi daha eski ve daha geniştir: `kind` ne olursa olsun, ajanı olmayan her `unknown` paneli işaretler. |
| `state` | metin | Birleşik durum `working`, `blocked`, `idle`, `done`, `down` veya `unknown` değerini alır. Etkinlik dosyası durumu değiştirmediyse değer `pane_state` ile aynıdır. |
| `detail` | metin | Neden: `pane process exited`, `pane_report`, `local_demo`, `pane in mode`, `terminal process` (`terminal` bir panel), `unrecognized process` (ne ajan ne bilinen bir terminal komutu), `snapshot unavailable` ya da bir algılama kuralının kimliği. |
| `draft` | doğru/yanlış, isteğe bağlı | Yalnızca `true` olduğunda bulunur. Ajan boşta ancak yazı alanında gönderilmemiş bir satır var. Ekranda **HAZIR ✎** (İngilizce **STANDBY ✎**) görünür. `state` yine `unknown`, `detail` ise `composer_has_text` olur. Bu alana yeni bir ileti gönderirseniz taslağı da göndermiş olursunuz. Taslak varken ajanın boşta olduğu doğrulanamıyorsa alan yer almaz. Eski sürümlerde de bu alan yoktur. |
| `active` | doğru/yanlış | Etkin pencerenin etkin paneli. |
| `attention` | doğru/yanlış | Kenar çubuğunun ilk taramada işaretleyeceği panelleri gösterir. Bunlar etkin olmayan ve sizi bekleyen, kapanmış ya da işini bitirdiğini bildiren ajan panelleridir. Tek bir tarama, açık bir kenar çubuğunun izleyebildiği çalışmadan boşa geçişleri göstermez. |
| `task` | metin | `@kovan-task`, yoksa boş. |
| `lane` | metin | Sabitlenmiş pano sütunu (`todo`, `doing`, `review`, `done`) ya da kendiliğinden yerleşim için boş. |
| `pane_state` | metin | Etkinlik kanıtı uygulanmadan önce terminalden okunan. |
| `codename` | metin ya da null | Pencerenin adı `T` + sayı + `-` + `NAME` ise ve `NAME` ad kuralına uyuyorsa `NAME`, değilse null. Yalnızca gösterim etiketi. |
| `job_count` | tam sayı ya da null | Taze ve geçerli bir etkinlik dosyasının bu oturum ve pencere için bildirdiği arka plan işleri. Böyle bir sayı yoksa null; bu 0 ile aynı değildir. |
| `activity_status` | metin | `disabled` (bu soket için dosya yok), `fresh` (sayı bulundu), `unmapped` (dosya geçerli, bu pencere yok), `unavailable` (denetim açık, ama dosya yok, geçersiz, eski ya da başka bir soket için). |
| `activity_observed_at` | tam sayı ya da null | Geçerli bir dosyanın `observed_at` değeri, Unix saniyesi. |
| `state_source` | metin | `pane` (ekran, süreç ya da kip), `report` (taze bir `kovan report`), `background` (0'dan çok iş) ya da `activity` (dosyanın boşta saymadığı panel). |
| `state_reason` | metin | `detail` ya da `active_background_jobs`, `unmapped_worker`, `activity_unavailable`, `idle_title_without_empty_composer`. |

Etkinlik alanları ve kuralları [cli.md](cli.md#etkinlik-ve-yalnızca-okunan-masa) sayfasındadır. Nesnenin içine düzleştirildikleri için en başta gelirler.

```json
[{"pane_state":"unknown","codename":null,"job_count":2,"activity_status":"fresh","activity_observed_at":1797376347,
  "state_source":"background","state_reason":"active_background_jobs","id":"%0","name":"cat %0","window":"0 work",
  "agent":null,"kind":"terminal","state":"working","detail":"terminal process","active":true,"task":"Write docs","lane":""}]
```

## `snapshot`

`kovan [-L|-S] snapshot [--names] [--clients] [--views] [--operator]`, tmux sunucusunun tamamı için ya da `--operator` ile kurulu iznin oturumları için tek bir nesne yazar. Yalnızca okur ve `-t SESSION` almaz.

Kökteki isteğe bağlı `host` alanı, bilgisayarların karıştırılmasını fark etmek için KOVAN'a özgü, içi okunamayan bir ipucudur. Linux'ta KOVAN, uygulamaya özgü değeri `/usr/bin/systemd-id128` programına sorar ve 32 küçük harfli onaltılık rakam döndürür. Kullanılabilir bir sağlayıcı ya da makine kimliği yoksa alan bulunmaz ve anlık görüntü yine başarılı olur. Sürüm 1 değişmez. Ne ham sistem kimliği ne de arama ayrıntıları döndürülür.

`host` yoksa o görüntü için bilgisayarı **bilinmiyor** sayın. Süre dolması ya da eksik bir yanıt, alanı bir çağrıda düşürüp sonrakinde bırakabilir. Yalnızca yokluğu, bilgisayarın değiştiği anlamına gelmez.

Yetkili bir `--operator` görüntüsü, izin tek oturumu kapsasa bile varsa aynı ipucunu içerir. İpucu tmux yeniden başlatmalarında aynı kalır. Aynı makine kimliğini taşıyan kopyalar onu paylaşır ve bir bilgisayar yanlış değer bildirebilir. Onu asla bir bağlantıyı doğrulamak ya da girdiye izin vermek için kullanmayın. SSH anahtarını ayrıca denetleyin.

`--clients` ile kökte `clients` de bulunur: `{client_pid, created_s, pin}` dizisi. Her satır; PID'si, oluşturulma zamanı (Unix saniyesi) ve etkin panel PIN'i okumadan önce ve sonra eşleşen bir tmux istemcisini anlatır. PIN, `panes` içinde de bulunmalıdır. Bağlı istemcisi olmayan sunucu boş dizi döndürür. Seçenek yoksa alan bulunmaz.

Yalnızca o sunucudaki tmux istemci sürecini eşleştirin. Yerel bir SSH süreç kimliği uzak bir istemciyi tanıtamaz. Eşleşmeyen istemcileri ve değişmiş bağlantıları atın. Odak değişince yeniden bakın ve eski örnekleri geçersiz sayın. Uçların eşleşmesi, aradaki sürede başka yere gidip dönmeyi fark edemez. Bu gözlem hiçbir zaman girdiye izin vermez.

`--follow` ile program açık kalır ve cevap verir; böylece bütün gün soran bir görünüm her okuma için yeni bir program başlatmaz. Kendiliğinden hiçbir şey yazmaz. Her nesne için standart girdisine bir satır yazın:

| Satır | Cevap |
|---|---|
| `now N` | Hemen: her şey, satır geldikten sonra okunur |
| `wait N` | Bir durum değişince ya da en geç bir saniye sonra |

`N` satırdan satıra büyüyen bir tam sayıdır ve nesnede `request` olarak geri gelir. Yeniden sormadan önce cevabı bekleyin. Yeni bir satır eskisini geçersiz kılar: eskisi cevap almaz. Bir durumun yaşını, satırı yazdığınız andan başlayarak sayın. Program; girdisi kapanınca, 60 saniye boyunca satır gelmeyince ve KOVAN güncellenince biter. İlk sunucunun yerini başka bir sunucu aldıysa çıkış kodu 3, satır yanlışsa ya da bir okuma başarısız olursa 1'dir. O zaman yeniden başlatın.

Linux'ta ve macOS'ta `snapshot --views` ayrıca `views` döndürür: `{word_hash, created_s, pin}` dizisi. Her başlatma için 32–64 küçük harfli onaltılık karakterden yeni, rastgele bir dizi üretin ve `--view WORD` olarak `machine-join PIN --interactive` komutuna ya da onun yönetici biçimine, `--own-window` olsun olmasın, ekleyin. Bu söz aynı zamanda bir taahhüttür: görünüm, klavyeye giden yolun tamamında, onunla birlikte biten bir terminalin ilk programıdır. O zaman kendi görünümü hemen çıkar ve yolda bir yapıştırma olup olmadığını sormaz ([bağımsız klavye görünümü](cli.md#bağımsız-klavye-görünümü)). **ASCII metnin**, satır sonu olmadan, küçük harfli SHA-256 değerini karşılaştırın. Kayıt zamanı Unix saniyesidir. Eksik, belirsiz, eski ya da eşleşmeyen bağlantıları atın. İki komut için de aynı hesabı ve aynı yerel durum klasörünü kullanın.

`own_view`, bu sistemde `machine-join` komutunun bağımsız görünüm için desteklediği seçenekleri ve komutları listeler. Örneğin `["--own-window","--follow-pane","--fit","--sight","--present","--last","--answer","--beside","--past","--links","--escape","find","name","name-input","begin","--copies","--smooth","--frame-ack","--sizes","--look","say"]`. Bağımsız görünüm desteklenmiyorsa liste boştur. Başında tire olmayan sözcükler desteklenen özellikleri belirtir. `find`, [`kovan find`](cli.md#find) komutunun, `name` ise [`kovan name`](cli.md#name) komutunun kullanılabildiğini gösterir. `name-input`, `kovan name` komutunun `--input` seçeneğini desteklediğini, `begin` ise [`machine-begin`](cli.md#i̇ç-komutlar) komutunun kullanılabildiğini gösterir. `say`, [`kovan say`](cli.md#say) komutunun bulunduğunu ve programının adı etiketinden farklı olan bir ajana da yazdığını belirtir. 0.9.0-alpha.17 bu komutu içerir ama o durumda yazmaz, bu yüzden listesinde `say` görünmez. `limited` alanı bulunan bir belgede `find`, `kovan find --operator`; `say` ise `kovan say --operator` anlamına gelir. Eski KOVAN sürümlerinde `own_view` alanı yoktur ve yalnızca `--own-window` desteklenir. `--last` kullanan program, görünüm SSH üzerinden başlatılsa bile kapandıktan sonra terminali başka hiçbir programın okumayacağını bildirir. [Bağımsız klavye görünümü](cli.md#bağımsız-klavye-görünümü)

**Girdi alındıları (deneysel).** `machine-join`, `--fresh-input` seçeneğini tanır ama `own_view` onu henüz saymaz; bu yüzden hiçbir pencere istemez. İstemeden önce uzak bilgisayarın listesine bakın. Bu seçenek `--own-window --sight --smooth --frame-ack --last` ile birlikte kullanılır. Onu hiç istemeyen eski bir istemci için hiçbir şey değişmez. Girdiler ve alındılar tek bir sıralı akıştan gitmelidir. Bütünüyle gösterilen her kareyi, değişmeyen bir karenin yenilenmesi de olsa, `OSC 5682;ack;F ST` ile bildirin. F, bu görünümün verdiği ondalık kare numarasıdır. Alıcı kendi saatini kullanır: bir saniyelik temel süreye ölçülen gidiş dönüş payını ekler ve üç saniyeyi aşmaz. Bir tuşun yaşı, alıcıya ulaştığı ana göre hesaplanır. Bildirilen karede soru yoksa tuş, alıcıya az zaman kalan meşgul bir bilgisayarda en çok iki saniye daha bekleyebilir. Bekleyen harfler programa birlikte gider: en çok 64 bayt, ve bir soru görülürken yazılmış bir harfle asla birlikte değil.

`OSC 5682;refused;stale;N ST` gelince girdi iletmeyi durdurun. N, reddedilen bölümdeki bayt sayısıdır. Satırın daha önceki bir parçası öteki terminalde duruyor olabilir. Reddedileni yeniden göndermeyin. Kişi güncel soruya bakıp reddi onayladıktan ve yazmayı bıraktıktan sonra, yeni bildirilen bir kareyle `OSC 5682;resume;F ST` gönderin. Yeni tuşları kabul etmeden önce `OSC 5682;resumed;F ST` yanıtını bekleyin. Olağan bir kare bildirimi bu kilidi hiçbir zaman açmaz.

Alındılar yalnızca iki durumda belirleyicidir. Birincisi, panelin önünde bir ajan durmasıdır. İkincisi, ekranda KOVAN'ın tanıdığı bir ajan sorusu varken orada görünmeyen bir ajanın bulunabilmesidir: ssh ve tmux gibi başka bir terminali gösteren bir programın arkasında ya da öndeki program, `xargs python3` gibi, kendi işinin içinde bir kabuk, node ya da Python başlattığında. Kabuk ve programları her tuşu bu seçenek yokmuş gibi alır; kapanmış bir ajanın son sorusu ekranda dursa bile. Orada kimin durduğu bilinemiyorsa, örneğin bir program yeni bitmiş ve kabuğu henüz dönmemişse, tuş bunun belli olması için en çok yarım saniye bekler. Bu süre dolarsa panelde bir ajan varmış gibi davranılır. Öndeki işin içinde başka bir program, `xargs claude` gibi, bir ajanı kendi adıyla başlattıysa ya da orada KOVAN'ın baktığı 128 programdan fazlası varsa da öyle davranılır. Bir tuş, karesi fazla eskiyse ya da ekranda artık başka bir soru duruyorsa reddedilir. Küçülen bir görüntü soruyu kesebilir. O durumda tuş ancak daha önce soru sorulmamışsa ve ajanın yazı alanı, imleç içindeyken bütünüyle görünüyorsa gider; bunun çizilmesi için en çok 0,3 saniye bekler. Tür, başlık, ayrıntı, komut ve seçenekler harfi harfine aynıysa soru aynı sorudur. İşaretli seçenek, o kareden sonra içine yazılan sözcükler kadar değişebilir; birden çok yanıt seçilebiliyorsa kutuların işaretleri de değişebilir. Durmadan yazan bir ajan da, ekranda soru yoksa Ctrl+C, Ctrl+\ ve Ctrl+Z tuşlarını alır. Bu tuşlardan biri reddedilen harflerin hemen ardından yazılmışsa, ekranda soru yoksa yine ulaşır; bunun için en çok iki saniye bekler. Harflerin reddi geçerli kalır; arkasından gelen başka her tuş, girdinin yeniden açılmasını bekler.

Alıcı, işaretli bir yapıştırmayı (bracketed paste) başında denetler. Reddedilen yapıştırmayı kapanış işaretine kadar okuyup atar, görünümü açık tutar. Kabul edilen bir yapıştırmada panelin, yazma izninin ve yapıştırma kipinin her parçada geçerli kalması gerekir. Bağlantı hatası yapıştırmayı yine de yarıda kesebilir. Kare numaraları yalnız o görünüm içindir; ne bir yetki belgesidir ne de bir insanın karar verdiğinin kanıtı.

İki örnekten biri defteri okuyamazsa `views` üyesinin tamamı bulunmaz, paneller yine gelir. Bu durumda klavye girdisini reddedin. Durdurulmuş bir görünüm sözünü korur ama sürene kadar listede yer almaz. Yeniden bağlandıktan sonra bir sözü asla yeniden kullanmayın.

Paylaşılan bir görünüm, pencere değişikliklerinde gerçek istemcisini izler. Bağımsız bir görünüm aynı paneli ve aynı ön süreci gerektirir. Kayıtlar iki örnekte de bulunmalıdır. Başka yere gidip dönme yine kaçabilir. Eşleşme yalnızca bir bağıntı ipucudur. Bilgisayarın kimliğini ve yönetici iznini ayrıca denetleyin, girdiden önce canlı hedefe yeniden bakın. Söz, süreç bilgilerinde görünür ve kabuk geçmişinde yer alabilir; asla parola ya da başka bir gizli bilgi kullanmayın. KOVAN yalnızca özet değerini ve sayısal bağlantı verisini, açılışa özgü bir parmak iziyle özel `views-v1.json` defterinde saklar. Bir yerel durum klasörünü en çok 256 etkin kayıt paylaşır. Sonraki bir kayıt ölüleri temizler. Anlık görüntü okumak o klasörü oluşturmaz ve değiştirmez. Linux'ta sürecin başlangıcı kanıtlanamıyorsa kayıt yapılmaz.

Her panel, panele özel ayarlar içinde olmak üzere tmux'un geçerli `synchronize-panes` seçeneğini doğru/yanlış olarak `synchronized` alanında bildirir. İki örnek arasında değer değişirse satır ve istemci bağlantıları düşer. Tek bir ajanı hedefleyen terminal; bu işaret doğruysa, eski bir üreticide yoksa ya da eskiyse girdiyi tutmalıdır. Taze bir "yanlış" bile sonraki bir tuşun yalnızca o ajana ulaşacağını garanti etmez.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `version` | tam sayı | 1. |
| `captured_ms` | tam sayı | Geçişin başlangıcı. KOVAN belgedeki hiçbir şeyi bundan önce okumadı. |
| `finished_ms` | tam sayı | Geçişin sonu. |
| `skipped` | tam sayı | Geçiş sırasında sona eren ya da kimliği değişen paneller. `panes` içinde yer almazlar: bildiğiniz bir panel yoksa onu belirsiz sayın, asla boşta saymayın. |
| `limited` | doğru/yanlış, isteğe bağlı | Yalnızca `--operator` ile bulunur ve değeri `true` olur. İzin kapsamı dışında kalan oturumların panelleri ve istemcileri çıktıya girmez, `skipped` sayısına da eklenmez. KOVAN oturum adını taramanın başında ve sonunda, ayrıca panelleri ve istemcileri her okuduğunda denetler. Bir kaydın dayandığı okumalardan herhangi birinde izin yoksa kayıt çıktıda yer almaz. Bu kural `views` için de geçerlidir. İzin dosyası güvenilen istemcinin gördüklerini süzer. tmux soketini kullanabilen birinden bilgi gizleyemez. |
| `panes` | dizi | Kenar çubuğu dışındaki her panel için bir nesne, aşağıdaki gibi. |

| Panel alanı | Tür | Anlamı |
| --- | --- | --- |
| `pin` | Pin nesnesi | [PIN](#pin): `server`, `started`, `session`, `window`, `pane`, `pid`. Yalnız başına `%N`, sunucu yeniden başlayınca yeniden verilir. `pid` yalnızca `down` olan bir panelde 0'dır. |
| `process` | nesne ya da null | Ajanın, ajan tanınmıyorsa öndeki işin `pid` ve `started` değerleri. Panel çoğu zaman ajanlarından uzun yaşayan bir kabuk çalıştırır; art arda başlatılan iki ajan aynı PIN'i paylaşır ve burada ayrılır. `started` sistemin bir sayısıdır; Linux'ta açılıştan beri saat vuruşu, macOS'ta mikrosaniye: karşılaştırın, zaman olarak okumayın. `down` bir panelde ve yanıt kesin değilse null. |
| `captured_ms` | tam sayı | Belgenin `captured_ms` değeri; satır tek başına taşınabilsin diye yinelenir. Duvar saatidir: elinizdeki bir satırın yaşını kendi tekdüze saatinizle ölçün. |
| `evidence_ms` | tam sayı | Durumun dayandığı en eski kanıt. Ekrandan okunan durumda `captured_ms` ile aynıdır. `kovan report` ya da etkinlik dosyası en çok 30 saniye sayılır; orada bildirimin ya da dosyanın zamanıdır. `captured_ms - evidence_ms`, durumun okunduğunda ne kadar eski olduğudur. `state_source` `hook` ise, ne kadar önce olursa olsun, belirleyen olayın zamanıdır: bir saattir sessiz çalışan araç, bir saatlik kanıtla `working` görünür. Okuyan böyle bir satıra yaş sınırı koymaz: ajanın süreci yaşadıkça geçerlidir ve bunu `snapshot` denetlemiştir. |
| `session`, `window`, `name` | metin | Yalnızca `--names` ile: gösterim için etiketler; denetim ve yön karakterleri değiştirilmiştir. İnsanlar ve programlar içlerine her metni yazar. Asla anahtarın parçası değildir. `name`; `@kovan-name`, yoksa `AGENT %N` ya da `pane %N`, asla bir komut değildir. |
| `folder` | metin, isteğe bağlı | Yalnızca `--names` ile: öndeki programın bulunduğu klasörün son parçası; ev klasörünüz için `~`, kök için `/`. Oraya giden yol belgede hiçbir zaman bulunmaz. Ötekiler gibi bir etikettir: iki klasörün adı aynı olabilir. tmux söyleyemiyorsa yoktur. Daha eski bir KOVAN'da bu alan yoktur. |
| `program` | metin, isteğe bağlı | Yalnızca `--names` ile: öndeki programın adı, örneğin `bash` ya da `less`; yanındaki sözler olmadan. Adı programın kendisi seçer, bu yüzden hiçbir şeyi kanıtlamaz: ajan `agent` alanındadır. `down` olan panelde ve okunurken öne başka bir program geçen yanıtta yoktur. Daha eski bir KOVAN'da bu alan yoktur. |
| `team` | metin, isteğe bağlı | Yalnızca `--names` ve `--operator` birlikte kullanıldığında bulunur. İzin dosyasında pencerenin ait olduğu gruba (`[[group]]`) verilen addır. Paneller izin dosyasındaki grup sırasıyla listelenir. Grubu olmayanlar en sonda yer alır. Eski KOVAN sürümlerinde bu alan yoktur. |
| `agent`, `kind`, `state`, `pane_state`, `state_source`, `state_reason`, `draft`, `active` | | [`list`](#list) ile aynıdır. Durumu ajanın kendi kanca kayıtları belirlediyse `state_source` değeri `hook` olur. [Ekran ve kanca kuralları](live-events.md#ekran-ve-kanca-birlikte) |
| `printed_ms` | tam sayı, isteğe bağlı | Bu panelin son çıktısı; Unix milisaniyesi, tam saniye olarak. Penceredeki öteki paneller ve pencereyi seçmek onu değiştirmez. Asla `captured_ms` sonrasında değildir. İlk çıktıdan önce, son çıktı `captured_ms` sonrasında başlayan bir saniyede geldiyse (sonraki okumada vardır) ve bu zamanı bilmeyen bir tmux sunucusunda bulunmaz. |
| `prompt` | doğru/yanlış, isteğe bağlı | Yalnızca `true` olduğunda bulunur. Ön plandaki kabuğun satır düzenleyicisi girdi bekler. Yazdıklarınız **Enter** tuşuna basana kadar satırda kalır. Kabuğun panelde başlayan ilk süreç olması gerekmez. Bir program veya betik çalışırken ya da kabuk kendisi bir soru sorduğunda bu alan yoktur. `read -p` ve zsh’nin `rm *` öncesindeki sorusu buna örnektir. Aynı satır düzenleyicisini kullanan `read -e`, `vared`, zsh’deki `select` ve yazım düzeltme önerisi de komut istemi gibi görünür. Terminali aynı şekilde ayarlayan bir işlev yazarsanız o da böyle görünür. Eski sürümlerde bu alan yoktur. |
| `rang` | tam sayı, isteğe bağlı | KOVAN’ın başlattığı sunucu, panelin bulunduğu tmux penceresinde zilin (`\a`) kaç kez çaldığını sayar. İlk değeri başlangıç kabul edin. Sonraki okumada sayı değişmişse zil çalmıştır. Başka bir sunucuda ilk zilden sonra değer 1 olur ve bir tmux istemcisi o pencereye geçene kadar 1 kalır. İkinci zil ayırt edilemez. Aynı penceredeki paneller bu sayacı paylaşır. İlk zilden önce ve eski sürümlerde bu alan yoktur. |
| `memory` | nesne, isteğe bağlı | Claude Code bağlam tahmini `snapshot` içinde yer alabilir. `list` içinde bulunmaz. `tokens`, önbelleğe yazılan ve önbellekten okunanlar dâhil girdi tokenlarının sayısıdır. Daha sonra bir kısaltma olduysa kısaltma sonrasındaki sayıdır. İsteğe bağlı `shortened_at`, gözlemlenen son otomatik kısaltmadan hemen önceki token sayısıdır. Bu değer yoksa veya `tokens` bu değeri %5’ten fazla aşıyorsa yalnızca sayıyı gösterin. Aksi durumda yüzdeyi %100 ile sınırlayın. |
| `signals` | dizi, isteğe bağlı | Yalnızca ajanın kancalarının kaydı varsa. Her bilgi, onu söyleyenle birlikte: `signal`, `source` (`hook` ya da `screen`), `confidence` (`direct`, `inferred` ya da `none`) ve `at_ms` (Unix milisaniyesi). Kanca ipucudur, kanıt değildir: hiçbir iş verme, birleştirme ya da onay yalnızca ona dayanamaz. |
| `work_mode` | metin | Yalnızca `state: working` ile: `list` içindeki gibi `background` ya da `waiting`. |
| `job_count` | tam sayı, isteğe bağlı | Claude Code’un `Stop` kancasının bildirdiği arka plan görevlerinin sayısıdır. İzleyiciler de sayılır. Yalnızca pozitif değerler gösterilir. Alan yoksa sayı bilinmiyor demektir. Sıfır varsaymayın. |
| `job_scope` | metin, isteğe bağlı | Bu ajanın bildirdiği görev listesi için `tasks` değerini alır. |
| `job_source` | metin, isteğe bağlı | Değeri `hook` olur. |
| `job_observed_ms` | tam sayı, isteğe bağlı | Kancanın olayı kaydettiği anı Unix milisaniyesiyle gösterir. Kaydı yeniden okumak bu zamanı yenilemez. |

Bu dört alan birlikte görünür. Örneğin boşta olan bir ajanın iki izleyicisi çalışabilir. Bu durumda `state` değeri `idle` kalır ve `job_count` değeri 2 olur. Yanıt bekleyen bir soru yine önceliklidir. Görev sayısı girdi gönderme yetkisi vermez.

Altı saniye geçince sayıyı kullanmayı bırakın. Alan kaybolursa ya da `pin` veya `process` değişirse bu süreyi beklemeyin. Yeni bir tur başladığında sayı geçerliliğini yitirir. Birden fazla oturumda görünen aynı paneli bir kez sayın.

Görev sayısı bilinmese bile ekranda arka planda iş olduğu görülebilir. Yalnızca başlık değiştiğinde bile durum satırı aynı kalırken `printed_ms` ilerler. Bu yüzden KOVAN burada ekrandaki sayıları kullanmaz. Codex’in `Stop` kancası görev listesi göndermez. Panel bildirimi ve `list` komutunun kullandığı etkinlik dosyası da bu sürece ait görev sayısını doğrulayamaz.

Bir öznenin anahtarı `pin` ile `process` alanlarının ikisidir. `process` null ise durumu bir okumadan ötekine taşımayın.

Kimlikler ekranlardan önce ve sonra okunur. Farklı çıkan panel dışarıda bırakılır; böylece bir durum, okunmadığı bir sürece asla bağlanmaz. `--names` yoksa belge bir insanın ya da programın metnini içermez. Görev başlığı, bildirim metni, ekran satırı ya da bir komutun sözleri hiçbir zaman bulunmaz. Başarısızlıkta komut 1 ile biter ve JSON yazmaz: eski okumayı tutun ve yaşının büyümesine izin verin.

## `timeline`

`kovan [-L|-S] timeline PIN`, bir ajanın süreci başladığından beri durum değişikliklerini, [kendi kancalarının](live-events.md#ajan-şimdiye-kadar-ne-yaptı) söylediği gibi yazar. Yalnızca okur. Çıktı her zaman JSON'dur, `--json` de kabul edilir. Gitmiş ya da PIN'i farklı bir panel, JSON yazmadan 1 ile biter.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `version` | tam sayı | 1. |
| `captured_ms` | tam sayı | Okuma zamanı, Unix milisaniyesi. |
| `pin`, `process` | nesne | [`snapshot`](#snapshot) ile aynı. |
| `segments` | dizi | Zaman sırasıyla, en az bir tane. Bir bölüm, öncekinin bittiği yerde başlar. |

| Bölüm alanı | Tür | Anlamı |
| --- | --- | --- |
| `first_ms`, `last_ms` | tam sayı | Unix milisaniyesi. Kimsenin ayarlayamadığı bir saatten gelir; bu yüzden duvar saatinin değişmesi hepsini birlikte kaydırır. |
| `signal`, `primary` | metin | [`observe --timeline` (İngilizce)](../agent-state-v2.md#compare-observations-over-time) sözcükleri. `primary` şunlardan biridir: `working`, `idle`, `done`, `failed`, `interrupted`, `approval`, `waiting`, `background`, `delegated`, `monitoring`, `down` ve `unknown`. |
| `source`, `confidence` | metin | `direct` ya da `inferred` ile `hook`; kimse bir şey söylemediyse `none` ile `none`. |
| `cause` | metin, isteğe bağlı | Yalnızca `unknown` ile: `not_recorded`, `forgotten` ya da `machine_slept`. Yenileri gelebilir; bilmediğinizi nedensiz `unknown` sayın. |
| `ended_by` | metin, isteğe bağlı | Yalnızca bitmiş bir `approval` ya da `waiting` ile: `tool_ended` (izin verildi ya da bir insan olmadan reddedildi), `interrupted` (Esc ya da hayır), `new_prompt`, `turn_over`, `agent_gone` (soran alt ajan) ya da `session_over`. Aynı anda iki soru tek bölümdür; sonuncunun bitişini taşır. |
| `open` | doğru/yanlış, isteğe bağlı | Yalnızca son bölümde ve o zaman `true`: sürüyor, `last_ms` okuma zamanıdır. |

Kanca ipucudur, kanıt değildir. Hiçbir iş verme, birleştirme ya da onay yalnızca ona dayanamaz.

## `question`

`kovan [-L|-S] question PIN`, bir ajanın şu anda sorduğunu ekranından alıp yazar. Yalnızca okur ve hiçbir şeyi yanıtlamaz. Çıktı her zaman JSON'dur, `--json` de kabul edilir. **Ajanın metnini, komutları ve yolları da içerir.** PIN ve süreç, ekran okunmadan önce ve sonra karşılaştırılır; bu arada değişmiş bir panelin metni çıkmaz.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `version` | tam sayı | 1. |
| `captured_ms` | tam sayı | Okuma zamanı, Unix milisaniyesi. |
| `pin`, `process` | nesne | [`snapshot`](#snapshot) ile aynı. |
| `question` | nesne ya da null | `null`: KOVAN az önce okunan ekranda soru tanımıyor. Bu, ajanın çalıştığını ya da kimsenin bakması gerekmediğini söylemez: KOVAN'ın bilmediği bir biçim orada durabilir. |

Şimdiki ekran görülemiyorsa yanıt yoktur, JSON yazmadan 1 ile biter: panel gitmiştir ya da kopyalama kipindedir, ajan konuşmanın eski bir bölümünü gösteriyordur, ekran okunamamıştır ya da orada KOVAN'ın tanıdığı bir ajan çalışmıyordur.

| Soru alanı | Tür | Anlamı |
| --- | --- | --- |
| `hash` | metin | Sorunun sözlerini adlandırır, aşağıya bakın. |
| `kind` | metin | `permission`: komut çalıştırmak, dosya değiştirmek ya da başka bir araç kullanmak için. `choice`: ajanın kendi sorusu ya da bir plan. `start`: işle ilgili olmayan, programın kendi sorusu: ilk görevden önce ya da sonradan, örneğin kullanım sınırına gelindiğinde. Yanıtı para tutabilir ya da bir ayarı değiştirebilir. `unknown`: KOVAN'ın ayrıştıramadığı bir soru var; o zaman bütün metinler boş, `choices` boş ve `truncated` `true` olur. Ajanın sözleri iletişim kutusunun kendisi sanılabilecekse yanıt yine budur. |
| `title` | metin | Kutunun başlığı, sağ ucundaki tuş ipucu olmadan. Ekranda değilse soran satır. |
| `detail` | metin | Başlıkla seçenekler arasındaki öteki bütün satırlar; boşlar ve çerçeve olmadan. Bir düzenlemenin ya da planın satırları buradadır. |
| `command` | metin | Yalnızca programın kendisinin komut olarak ayırdığı. |
| `choices` | dizi | `n`: ekrandaki sayı, yoksa `null`. `label`: bu seçeneğin bütün satırları. `marked`: imleç onun üzerinde. |
| `since_ms` | tam sayı, isteğe bağlı | Ne zamandan beri açık, Unix milisaniyesi. Yalnızca ajanın kendi [kancalarından](live-events.md) ve yalnızca uyan tek bir açık soru biliyorlarsa. |
| `truncated` | doğru/yanlış | Bir şey eksik: kutu ekrandan uzun, program satır ya da seçenek atladığını söylüyor veya bir alan 8192 bayttan uzundu. |
| `altered` | doğru/yanlış | Bir şey U+FFFD ile değiştirildi: denetim karakteri, yazı yönünü değiştiren işaret ya da kimsenin görmediği bir karakter (U+00AD, U+200B, U+2060, U+FEFF, U+3164, U+2800 ve U+E0000–U+E007F etiketleri). U+200C ve U+200D birleştiricileri kalır, çünkü yazı ve emoji onlara gerek duyar. |
| `source` | metin | `screen`. |

Olmayan metin `""` olur. Satırlar satır sonuyla birleştirilir. Her satır, kutunun kenarı ve çerçevesi olmadan, ekranda durduğu gibidir. Programın kendisinin sardığı komut o satırları korur: ekranda, sarılmış bir satırı yeni bir satırdan kimse ayıramaz. Aynı nedenle bir etiketin satırlarını birleştirirken araya boşluk koymayın: program bir yolu sözcüğün ortasından bölebilir.

**Özet değer (hash) soruyu adlandırır, sorulmasını değil**: iki kez sorulan aynı komutun değeri aynıdır. Hiçbir yanıt yalnızca ona dayanamaz. `unknown` türündeki bütün sorular da tek değeri paylaşır.

`hash`; `kind`, `title`, `detail`, `command` ve ardından her `label` üzerinden alınan, küçük harfli onaltılık SHA-256'dır. Her biri, bayt uzunluğu onluk rakamlarla, `:` ve UTF-8 baytları olarak yazılır. Ayrıntısı `Do you want to proceed?`, komutu `echo ğ`, seçenekleri `Yes` ve `No` olan `Bash command` izni için bu baytlar şöyledir:

```text
10:permission12:Bash command23:Do you want to proceed?7:echo ğ3:Yes2:No
```

ve değer `eba696dfe144fe56b697e7d7be0040119c53afa70917a33dedb57c7854689e95` olur.

Ekran ajana aittir. Oraya yazdığı, bir iletişim kutusunda da olsa, iddiadır, kanıt değildir.

## `preview`

`kovan [-L NAME | -S SOCKET] [-t SESSION] preview %ID --json [--lines N]`, girdi göndermeden, odağı ya da kipi değiştirmeden ekranı ve yakın geçmişi okur. Sınır varsayılan olarak 40'tır ve 1–500 kabul eder. Bulunmayan, başka oturuma ait ve kenar çubuğu olan paneller JSON yazmadan 1 ile biter.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `version` | tam sayı | 1 |
| `pane` | metin | İstenen panel kimliği, bu sunucu ve oturum kapsamında. |
| `lines` | metin dizisi | En çok N mantıksal satır, en eskisi başta. Ekranda sarılmış satırlar birleştirilir. Sondaki boş satırlar atılır. Denetim karakterleri ve görünmeyen yön işaretleri boşlukla değiştirilir. |
| `truncated` | doğru/yanlış | Sınır yüzünden daha eski satırlar çıkarıldıysa doğru. |

```json
{"version":1,"pane":"%3","lines":["Building","Done"],"truncated":false}
```

## `home --groups FILE --json`

Gösterim sırasıyla grup dizisi:

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `group` | metin | Dosyadaki grup adı ya da gruplanmamış paneller için oturum adı. |
| `session` | metin | Oturum adı. |
| `panes` | Pane dizisi | `kind` de içinde, `list` ile aynı biçim. |
| `unavailable` | doğru/yanlış | Oturumun panelleri okunamadı. |
| `socket` | metin | Oturumun yaşadığı tmux sunucusu: `-L` adı ya da `-S` yolu. |
| `server_complete` | nesne | Yanıt veren ya da başarısız olan her sunucu için bir anahtar: üzerindeki her oturum okunduysa `true`, sunucu başarısızsa ya da bir oturuma ulaşılamadıysa `false`. Başka bir sunucu yanıt verse bile başarısız olan listelenir; çalışmayan varsayılan sunucu yazılmaz. |

`-L` ya da `-S` ile adı verilen bir sunucu yoksa ya da başarısızsa bu bir hatadır (1), asla boş dizi değildir. Varsayılan sunucularda, bir sunucu başarısızken boş sonuç da hatadır (#52).

## `classify`

`{"state": STRING, "detail": STRING}` çıktısında `state`, `down` dışında `list` ile aynı değerleri alır. `detail` alanı algılama kuralının kimliğidir. `--agent` tanınmıyorsa `unknown_agent`, hiçbir kural eşleşmediyse `no_match`, ajanın yazı alanında gönderilmemiş metin varsa `composer_has_text` döner. Son durumda, ajanın boşta sayılmasını engelleyen tek şey o satırsa çıktıda `"draft": true` da yer alır.

`state: "unknown"` ile `detail: "last_turn_failed"` birlikteyse ekranda **HATADA DURDU** yazar. Claude için bu, yazı alanının bir API hatasından sonra başarısız turun soluk ipucunu gösterdiği anlamına gelir: `Send a message to try again` ya da 401 veya 403 gibi bir redden sonra `Once fixed, send a message`. Alanın hemen üstündeki boş satırlar ve sağa dayalı tek bir bildirim onu hatadan ayırabilir. Yeni bir yanıt, istek ya da ayırıcı eşleşmeyi bozar. İlk harfin üzerindeki ters renkli imlece izin verilir. Biçim yoksa aynı metin yine taslak sayılır.

### Öndeki ve arka plandaki iş

`list` ve makine satırlarındaki isteğe bağlı `work_mode` alanı, `state: "working"` durumunu ayrıntılandırır. Yalnızca arka plan işi görünüyorsa masalarda ve panoda **ARKA PLAN** (dar alanda **ARKA**, İngilizce **BACKGROUND** ve **BG**) yazar. Ajan açıkça arka plandaki ajanları bekliyorsa **ASKIDA** (İngilizce **WAITING**) yazar. Ön planda süren bir turla arka plan işleri aynı anda bulunabilir. İş sayısı tek başına bir turun sürdüğünü, bittiğini veya ajanın yeni bir işe hazır olduğunu göstermez. Bu alanı desteklemeyen eski uçlarda özgün durum korunur. İş dağıtımı ve `--until working` koşulu yine birleşik durumu kullanır. `--until background,waiting` açıkça istenirse `wait.state` eşleşen kipi döndürür. `work_mode` alanının bulunmaması bir turun sürdüğünü göstermez.

## `inbox --json`

Tek bir **Report** nesnesi.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `captured_ms` | tam sayı | Okuma zamanı. |
| `scope` | metin | `session` ya da `all`. |
| `sessions` | `{id, name}` dizisi | Okunan oturumlar; ada, sonra kimliğe göre sıralı. |
| `items` | Item dizisi | Önce sizi bekleyen, sonra kapalı paneller, devirler, ardından biten, başarısız turlar ve gönderilmemiş yazı. Her grup içinde oturuma ve kimliğe göre. |
| `errors` | metin dizisi | İnsanın okuyacağı okuma hataları. |
| `complete` | doğru/yanlış | `errors` boş. Yanlışsa komut 1 ile biter. |
| `working`, `idle`, `unknown` | tam sayı | Sayılan ama listelenmeyen paneller. |

**Item**; `state`, `session`, `id`, `task` ve ayırıcı bir `kind` içerir:

| `kind` | `state` | Ek alanlar |
| --- | --- | --- |
| `pane` | `blocked`, `down`, `done`, `turn failed` (Claude'un yeniden deneme ipucu) ya da `unsent input` (taslak). Son ikisi `done` ile sıralanır. | `window` (metin), `name` (metin), `active` (doğru/yanlış) |
| `handoff` | `pending` (açık devir), `assigning` (yarım uygulanmış: kayıt durduğunda hedefe yazılıyordu), `expired` ya da `orphaned`; `assigning`, `expired` ve `orphaned` her zaman `needs_review` koyar | `age_ms` (tam sayı, `captured_ms` eksi oluşturulma zamanı), `needs_review` (doğru/yanlış, dört saat ve sonrasında doğru), `stage`, `from`, `to`. Bilgisayarlar arası kayıtta `from` ve `to`, `MACHINE/%N` olarak yazılır. |

Devir öğesinde `id` defterdeki kimlik, `session` oturum adıdır. Notlar ve `detail` hiçbir zaman yer almaz. `--stale` ile `items` yalnızca `needs_review: true` olan devirleri tutar; sayılar ve `complete` değişmez. `needs_review` bilgi içindir ve bir isteği asla kapatmaz.

```json
{"captured_ms":1797375551982,"scope":"session","sessions":[{"id":"$0","name":"docs"}],
 "items":[{"state":"pending","session":"docs","id":"h1797375551939000001","task":"Write the CLI reference",
           "kind":"handoff","age_ms":43,"needs_review":false,"stage":"verify","from":"%0","to":"%2"}],
 "errors":[],"complete":true,"working":0,"idle":0,"unknown":3}
```

`fleet` için tam raporu `kovan inbox --all --json` ile dışa aktarın. Okuyucu yukarıdaki tabloda yer alan tüm öğe durumlarını kabul eder. Bilinmeyen durumları ve `inbox --stale --json` gibi süzülmüş çıktıları reddeder. Eksik bir raporu yine okur ve `INCOMPLETE` olarak gösterir.

Zorunlu alanlar `captured_ms` (sıfır olmayan), `complete`, `working`, `idle`, `unknown` ve `items[].{session, id, state, task}`. Varsa Fleet; panel adını ya da devrin uçlarını, aşamayı, yaşı ve inceleme işaretini gösterir. Sahipsiz devirlerde `server gone` ve `session gone` nedenlerini tanır.

## `wait --json`

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `id` | metin | Verilen panel. |
| `state` | metin | Son gözlenen durum (hiçbir şey sınıflandırılmadıysa `unknown`). |
| `detail` | metin | Panelin neden o durumda olduğu; örneğin okunamadığında `snapshot unavailable`. Hiçbir şey sınıflandırılmadıysa boş. Okunamayan ekran asla eşleşmez. |
| `matched` | doğru/yanlış | İstenen bir durum görüldü ve doğrulandı. Kod 0. |
| `timed_out` | doğru/yanlış | Her zaman `!matched`. Kod 124. |
| `elapsed_ms` | tam sayı | Komut başladığından beri geçen süre. |

## Devir kaydı

`handoff`, `accept`, `cancel` ve `restore` (tek nesne) ile `history` (dizi) yazar; `handoffs.json` içinde dizi olarak saklanır.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `id` | metin | `h` + oluşturulma milisaniyesi + 6 haneli sıra. |
| `session` | metin | Kayıt oluşturulduğundaki oturum adı. `history -t` buna göre süzer. |
| `from`, `to` | metin | Gönderen ve alıcı panel kimlikleri (`%N`); aktarmalarda alıcı bilgisayardakiler. |
| `task` | metin | Yazılacak başlık, 1–120 karakter. |
| `note` | metin | Not, 1–1000 karakter. **Özeldir:** `inbox` ve `fleet` çıktısında yer almaz. |
| `stage` | metin | `discover`, `build`, `verify` ya da `decide`. |
| `state` | metin | `pending`, `assigning`, `accepted`, `cancelled` ya da `restored`. Bkz. [devir durumları (İngilizce)](../architecture.md#handoff-states). |
| `created`, `updated` | tam sayı | Milisaniye. |
| `target` | nesne | Alıcının bağlantısı: `server` (tmux sunucusunun `"PID:START_TIME"` değeri), `session_id` (`$N`), `window` (`@N`), `pid` (alıcı panelin süreci). |
| `parent` | metin ya da null | Bir `restore` için kaynak kayıt. |
| `transfer` | Proposal, isteğe bağlı | Yalnızca `machine-receive` ile oluşturulmuş kayıtlarda. |

```json
{"id":"h1797375551939000001","session":"docs","from":"%0","to":"%2","task":"Write the CLI reference",
 "note":"Check flags","stage":"verify","state":"accepted","created":1797375551939,"updated":1797375558017,
 "target":{"server":"519760:1797375546","session_id":"$0","window":"@0","pid":521171},"parent":null}
```

## Makineler

### Pin

Bir panel, bilgisayarlar arasında bir **Pin** ile adreslenir; nesne olarak ya da `SERVER.STARTED.SESSION.WINDOW.PANE.PID` biçiminde yazılır (onluk, başta sıfır yok; yazım birebir geri dönmelidir).

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `server` | tam sayı | tmux sunucusunun PID'si (sıfır olmayan). |
| `started` | tam sayı | tmux sunucusunun başlama zamanı, Unix saniyesi (sıfır olmayan). |
| `session`, `window`, `pane` | tam sayı | `$N`, `@N`, `%N` kimliklerinin sayı bölümü. |
| `pid` | tam sayı | Panelin süreç kimliği. |

### `machines FILE --json`

`{"version": 1, "complete": BOOL, "machines": [Status...]}`. Herhangi bir bilgisayar çevrimdışıysa `complete` yanlıştır ve komut 1 ile biter.

**Status**:

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `machine` | metin | Ayarlanmış ad. |
| `mode` | metin | Masa ayarı girdiye izin veriyorsa (`input = true`) `interactive`, değilse `monitor`. Bağlantıdan bağımsızdır. |
| `online` | doğru/yanlış | Liste isteği başarılı oldu mu. |
| `panes` | Row dizisi | Çevrimdışıyken boş. |

**Row**:

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `session` | metin | Oturum adı. |
| `name` | metin | `list` içindeki gibi panel etiketi. |
| `state` | metin | `list` durumları, ayrıca tanınmayan süreç için `shell`. |
| `turn_failed` | doğru/yanlış, isteğe bağlı | Yalnızca `true` olduğunda bulunur: ajanın son turu bir hatayla bitmiştir. Ekranda **HATADA DURDU** görünür. `state` yine `unknown` olur. Öteki bilgisayardaki KOVAN 0.9.0-alpha.19'den eskiyse bunu söylemez. |
| `task` | metin | Görev başlığı ya da boş. |
| `pin` | Pin | Panelin kimliği. |
| `active` | doğru/yanlış | Penceresinin etkin paneli. |
| `available` | doğru/yanlış | Canlı, kopyalama kipinde değil, PID'si var. |
| `target` | metin | `MACHINE/ENCODED_PIN`; `transfer` komutunun beklediği değer. Ham uç listesinde yer almaz. |

Ham uç listesi (`kovan -L SERVER machine-inventory`), `target` olmadan `{"version": 1, "panes": [Row...]}` biçimindedir ve o sunucudaki bütün oturumları kapsar.

### `machines FILE --config --json`

Dosyadaki sırayla `{"version": 1, "machines": [Entry...]}`. Kimseyle bağlantı kurulmaz; bu yüzden buradaki hiçbir şey bir bilgisayara ulaşılabildiğini söylemez. `machines FILE` komutunun reddettiği dosya burada da aynı iletiyle, 1 koduyla ve JSON yazılmadan reddedilir.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `name` | metin | Dosyada, büyük-küçük harf ayrımı olmadan benzersiz. Kullanıcının seçtiği bir addır, bilgisayarın kanıtı değildir. |
| `colony` | metin, isteğe bağlı | `ours` ya da `outside`. Yalnızca gösterim için. |
| `ssh` | dizi, isteğe bağlı | Dosyadaki sırayla yollar. KOVAN'ın masası en son çalışandan başlar. Yoksa: bu bilgisayar. |
| `program` | metin, isteğe bağlı | Yalnızca `ssh` ile: orada çalıştırılacak program; dosyada yoksa `kovan`. |
| `server` ya da `socket` | metin | İkisinden tam biri: `-L` için ad, dosyada yoksa `kovan`; ya da `-S` için yol. |
| `input`, `operator` | doğru/yanlış | Dosyada yoksa `false`. Bu istemcinin istemesine izin verirler. Kararı uç verir. |
| `start` | doğru/yanlış, isteğe bağlı | Yalnızca `true` ise yazılır: bir pencere orada [`machine-begin`](cli.md#i̇ç-komutlar) ile kabuk açabilir. |
| `keep` | doğru/yanlış, isteğe bağlı | Yalnızca `ssh` ile ve dosyada varsa: masanın tek bir bağlantıyı açık tutup tutmayacağı. |

`KOVAN_SSH_CONFIG` verilmişse KOVAN onu `ssh -F` ile iletir. Dosyanın parçası değildir ve bu belgede bulunmaz.

### `transfer`

Çağıran, alıcının standart girdisine bir **Proposal** gönderir ve geri aldığı **Receipt** nesnesini yazar.

Proposal: `version` (1), `request` (istek kimliği), `origin` ve `destination` (farklı bilgisayar adları), `from` ve `to` (yazılmış PIN'ler), `title` (kaynak görev, 1–120 yazdırılabilir karakter, `;` ile bitmeyen), `note` (1–1000), `stage`.

Receipt (`transfer` komutunun standart çıktısı):

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `request` | metin | Gönderilen istek kimliği. |
| `id` | metin | Alıcının defterindeki devir kimliği. |
| `to` | metin | Alıcının yazılmış PIN'i. |
| `state` | metin | O devir kaydının durumu (yeni öneri için `pending`). |

Red ya da eksik veya uyuşmayan alındı, `transfer` komutunu JSON yazmadan 1 ile bitirir. Alıcı `refused CODE` yazar: `conflict` (aynı kimlik başka içerikle kullanılmış: o kimlikle yeniden denemeyin), `busy` (alıcıya zaten iş verilmiş ya da kullanımda: aynı komutu sonra yeniden deneyin), `unavailable` (hedef panel yok ya da artık PIN'ine uymuyor: başka bir hedef seçin). 0.9.0-alpha.3'ten eski bir alıcı yalın `refused` yazar; yeni çağıran bunu `refused` kodu olarak okur. Yeni bir alıcıdan `refused CODE` alan eski çağıran, "reddedildi" yerine JSON ayrıştırma hatası bildirir ve yine alındı kabul etmez; bu yüzden iki ucu birlikte güncelleyin.

### `roster --json`

`mesh-list --json` çıktısından okunan koltukların dizisi. O komut; beş alanın hepsini içeren bir JSON nesneleri akışı (bitişik ya da satır satır) üretmelidir: `codename`, `role`, `terminal_backend` (temizlenmiş metinler), `agent_ready`, `alive` (doğru/yanlış).

`--local` ile her kadro satırında ayrıca `registered: true` bulunur ve kayıtsız yerel pencereler `{"codename", "role": "local-only", "registered": false, "agent_ready": false, "terminal_backend": "tmux", "alive": false, "pane_present": true, "session"}` olarak ardından gelir.

## Flow

`show`, `jobs[]` ve `waiting[]` içinde `wait_reason` görevin neden beklediğini, `wake.reason` ise otomatik uyandırma kararının nedenini gösterir. Sıradaki görev için `no_worker`, projede o beceriye sahip başka çalışan olmadığını belirtir. Diğer değerler `worker_paused`, `worker_busy`, `worker_unavailable` ve `awaiting_assignment` olabilir. Tekliften sonraki adım `awaiting_acceptance`, `awaiting_start`, `awaiting_update`, `awaiting_answer`, `awaiting_stop` veya `awaiting_review` olabilir. Beklenen işlem yoksa `wait_reason` null olur. Rapordaki iki liste aynı gözleme dayanır.

[Flow önizlemesinde](flow.md) her zaman `delivery_enabled: false` ve `mode: "preview_only"` döner. Raporda `auto_wake` (`settings --json` içinde `flow_auto_wake`) ve geçerli önceliği olmayan bekleyen görevlerin kimliklerini içeren `priority_review` bulunur. Ayar alanları `scope` (her zaman `flow`), `on`, `owner_setting` (mantıksal değer ya da null), `personal_on_ignored`, boş olabilen `revision` ve `owner_changed_ms` (sahibin dosyasının değişme zamanı, Unix milisaniyesi) ile `reason` alanıdır. Nedenler `owner_on`, `owner_off`, `owner_unset`, `wrong_owner`, `owner_unreadable`, `personal_off`, `personal_unreadable` veya `quota_stop` olabilir.

Görev yanıtları, `jobs[]` ve `waiting[]` içinde `wake` bulunur. Alanları `key`, `requested` ve `in_force` (P0–P3 ya da null), `source` (`owner`, `rule`, `none`, `conflict`), `revision`, `on`, `held_while_off` (kayda geçen bekleme), `held` (göreve özel izinden sonraki durum), `delivery_enabled`, `mode` ve `reason` değerleridir. Görev, ayarın kapalı olma nedenini veya `held_backlog`, `priority_unknown`, `priority_conflict`, `below_priority_floor`, `preview_only` ya da `not_waiting` değerini gösterir. Eski düzenleyiciler bu alanları vermeyebilir. Eksik alan hiçbir zaman gönderim izni vermez.

`desk` dışındaki bütün Flow eylemleri JSON yazar. Alan değerleri denetlenmiş metindir.

**Worker** (`enroll`, `pause`, `resume`): `project`, `name`, `skill`, `pin` (Pin nesnesi), `enabled` (doğru/yanlış).

**Job** (`submit`, `retry`, `show`, `read` ve her iş eylemi):

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `project`, `id` | metin | Proje ve görev kimliği. |
| `origin` | metin | İşi verenin etiketi. |
| `skill`, `title` | metin | Yönlendirme becerisi ve başlık. |
| `worker` | metin | Atanan çalışan, beklerken boş. |
| `pin` | Pin ya da null | Atamada bağlanan çalışan paneli. |
| `attempt` | tam sayı | Yeni görevde 1, her yeniden denemede +1. |
| `previous` | metin ya da null | Yeniden denenen görevin kimliği. |
| `state` | metin | `waiting`, `recorded`, `seen`, `accepted`, `running`, `needs_input`, `uncertain`, `cancelling`, `cancelled`, `declined`, `result`, `verified`. |
| `events` | Event dizisi | Konuşma, en eskisi başta. |
| `read` | nesne | Alıcı adı → okundu sayılan en yüksek `seq`. |
| `heartbeat_ms` | tam sayı | Son yaşam işareti, kabulden önce 0. |
| `outcome` | metin | `ok`, `failed`, `partial` ya da boş. |
| `summary`, `evidence` | metin | `result` içinden. |
| `subject` | metin ya da null | Sonucun hangi iş sürümü için olduğu; sonuçtan hemen sonraki `subject` olayından okunur. Null: kimse söylemedi ya da konuşma kendisiyle çelişiyor. |
| `review` | metin | `verified` olana kadar `none`. Sonra, inceleme aynı sürümü söylüyorsa `subject`, değilse `no version given`. |

**Event**: `seq` (1'den başlar, aralıksız), `at_ms`, `kind` (`submitted`, `recorded`, `seen`, `accepted`, `decline`, `started`, `question`, `answer`, `cancel`, `stopped`, `result`, `late_result`, `subject`, `verified`, `stalled`), `actor` (etiket ya da `system`), `to` (alıcının etiketi; `submitted` ve `subject` için ya da henüz çalışan atanmadıysa boş), `body` (`recorded` için başlık, `question` ve `answer` için metin, `result` ve `late_result` için özet, `subject` için söz, `verified` için o söz ya da `no version given`, `stalled` için `No current heartbeat`, değilse boş). Her türün ardındaki geçişler [architecture.md (İngilizce)](../architecture.md#flow-ledger) sayfasındadır.

**Report** (`status`, `tick`):

Tam raporda sayfalama alanları yoktur. `status --page N` (1’den başlar) ve sınırı aşan uzak raporlar `page`, `more`, `next_page` (son sayfada null) ve `totals` alanlarını içerir. `totals`, `workers`, `jobs`, `waiting` ve `priority_review` dizilerinin toplam kayıt sayılarını verir. Her dizi kendi sırasını korur ve her sayfada en çok 1.000 kayıt içerir. Kayıtları sıra numarasına göre değil, kimliğe göre eşleştirin. Kısa diziler son sayfadan önce boş dönebilir. Tek yanıt sınıra yine sığmazsa `version` ve `request` yanında `oversized: true` döner. Kısmi yanıt veya ret bildirilmez.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `project` | metin | Proje. |
| `workers[]` | nesne | `name`, `server` (bağlı panelin tmux sunucu PID'si), `pane` (`%N`), `skill`, `enabled`, `source` (panelin `state_source` değeri: `pane`, `report`, `background`, `activity` ya da `disconnected`), `sampled_ms`, `age_ms`, `stale` (canlı gözlem yok ya da 5 saniyeden eski), `eligible` (şu anda iş alırdı), `state` (Row durumu ya da `offline`), `unread` (tam sayı). |
| `jobs[]` | nesne | `id`, `title`, `worker`, `attempt`, `state`, `overdue` (süresi geçti, `tick` henüz çalışmadı), `origin`, `skill`, `outcome`, `server` (sayı ya da null: iş atandığında kaydedilen tmux sunucu PID'si; atamadan önce null). Metin görünümü bunu SERVER sütununda, bilinmiyorsa `-` olarak yazar. |
| `waiting[]` | nesne | Birinin bir şey yapması gereken görevler, en eskisi başta: `id`, `title`, `skill`, `role` (`worker`, `origin` ya da `reviewer`), `name` (metin ya da null: beceriye sahip herhangi bir çalışan ya da herhangi bir denetleyen), `since_ms` (Unix milisaniyesi), `for_ms`. Süren iş ve kapanmış görevler burada yer almaz. |

**Mail** (`mail NAME`): `{"unread": N, "quiet": BOOL, "quiet_window": [FROM, TO] | null, "items": [{id, attempt, title, event, state}]}`.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `quiet` | doğru/yanlış | `NAME` şu anki UTC saatinde susturulmuş mu. |
| `quiet_window` | dizi ya da null | Ayarlanmış UTC saatleri; başlangıç dahil, bitiş hariç. `[22, 7]` gece yarısını aşar. Ayarlanmamış ya da kaldırılmışsa (`quiet NAME 0 0`) `null` döner. Okumak bu aralığı değiştirmez. |

`watch` ve `serve`, susturulmamışken her yeni öğeyi bir kez, kendi satırında yazar.

Öteki yanıtlar: `quiet` → `[FROM, TO]`; `jump` → `{"pane": "%N"}`.

**Uzak alışveriş** (`flow --via`): istek, `machine-flow` komutunun standart girdisindeki `[PROJECT, ACTION, ARGS...]` JSON dizisidir (16 KiB'den küçük). Yanıt `{"version": 1, "request": [same array], "reply": VALUE}` ya da `{"version": 1, "request": [...], "refused": ERROR_KIND}` olur. Düzenleyici nedeni biliyorsa `ERROR_KIND`; `conflict` (değiştirmeden yeniden denemeyin), `busy` (aynı komutu yeniden deneyin), `unavailable` (önce panele bakın) ya da `repeated` (bu kişi bu adımı zaten kaydetti), değilse genel bir hata türüdür; iletinin kendisi asla değildir.

## `modules --json`

Listenizdeki her modül için bir nesne içeren, ada göre sıralı bir dizi. Yalnızca Linux.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `schema` | metin | `kovan.modules/1` |
| `fixture` | doğru/yanlış | Her zaman yanlış. Elle yapılmış bir örnekte doğru yazar ve okuyan program onu geri çevirmelidir |
| `observation` | null | İleride kullanılacak |
| `name` | metin | Listenizdeki ad: `mesh-` ve ne olduğu |
| `profile`, `identity` | metin | `personal-local` ve `label`: bu bilgisayardaki bir kişi için; içindeki adlar kimseyi kanıtlamaz |
| `host_major`, `module_major` | tam sayı, tam sayı ya da null | Buradaki sözleşmenin sürümü ve söylediyse modülün konuştuğu sürüm |
| `version` | metin ya da null | Modülün kendi sürümü, yalnızca hazırsa |
| `state`, `why`, `action` | metin | Aşağıdaki satırlardan biri |
| `usable` | doğru/yanlış | Yalnızca `ready` için doğru |
| `empty` | null | Modülün boş olup olmadığı. KOVAN içeriğini değil adını sorar, bu yüzden bilmez |
| `needs` | metin dizisi | `dependency_missing` için eksik olanlar. Listenizde bulunan ve `ready` durumunda olan bir gereksinim yazılmaz |
| `leaves` | metin dizisi ya da null | Kendi klasörünün dışında: şu anda kimin ayarlarında bir kaydı var; örneğin `claude` ya da `codex`. Modül hiç kaydı olmadığını söylediyse `[]`. KOVAN sormadıysa ya da tam bir cevap almadıysa null; yani bir kayıt hâlâ duruyor olabilir. KOVAN kayıt çıkarmaz: nasıl çıkarılacağını modülün kendi rehberi anlatır |
| `place` | metin ya da null | `missing` için `why` alanının neyle ilgili olduğu: başkalarına açık klasör, bağlantı ya da program |
| `capabilities` | metin dizisi | Sundukları, yalnızca hazırsa |
| `counts` | metin dizisi | Sunduğu sayılar: [`kovan modules count`](#modules-count) için `unread`, [`kovan modules questions`](#modules-questions) için `questions`, [`kovan modules turns`](#modules-turns) için `turns`, [`kovan modules recent`](#modules-recent) için `recent`. Size gerekeni arayın: Boş olmayan bir listede yalnızca ötekiler bulunabilir. Hiçbirini sunmuyorsa ya da hazır değilse boştur. Bu liste için hiçbir şey sayılmaz |
| `access` | nesne | `unread`, `questions`, `turns` ve `recent` işlemlerinin her biri için modülün kendi söylediği: `allowed`, `plan_required` ya da `unknown`. `state` alanından ayrıdır: modül `ready` olup tek bir işlem için plan isteyebilir. Açıkça söylemediyse, işlemi sunmuyorsa ya da hazır değilse `unknown` olur. KOVAN bu sözü yalnızca iletir, planlar hakkında karar vermez. Kilidi yalnızca `plan_required` için ve yalnızca o işlemde gösterin, modülün tamamında değil. Bilmediğiniz bir adı atlayın |
| `pane_input`, `view` | doğru/yanlış | Her zaman yanlış: bu sözleşmedeki hiçbir modül panele yazmaz, kendi sayfasını getirmez |
| `reaches` | metin ya da null | Hazırsa `this-computer` |
| `age_ms` | tam sayı ya da null | Cevabın ne kadar önce tamamlandığı. Cevap yoksa null |
| `display` | nesne ya da null | `en` ve `tr`; her birinde düz metin olarak `title` ve `summary`. Null ise adı gösterin |

| `state` | `why` | `action` | Ne zaman |
| --- | --- | --- | --- |
| `ready` | `ok` | `disable` | Kim olduğunu söyledi |
| `disabled` | `disabled` | `enable` | Listenizde kapalı. Başlatılmadı. Başka bir programın ayarlarındaki kaydı orada kalır ve çalışmaya devam eder |
| `missing` | `not-there` | `repair` | Listenin söylediği yerde program yok. Bu altı durumda hiçbir şey başlatılmadı |
| `missing` | `wrong-path` | `repair` | Liste, modülün kendi adıyla `active/ADI.pyz` biçiminde bir dosya göstermeli; dosya modülün kendi klasöründe olmalı, başka bir modülün klasörünün içinde değil. O durumda `place` diğer klasördür |
| `missing` | `changed` | `repair` | Eklediğiniz program bu değil: SHA-256 değeri başka. Her güncellemeden sonra ve birisi yerine başka bir dosya koyduğunda böyle olur |
| `missing` | `open-folder` | `repair` | Ona giden yoldaki bir klasöre başkaları yazabiliyor |
| `missing` | `not-private` | `repair` | Dosyayı başkaları okuyabiliyor ya da yazabiliyor, dosyanın ikinci bir adı var ya da yoldaki bir adım bağlantı |
| `missing` | `not-readable` | `repair` | KOVAN dosyayı okuyamadı ya da yoldaki bir klasöre giremedi; ya da dosya 16 MiB'den uzun |
| `unavailable` | `no-answer` | `retry` | Başlatıldı, ama tam bir cevap gelmedi: iki saniyeyi aştı, hiçbir şey yazmadı ya da hatayla bitti |
| `unavailable` | `not-understood` | `update_module` | Cevap verdi, ama KOVAN bu cevaptan bir şey anlayamıyor. Yeniden sormak işe yaramaz |
| `unavailable` | `no-runtime` | `install_runtime` | `/usr/bin/python3` yok ya da bu modül için fazla eski |
| `module_too_old` | `update-module` | `update_module` | Daha eski bir sözleşme konuşuyor ya da daha yeni birinin yazdığını okuyamıyor |
| `host_too_old` | `update-host` | `update_host` | Bu KOVAN'dan daha yeni bir sözleşme konuşuyor ya da `data_schema` için 1'den başka bir değer söylüyor |
| `dependency_missing` | `needs` | `install_dependency` | `needs` içinde yazana ihtiyacı var |

## `modules count`

Listenizdeki tek bir modül için tek bir nesne. Yalnızca Linux.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `module` | metin | Listenizdeki adı |
| `as` | metin ya da null | `--as` ile verdiğiniz ad. Null: bütün adlar birlikte |
| `state` | metin | [`modules --json`](#modules---json) içindeki gibi. Sayı yalnızca `ready` durumundaki bir modüle sorulur |
| `why` | metin ya da null | Sayı varsa null. Yoksa nedeni: `modules --json` içindeki gibi ya da aşağıdaki dördünden biri |
| `access` | metin | Bu işlem için `allowed`, `plan_required` ya da `unknown`; [`modules --json`](#modules---json) içindeki gibi |
| `unread` | tam sayı ya da null | Kaç mesajın beklediği, 0 ile 999999 arası. Null: bilinmiyor. Bunu 0 diye göstermeyin |

| `ready` durumundaki bir modülde `why` | Ne zaman |
| --- | --- |
| `plan-required` | Modülün kendi sözüne göre bu, plan istiyor: `access` değeri `plan_required`. `why` içinde kısa çizgiyle, `access` içinde alt çizgiyle yazılır. Bunu `hello` cevabında söylediyse ona sayı sorulmadı |
| `no-count` | Saymayı sunmuyor, bu yüzden ona sorulmadı |
| `no-answer` | İki saniyede bitmedi ya da 0'dan başka bir çıkış koduyla bitti. Kendi satırıyla birlikte gelen 6 kodu `plan-required` demektir; o satır olmadan 6'nın bir anlamı yoktur |
| `not-understood` | Cevabı, içinde yalnızca bu sayı bulunan tek bir satır değildi |

KOVAN, `modules --json` komutunda olduğu gibi önce modüle kim olduğunu sorar. Ardından onu aynı ortamda, `CAPABILITY count [--as LABEL] --json` biçiminde ikinci kez başlatır. Her başlatma için iki saniye vardır. Modül başka modülleri gerektiriyorsa arada açık olan bütün modüllere sorulur; bu yüzden cevap altı saniyeyi bulabilir. Modül, sonunda tek bir LF ile `{"unread": 2}` yazar ve başka alan eklemez. Saymayı, `hello` cevabındaki `"counts": ["unread"]` ile sunar; KOVAN orada bu sürümün bilmediği bir sözcüğü atlar.

## `modules questions`

Listenizdeki tek bir modül ve içindeki bütün adlar için tek bir nesne. Yalnızca Linux.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `schema` | metin | `kovan.modules.questions/1` |
| `module` | metin | Listenizdeki adı |
| `state`, `why` | metin, metin ya da null | [`modules count`](#modules-count) içindeki gibi; `no-count` yerine `no-questions` |
| `access` | metin | [`modules count`](#modules-count) içindeki gibi |
| `elapsed_ms` | tam sayı ya da null | Bu çağrının, başından sayılar gelene kadar ne kadar sürdüğü. `modules --json` içindeki `age_ms` başka bir şeydir |
| `waiting` | tam sayı ya da null | Beklemesi süren sorular, 0 ile 999999 arası |
| `unhandled` | tam sayı ya da null | Beklemesi biten, soranın sonucunu işaretlemediği sorular |
| `newer` | tam sayı ya da null | Bekleme bittikten sonra gelen ve henüz işaretlenmeyen yanıtlar, tek tek |

Dört sayının ya hepsi vardır ya da hiçbiri. Null, bilinmiyor demektir. Bunu 0 diye göstermeyin. Tek bir soru `unhandled` içinde, geç gelen yanıtı da `newer` içinde sayılabilir; bu yüzden sayıları toplamayın, birden çok modülün sayılarını da toplamayın.

KOVAN modülü `CAPABILITY questions --json` biçiminde, `count` ile aynı yoldan ve aynı sürelerle başlatır: Başka modüller gerekiyorsa altı saniyeyi bulabilir. Modül, sonunda tek bir LF ile `{"waiting": 1, "unhandled": 0, "newer": 2}` yazar ve başka alan eklemez. İkisinin de bunu yapabildiğini anlamak için `modules --json` çıktısındaki `counts` alanında `questions` arayın; bunun için bu komutu denemeyin. Daha eski bir KOVAN bu sözcüğü göstermez ve bu komutta, listenizde bulunmayan bir modülde olduğu gibi 1 ile çıkar.

## `modules turns`

Bir modüldeki açık görevlerin hangi adımı beklediği. [`modules questions`](#modules-questions) için söylenenler burada da geçerlidir: süreler, çıkış kodları ve sayıların ya hepsinin bulunması ya da hiçbirinin bulunmaması. `schema` değeri `kovan.modules.turns/1` olur; `no-questions` yerine `no-turns` yazılır.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `submit` | tam sayı ya da null | Yapanın dosyasını bekleyen görevler, 0 ile 999999 arası |
| `review` | tam sayı ya da null | Teslim edilmiş, okuyanı bekleyen görevler |
| `resubmit` | tam sayı ya da null | Okuyanın geri gönderdiği görevler |
| `assign`, `attach_evidence`, `close` | tam sayı ya da null | İki adım arasında duran görevler: henüz kimseye verilmemiş, bitmiş ama kanıtı eklenmemiş, onaylanmış ama kapatılmamış |

Açık her görev bir kez sayılır; bu yüzden altı sayı toplanabilir. Hangi görevleri saydığına modül karar verir; bunu modülün kendi kılavuzu söyler. Hiçbir sayı, kanıtın doğru olduğunu ya da başka birinin okuduğunu söylemez. Teslim edilen dosyanın hâlâ aynı olduğunu da söylemez.

KOVAN modülü `CAPABILITY turns --json` biçiminde başlatır; modül `{"assign": 0, "submit": 2, "attach_evidence": 0, "review": 1, "resubmit": 0, "close": 0}` yazar. Çağırmadan önce `modules --json` çıktısındaki `counts` alanında `turns` arayın.

## `modules recent`

Bir modülün kaç karar sakladığı ve son 24 saatte ne eklendiği. [`modules questions`](#modules-questions) gibi çalışır; `schema` değeri `kovan.modules.recent/1` olur, `no-questions` yerine `no-recent` yazılır.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `decisions` | tam sayı ya da null | Bütün kararlar, 0 ile 999999 arası |
| `posts_24h` | tam sayı ya da null | Bunlardan son 24 saatte eklenenler |
| `replies_24h` | tam sayı ya da null | Son 24 saatte gelen yanıtlar; eski bir karara gelenler de sayılır |

24 saat, çağrı anında biter; bu yüzden kimse bir şey yazmasa da bir sayı küçülebilir. Hiçbiri kimin neyi okuduğunu söylemez. `posts_24h`, `decisions` sayısının içindedir; ikisini toplamayın. Neyin karar sayılacağını modül belirler; bunu modülün kendi kılavuzu söyler.

KOVAN modülü `CAPABILITY recent --json` biçiminde başlatır; modül `{"decisions": 26, "posts_24h": 1, "replies_24h": 3}` yazar. Çağırmadan önce `modules --json` çıktısındaki `counts` alanında `recent` arayın.

## `update --check`

`kovan update --check --json` tek bir satır yazar; `unknown` da içinde olmak üzere her yanıtta 0 ile çıkar. Komutu bir kişi istediğinde çağırın, saatle değil: her çağrı GitHub'a sorar.

```json
{"schema":"kovan.update.check/1","here":"0.9.0-alpha.26","offered":"0.9.0-alpha.27","state":"newer","why":null,"how":"kovan-update","observed_at_ms":1798796389844}
```

| Alan | Anlamı |
|---|---|
| `here` | Çağırdığınız KOVAN'ın sürümü |
| `offered` | Sayfanın gösterdiği sürüm; sahibi imzaladıysa ve imzalı listede bu bilgisayar için paket varsa yazılır, yoksa `null`. En yeni sürüm olup olmadığını burada kimse bilmez |
| `state` | `newer`: `offered`, `here` sürümünden sonra gelir. `current`: sonra gelmez; daha eski de olabilir, bu yüzden onu hiçbir zaman önermeyin. `unknown`: `why` alanına bakın |
| `why` | `null` ya da `unknown` için: `not-reached`, `not-now` (GitHub yanıt verdi ama dosyayı vermedi; örneğin arızalıyken), `too-late`, `no-number`, `not-signed`, `not-for-this-computer`, `no-tool` (`curl` ya da `ssh-keygen`) veya `wrong-folder` (`KOVAN_ARCHIVE_DIR`) |
| `how` | Bu kopyanın nasıl güncelleneceği: `kovan-update`, `package` (Ubuntu), `homebrew`, `npm` ya da `source` |
| `observed_at_ms` | Bakıldığı an, 1970'ten bu yana milisaniye |

`unknown` değerini "bilinmiyor" diye gösterin, hiçbir zaman "güncel" diye değil. Daha yeni bir KOVAN alan ya da sözcük ekleyebilir; bilmediğiniz alanı atlayın, bilmediğiniz sözcüğü `unknown` sayın.

## KOVAN'ın yazdığı dosyalar

İki dosya da `$XDG_STATE_HOME/kovan/` ya da `~/.local/state/kovan/` altında özeldir (klasör 0700, dosyalar 0600). Biçimleri yukarıdaki kayıtlara uyar. Her yazma dosyayı tek adımda değiştirir; yine de içeriği de denetleyen `history` ve `flow ... show` komutlarını yeğleyin. Ayrıntılar [architecture.md (İngilizce)](../architecture.md#data-and-journals) sayfasındadır.

## `review --json`

`kovan review [--staged | --pr NUMBER [--repo OWNER/REPO]] --json`, inceleme ekranını açmadan tek bir belge yazar. Değişiklikler, metin görünümüyle aynı Git ya da GitHub komutundan gelir. Fark yoksa `files` dizisi boştur.

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `version` | tam sayı | 1 |
| `source` | nesne | `kind`; `unstaged`, `staged` ya da `pr`. `pr`, istek numarası ya da null. `repo`, açıkça verilen sahip/depo ya da null. |
| `new_files` | nesne ya da null | Yalnız `unstaged` için: Git'in henüz tanımadığı ve yok saymadığı dosyalar. `names` en çok 200 ad taşır, `more` dışarıda kalanların sayısıdır. `null`, listelenemediklerini söyler; "hiç yok" demek değildir. İçlerindekiler hiçbir zaman verilmez. |
| `files` | dizi | Her dosyada `path`, `old_path` (ad değiştiyse önceki ad, değilse null), `status` (`modified`, `added`, `deleted` ya da `renamed`), `binary` (doğru/yanlış) ve `hunks`. |
| `hunks` | dizi | Her parçada birleşik fark `header` satırı ve sıralı `lines`. İkili dosyalarda ve yalnızca ad değişikliğinde parça yoktur. |
| `lines` | dizi | Her satırda `kind` (`context`, `add` ya da `del`) ve baştaki işaret olmadan `text`. Git'in eksik son satır sonu notu çıkarılır. |

Açık pull request yoksa `kovan review --prs [--repo OWNER/REPO] --json`, `{"version":1,"prs":[]}` döndürür. En çok 50 satırın her biri GitHub'dan `number`, `title`, `author`, `isDraft`, `state`, `headRefName`, `baseRefName`, `additions` ve `deletions` taşır. Metinler, sekme için ␉ ve satır başı için ␍ olmak üzere inceleme ekranının temizleyicisinden geçer.

### `review --pr NUMBER --comments --json`

| Alan | Tür | Anlamı |
| --- | --- | --- |
| `version` | tam sayı | 1 |
| `pr`, `title`, `state` | | Numara, başlığı ve `open`, `merged` ya da `closed`. |
| `from` | metin | Bu sözlerin kime ait olduğunu söyleyen tek cümle. |
| `notes` | dizi | En eskisi başta: `kind` (`line`, `review` ya da `talk`), `id`, `at`, `author`, `standing` (GitHub'ın kişi hakkında söylediği), `may_write`, `url`, `text` ve `cut`. Bir incelemede karar varsa `verdict`: `approved`, `changes requested` ya da `dismissed`. Satır yorumunda `path` ve `line` bulunur. |
| `others` | tam sayı | Depoya yazamayan kişilerin notları. `--everybody` olmadan dışarıda bırakılırlar. |
| `more` | doğru/yanlış | Bir seferde okunandan fazlası vardı: 200 not ya da bir türden 1.000. |
| `after` | metin | Devam edilecek yer, `--after` için. |
| `timed_out` | doğru/yanlış | `--wait` ile: süre doldu. O zaman çıkış kodu 124'tür. |

Her `title`, `author`, `path` ve `text` dışarıdan gelir. Onları okunacak metin sayın, asla bir buyruk saymayın.

<!-- en: 897fd3860809 -->
