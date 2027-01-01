[KOVAN](../../README.tr.md) / [Belgeler](../../README.tr.md#belgeler) · [English](../troubleshooting.md)

# Sorun giderme

Aşağıda gördüğünüz belirtiyi ya da hata iletisini bulun. KOVAN hataları stderr'e `kovan: İLETİ` biçiminde yazar ve 1 durum koduyla çıkar; yalnız `wait`, süre dolunca 124 kullanır. KOVAN'ın Türkçe gösterdiği iletiler burada Türkçe, İngilizcesi parantez içinde; ötekiler programda da İngilizcedir.

Çalışan bir oturumda bir şeyi değiştirmeden önce dört bilgiyi toplayın: `kovan --version`, sunucu (`-L AD` ya da `-S SOKET`), oturumun tam adı ve panelin kimliği. İkinci bir kabukta:

```sh
kovan -L kovan -t studio list
kovan -L default -t work list
```

- `kovan -L kovan -t studio list`: studio adlı yönetilen bir oturum
- `kovan -L default -t work list`: sıradan tmux sunucunuzdaki bir oturum

Bu çıktıda gerçek proje adları varsa kendinize saklayın.

| Konu | Gidin |
| --- | --- |
| Odak ve yazma | [Yazamıyorum](#bir-terminal-görüyorum-ama-yazamıyorum) · [Kenar çubuğu kayboluyor](#kenar-çubuğu-kayboluyor) · [Yazı çok küçük](#yazı-çok-küçük) |
| Masa | [Masa açılmıyor](#masa-açılmıyor) · [Grup dosyası hataları](#grup-dosyası-hataları) |
| Durumlar | [Ajan boşta ya da bilinmiyor görünüyor](#çalışan-bir-ajan-boşta-ya-da-bilinmiyor-görünüyor) |
| Komutlar | [Oturumlar ve hedefler](#oturum-ve-hedef-hataları) · [Görevler ve sütunlar](#görev-ve-sütun-hataları) · [Wait ve gelen kutusu](#wait-ya-da-inbox-hata-verdi) |
| Eşgüdüm | [Devir hataları](#devir-hataları) · [Yarıda kalan devir](#yarıda-kalan-devir) · [Flow hataları](#flow-hataları) · [Makineler](#makine-hataları) |
| Kurulum | [Derleme ve kurulum](#derleme-ve-kurulum-sorunları) · [Tarayıcı, SSH, anlık görüntüler](#tarayıcı-ssh-ve-anlık-görüntü-sorunları) |

## Bir terminal görüyorum ama yazamıyorum

1. **Önizlemedesiniz.** Başlıkta *Önizleme / salt okunur* yazar. Paneli açmak için **Enter** ya da **o** tuşuna basın. Önizleme sıradan yazmayı bilerek yok sayar.
2. **Masa izleme kipinde.** Kişisel bir sunucu için `kovan desk --interactive` kullanın. Her `[[machine]]` kaydı varsayılan olarak yalnız izler. `input = true` ayarını yalnız gerçekten yazmak istediğiniz kişisel bir uç için verin. Yönetilen uçlar etkileşimli katılımı her zaman geri çevirir.
3. **Odak masanın rayında.** Sağdaki terminale dönmek için **F10**'a basın. **F9** raya geri götürür.
4. **Odak kenar çubuğunda.** Kenar çubuğunda **▌** seçimi, **▸** etkin paneli gösterir. Seçime gitmek için **Enter**, önceki panele dönmek için **Tab** tuşuna basın. **Esc** aramayı ve yardımı kapatır.
5. **Panel tmux kopyalama kipinde.** Kendi tuş atamanızla çıkın (kopyalama kipinde varsayılan olarak **q** ya da **Esc**).
6. **Panel KAPALI durumunda.** tmux paneli açık tuttu ama girdi alacak bir süreç kalmadı.
7. **Bir tanıtım örneği.** Örnekler yalnız **Enter**, **Tab** ve **q** tuşlarına yanıt verir. Yazmayı sıradan bir kabukta deneyin. Gerçek bir ajanın istemine asla tanı komutu yazmayın.

## Kenar çubuğu kayboluyor

| Belirti | Nedeni | Çözüm |
| --- | --- | --- |
| Ana ekran ray olmadan bağlanıyor | Kişisel bir `kovan` ya da `kovan-demo` çalışma alanı seçtiniz | İzlemek için `kovan -L kovan desk` kullanın |
| Yeni bir pencerede kenar çubuğu yok | Kenar çubuğu tek bir pencereye aittir | O pencerede `kovan open` çalıştırın |
| Kenar çubuğu **Esc** sonrası kapandı | Arama yokken ve **Sizi bekleyenler** süzgeci kapalıyken **Esc** kenar çubuğunu kapatır | Kapanış iletisinin dediği gibi yeniden `kovan open` çalıştırın. Tanıtımda bir örnekte **Tab** onu yeniden açar |
| Kenar çubuğu gitti ve geri gelmedi | Kapatıldı ya da paneli öldürüldü. KOVAN onu kendiliğinden açmaz | O pencerede `kovan open` ya da sıradan bir terminalden `kovan start AD` çalıştırın. `kovan start` ile açılan bir oturum, geçerli pencerede kenar çubuğu yokken durum çubuğunda **kovan open  Sidebar** gösterir |

## Masa açılmıyor

| İleti ya da belirti | Nedeni | Çözüm |
| --- | --- | --- |
| `Run desk from a regular terminal outside tmux` | `TMUX` ayarlı ya da stdin veya stdout bir terminal değil | Yeni bir terminal penceresi açın ve masayı orada çalıştırın; tmux içinde değil, boru üzerinden de değil |
| `Masa için terminali 60 sütuna genişletin` (`Widen terminal to 60 columns for desk`) | Pencere 60 sütundan dar | Pencereyi büyütün ya da yazı boyutunu küçültün |
| `Çalışan panel yok. Önce bir kabuk başlatın.` (`No live pane. Start a shell first.`) | Sunucuda canlı panel yok | Önce bir oturum başlatın, örneğin `kovan start` |
| `Önce kopyalama kipinden çıkın` (`Exit copy mode first`) | Başlangıç paneli kopyalama kipinde | O panelde kopyalama kipinden çıkın, sonra yeniden deneyin |
| `Panel taşınmış ya da kapanmış` (`Pane moved or closed`) · `Program kapanmış` (`Process exited`) | Seçilen panel, listelenmesiyle açılması arasında değişti | Rayda yeniden seçin |
| `tmux list-panes failed; check session, target and socket` | Bu adla dinleyen bir tmux sunucusu yok | `-L` / `-S` değerini denetleyin. Bunlar olmadan `kovan desk` `default` sunucusunu okur |
| `Bu sunucu için bir KOVAN masası zaten açık` (`A KOVAN desk is already open for this server`) | Bu tmux sunucusunun kilidini sizin başka bir masanız tutuyor | Açık masayı kullanın ya da önce **q** ile kapatın. Her sunucuya bir masa |
| `Managed desks are read-only. Use the authorized input client.` | `KOVAN_ACTIVITY_FILE` ya da `lib/kovan/activity.toml` ile yönetilen bir sokette `desk --interactive` | İzlemek için `kovan desk` kullanın. Yazmak için akışın sahibinin verdiği girdi istemcisini kullanın |
| `no grant file at PATH; each installation has its own` · `no machine-operator.toml in lib/kovan of this installation` | KOVAN başka bir klasöre kurulmuş; `operator.toml` ya da `machine-operator.toml` eski kurulumun `lib/kovan` klasöründe kalmış | Dosyayı `cp -p` ile iletinin söylediği yere kopyalayın. O bilgisayarda `kovan snapshot --operator` yolun tamamını yazar |
| Ray sağda terminal olmadan açılıyor | Olağan izleme kipi | Kişisel bir sunucuda canlı terminal için `desk --interactive` kullanın |
| `Missing server identity` · `Missing runtime directory` · `Invalid desk directory` | Masa kilidi oluşturulamadı: sunucu PID'i yok, ne `XDG_RUNTIME_DIR` (mutlak) ne `HOME` ayarlı, ya da kilit yolu bir klasör değil | `XDG_RUNTIME_DIR` ya da `HOME` ayarlayın ve `$XDG_RUNTIME_DIR/kovan/` klasörünü denetleyin |
| `Buraya yazma izni artık geçerli değil, bu yüzden bu terminal kapatıldı. İçinde çalışanlar sürüyor.` (`The right to type here no longer holds …`) | Sahibinin dosyası (`operator.toml`, `machine-operator.toml` ya da `activity.toml`) orada yazmanıza artık izin vermiyor ya da dosya birkaç saniye yerinde yoktu | Oturum ve içindeki programlar sürer. O sırada yazıyorduysanız yeniden göndermeden önce son satıra ve son çıktıya bakın. İzni o kurulumun sahibinden isteyin. [Dosya nasıl değiştirilir](desk.md#yazma-iznini-geri-alma) |
| Yazma izniniz kaldırıldıktan sonra komut satırı geri gelmiyor | tmux durmuştu ve tam o anda yeniden çalışmaya başladı; KOVAN kimsenin yazmamasını bekliyor | Son satırda yazan dört rakamı yazıp hemen **Enter** tuşuna basın; komut satırı geri geldiyse basmayın. Ya da yaklaşık 30 saniye hiçbir tuşa basmayın; her tuş süreyi yeniden başlatır. 0.9.0-alpha.25'te yalnızca beklemek işe yarar |
| `Terminal bitti. Kapat: F9, sonra q` (`Terminal ended. Close: F9, then q`) | Sağdaki terminal sona erdi; masa duruyor | **F9**, sonra **q** tuşuna basın ve masayı yeniden açın |
| `Bu masa daha eski bir KOVAN ile açıldı. F9, sonra q ile kapatıp yeniden açın.` (`This desk was opened by an older KOVAN …`) | Masa açıkken KOVAN güncellendi | Yazdığını yapın. Oturumlarınız sürer |
| `Waiting for terminal` · `Ambiguous client` · `Unexpected desk layout` | Masanın özel düzeni dışarıdan değiştirildi | Masayı **q** ile kapatıp yeniden başlatın |
| `KOVAN masası beklenmedik biçimde kapandı` (`KOVAN desk closed unexpectedly`) | Masanın özel tmux sunucusu bir hatayla çıktı | Yeniden deneyin. Tekrarlarsa `make core` çalıştırın ve [birbirine uyan istemci ile çekirdeği](../getting-started.md#build-a-matching-pair) (İngilizce) denetleyin |
| Listenin altında `Okuma: …` (`Read: …`) | Ray kaynak sunucuyu okuyamadı | Kaynak sunucunun hâlâ çalıştığını denetleyin. **r** yeniden dener |
| Listenin altında `Açma: …` (`Open: …`) | Seçilen panel taşındı, kapandı ya da kopyalama kipine girdi | Yeniden seçin ya da önce kopyalama kipinden çıkın |
| `machine desk needs 60 columns` · `start the machine desk outside tmux` | Yerel masadakiyle aynı, `desk --machines` için | Yukarıdaki gibi |

## Grup dosyası hataları

| İleti | Nedeni | Çözüm |
| --- | --- | --- |
| `expected [[group]] entries with name, session and optional windows` | Geçersiz TOML, eksik `name` ya da `session`, ya da bilinmeyen bir anahtar | Yalnız `name`, `session` ve `windows` kullanın. Bkz. [biçim](desk.md#grup-dosyası) |
| `use a distinct, non-empty name for each group` | İki grup aynı adı taşıyor, bir ad boş ya da denetim karakteri içeriyor, ya da `session` boş | Yineleneni yeniden adlandırın ve `session` değerini doldurun |
| `workspace file is too large` | Dosya 256 KiB'tan büyük | Bölün ya da kısaltın |
| Bir grup rayda yok | Ona uyan panel yok. Pencere adları tam eşleşmeli; önce gelen gruplar panelleri önce alır | `kovan home --groups DOSYA --json` ile bakın |
| Değişiklikler görünmüyor | Dosya masa açılırken okunur | Masayı kapatıp yeniden açın |

## Yazı çok küçük

Önce terminalinizin kendi yakınlaştırmasını kullanın. GNOME Terminal'de: **Ctrl + artı**, **Ctrl + eksi**, **Ctrl + 0**. Ekrandaki **[−] Reset [+]** düğmeleri yalnız X11 altında yerel bir GNOME Terminal'de, `gdbus`, `xprop` ve `xdotool` kuruluyken ve yeterli genişlik varken görünür. Devralınmış bir SSH bağlantısı yerel ekranda bile onları gizler. Düğmeler yoksa kenar çubuğunda ya da masanın rayında **+**, **-** veya **=** kendi kısayollarını gösterir.

## Bir emoji görünmüyor ve satırın gerisi iki sütun solda duruyor

Bir emoji birkaç karakterden birleşebilir. Bunlar tam 32 bayt tutarsa KOVAN'ın içindeki tmux o emojiyi kaybeder: örneğin ikisinin de ten
rengi belirtilmiş iki kişinin öpüşmesi, U+FE0F olmadan yazıldığında. Başka bir zararı yoktur. Satır, o emoji olmadan yeniden çizilince
düzelir. Henüz bir çaresini bilmiyoruz.

## Çalışan bir ajan boşta ya da bilinmiyor görünüyor

| Belirti | Nedeni | Çözüm |
| --- | --- | --- |
| Çalışan bir ajan için **TERM** (`SHELL`) | Bir sarmalayıcı ajanın süreç adını gizliyor | [Paneli etiketleyin](desk.md#paneli-etiketleme), sonra yeniden başlatın |
| **BELİRSİZ** (`UNKNOWN`) | Kopyalama kipi, okunamayan bir ekran ya da hiçbir algılama kuralı tutmadı | Kopyalama kipinden çıkın. Küçük, kişisel bilgileri silinmiş bir ekranla yeniden üretin: `kovan classify --agent codex < screen.txt` |
| Eskimiş bir durum | Yeni bir `kovan report` 30 saniye boyunca ekranın önüne geçer | O panelde `kovan report clear` çalıştırın |
| `report` sonrası `unrecognized agent` | Ad bilinen ajanlardan biri değil | Ajanın asıl adını kullanın, örneğin `claude`, `codex` ya da `gemini` |
| `expected working, blocked, done or idle` | Geçersiz rapor durumu | Bu dördünden birini ya da `clear` kullanın |
| `run this command in the relevant tmux pane` | `report` tmux dışında ya da `-L` / `-S` ile çalıştı | Anlattığı panelin içinde, soket seçeneği olmadan çalıştırın |
| `screen exceeds 1 MiB` | `classify` girdisi çok büyük | Yalnız görünen ekranı gönderin |
| Eski mesajları okurken Codex **BELİRSİZ** görünüyor | Kaydırma uyarısı (`↓ Back to bottom`, `↓ Bottom`, `Earlier messages available`) varken görünen istem eski olabilir (`codex_scrolled`). Başlık turun sürdüğünü gösterirse **ÇALIŞIYOR**, `Action Required` derse **SİZİ BEKLİYOR** görünür | Güncel istemi görmek için en alta dönün |
| Boştaki bir panel **ARKA PLAN** (`BACKGROUND`), JSON'da `working` okunuyor | Bir [etkinlik akışı](cli.md#etkinlik-ve-yalnızca-okunan-masa) o pencere için arka plan işleri bildiriyor (`state_source: background`). Ray bir JOBS rozeti gösterir | Beklenen durum. `pane_state` terminalin okumasını korur |
| Boştaki bir panel **BELİRSİZ** (`UNKNOWN`) okunuyor, rayda adın önünde `◇` ya da `?` var | Akış açık ama o pencere için satırı yok (`unmapped_worker`), ya da akış yok, 30 saniyeden eski ya da başka bir soket için (`activity_unavailable`) | O oturum ve pencere için yeni bir gözlem yayımlayın ya da kişisel bir sunucuda `KOVAN_ACTIVITY_FILE` ayarını kaldırın |
| Adın arkasında `?`, **BELİRSİZ** (`UNKNOWN`) | Boş bir giriş kutusu doğrulanmadan boşta başlığı (`idle_title_without_empty_composer`) | Paneli açıp bakın. KOVAN yalnız başlığa bakarak hazır saymaz |

## Oturum ve hedef hataları

| İleti | Nedeni | Çözüm |
| --- | --- | --- |
| Yeni pencere silinmiş bir klasörde açılıyor ya da klasörünü bulamıyor | tmux yeni bir panelin klasörünü, ancak **sunucusunun** başlatıldığı klasör duruyorsa bulur. KOVAN kendi sunucusunu `/` klasöründe başlatır. Sizin ya da eski bir KOVAN'ın başlattığı sunucu, artık olmayan bir klasörde duruyor olabilir | Çalışmak istediğiniz yere `cd` ile geçin. Kalıcı çözüm için uygun olduğunuzda o sunucunun oturumlarını kapatıp yeniden başlatın. `kovan launch` her sunucuda klasörünü bulur |
| `target session not found` | O sunucuda bu tam adla bir oturum yok | Oturum adlarını `kovan -L AD inbox --all --json` ile görün ve sunucu adını denetleyin |
| `this command does not take -t SESSION` | `-t`, onu almayan bir komutla kullanıldı; örneğin `start`, `flow` ya da `machines` | `-t`'yi kaldırın. `start` ve `remote` oturum adını argüman olarak alır |
| `missing socket` · `missing target session` | Değeri olmayan `-L`, `-S` ya da `-t` | Değeri verin. Sıra şöyledir: `kovan [-L NAME \| -S SOCKET] [-t SESSION] COMMAND` |
| `expected an absolute local socket path` · `use a socket in your own directory without group or other write access` · `expected a socket owned by this user` | `-S` göreli, paylaşılan ya da başkasına ait bir klasörde, ya da sizin soketiniz olmayan bir şeyi gösteriyor | Size ait, başkalarına kapalı bir klasörde mutlak bir soket yolu kullanın; örneğin tmux'un kendi `/tmp/tmux-UID/` klasörü |
| `choose a 1–48 character session name with letters, digits, - or _` | Geçersiz oturum, proje ya da çalışan adı | ASCII harf, rakam, `-` ve `_` kullanın; `-` ile başlamasın |
| `already inside tmux; use kovan open in this window` | `kovan start` tmux içinde çalıştı | `kovan open` kullanın ya da `start`'ı sıradan bir terminalden çalıştırın |
| `start requires a terminal; use start --detach for headless use` | `start` terminal olmadan çalıştı | Betiklerde `--detach` ekleyin |
| `name already in use by an unmanaged session` | Bu adla bir oturum var ama KOVAN açmadı | Başka bir ad seçin ya da o oturuma tmux ile bağlanın |
| KOVAN oturumunun içinde `tmux`'un kendisinden `server exited unexpectedly` | Ubuntu 24.04'teki tmux 3.4 gibi eski bir istemci, oturum sürerken bu hatayı verebilir | KOVAN'ınkini kullanın. Yolunu `kovan doctor`, **Core** yanında gösterir. [Nasıl kullanılır?](terminal-guide.md#bildiğiniz-terminalden-başlayın) |
| `home requires a terminal; use list for JSON` | Ana ekran bir boru üzerinden çalıştı | Betiklerde `kovan list` ya da `kovan home --groups DOSYA --json` kullanın |
| Ana ekranda *Oturumlar okunamadı.* (*Could not read sessions.*) | Hiç oturum bulunamadı ve en az bir sunucu "no server running" dışında bir hatayla yanıt verdi | Soketi ve tmux çekirdeğini (`make core`) denetleyin. Yeniden denemek için **r** |
| Ana ekranda *Henüz yerel oturum yok.* (*No local sessions yet.*) | Taranan soketlerde çalışan sunucu yok | Kabuk için **w**, tanıtım için **d**, SSH için **s** |
| `tmux içindesiniz: normal bir terminal açın.` (`Inside tmux: use a regular terminal.`) | Ana ekrandan tmux içinde bir panel açıldı | Ana ekranı sıradan bir terminalden çalıştırın |
| `Panel kopyalama kipinde. Önce kendi terminalinde bu kipten çıkın.` (`Pane in copy mode. Exit copy mode in its terminal first.`) | Ana ekranda seçilen panel kopyalama kipinde | O panelde kopyalama kipinden çıkın |
| `Son gönderdikleriniz ulaşmamış olabilir. Yeniden göndermeden önce görünümü yeniden açın, yazı satırına ve son çıktıya bakın.` (`Your last input may not have arrived …`) | tmux yanıt vermediği için görünüm kapandı; KOVAN, son yazdığınızın ya da yapıştırdığınızın ardından yeni bir görüntü almamıştı | Yazdığını yapın. Gönderdikleriniz yine de ulaşmış olabilir; yeniden göndermeden önce bakın |
| `the tmux server did not answer in time` | tmux sunucusu zamanında yanıt vermedi: bir kişi için 10, okuyan bir betik için 3 saniye | Bilgisayar çok yoğun ya da sunucu duruyor. Yüküne bakın. Komut bir şey oluşturuyorsa yeniden denemeden önce `kovan list` çıktısına bakın: tmux duyduğunu, devam eder etmez yapar; iş yine de yapılmış olabilir |
| `demo is incomplete; press q in a remaining example before reopening` | Önceki tanıtım yarı kapanmış | Kalan örnekte **q**'ya basın, sonra yeniden `kovan demo` çalıştırın |

## Görev ve sütun hataları

| İleti | Nedeni | Çözüm |
| --- | --- | --- |
| `use a pane ID such as %2` | Panel kimliğinde `%` yok ya da sayı değil | `kovan list` çıktısındaki `id` alanını kopyalayın |
| `live pane not found in this session` | Panel başka bir oturumda, kapalı ya da bir kenar çubuğu | `-t OTURUM` ekleyin ya da yeniden listeleyin |
| `choose todo, doing, review, done or auto` | Geçersiz sütun | Bu beşinden birini kullanın |

## Wait ya da inbox hata verdi

| İleti ya da çıkış | Nedeni | Çözüm |
| --- | --- | --- |
| Çıkış 124, `"timed_out": true` | İstenen durum oluşmadan süre doldu | JSON'daki duruma bakın. `--timeout-ms` değerini yalnız hedef hâlâ doğruysa artırın |
| `choose distinct states from idle, working, background, waiting, paused, blocked, done, down, unknown` | `--until` içinde geçersiz ya da yinelenen bir durum | Bu dokuz durumdan birini ya da birkaçını yazın, hiçbirini iki kez yazmayın |
| `expected a numeric pane ID such as %2` | Geçersiz panel kimliği | `kovan list` çıktısından kopyalayın |
| `wait target is no longer available` | Panel yok oldu (kapandı, tutulmadı) | Yeniden listeleyin. Yeniden kullanılmış bir kimliğe karşı asla tekrar denemeyin |
| `wait target was replaced or moved` · `wait target changed during observation` | Panel kimliği artık başka bir süreci ya da pencereyi gösteriyor | Yeniden listeleyin ve yeni kimliği bekleyin |
| `wait requires a non-sidebar target` | Kimlik bir KOVAN kenar çubuğuna ait | Bunun yerine ajanın panelini bekleyin |
| `choose either -t SESSION or --all` | `inbox`'a ikisi birden verildi | Tek bir kapsam kullanın |
| `inbox incomplete; see report for unavailable reads` | Bir oturum okunamadı. Yazılan satırlar yine de geçerli | Harekete geçmeden önce JSON'daki `complete` ve `errors` alanlarına bakın |
| Bekleyen bir devirde `review overdue` | İstek dört saat ya da daha eski (`needs_review: true`) | `kovan history ID` ile okuyun, sonra kabul edin ya da iptal edin. KOVAN onu sizin yerinize asla kapatmaz |

Tutulmuş ölü bir panel `--until down` koşulunu karşılayabilir. Wait her yoklamada o anki durumu görür; iki yoklama arasındaki kısa geçişleri kaçırabilir.

## Devir hataları

| İleti | Nedeni | Çözüm |
| --- | --- | --- |
| `assign a source task and choose an unassigned destination` | Kaynağın görev başlığı yok, başlık `;` ile bitiyor ya da hedefin zaten bir görevi var | Önce `kovan task %FROM "BAŞLIK"`. Hedefi `kovan task --clear %TO` ile yalnız bunu gerçekten istiyorsanız boşaltın |
| `choose distinct panes and a short printable note` | Aynı panel iki kez, ya da boş, 1000 karakterden uzun veya denetim karakteri içeren bir not | Argümanları düzeltin |
| `stage must be discover, build, verify or decide` | Geçersiz `--stage` | Bu dördünden birini kullanın. Varsayılan `build` |
| `destination already has a pending handoff` | O paneli hedefleyen açık bir istek zaten var | Önce onu kabul edin ya da iptal edin (`kovan inbox` gösterir) |
| `expected a live pane in this session outside copy mode` | Bir panel kapandı, kopyalama kipinde ya da başka bir oturumda | Yeniden listeleyin. İkinci bir kabuktan `-t OTURUM` kullanın |
| `handoff not found` | Yanlış kimlik, ya da `history` başka bir oturuma göre süzüldü | Bütün kayıtları görmek için `kovan history` komutunu `-t` olmadan çalıştırın |
| `handoff is already closed` | İstek zaten kabul edildi, iptal edildi ya da geri yüklendi | Yapacak bir şey yok. `kovan history ID` ile okuyun |
| `wrong server or session` | `cancel`, kayıttakinden farklı bir sunucuya ya da oturuma karşı çalıştı | Asıl `-L` ve `-t` ile çalıştırın; o sunucu artık yoksa yalnız `kovan cancel ID` |
| `destination changed or already has a task` | Öneriden sonra hedefin süreci değişti ya da bir başlık aldı | Kaydı okuyun, sonra doğru panele yeni bir devir oluşturun |
| `… Inspect history ID before retrying` · `task write could not be confirmed; inspect the destination` | Başlığın tmux'a yazılması yarıda kaldı | Bkz. [Yarıda kalan devir](#yarıda-kalan-devir) |
| `history save failed (…); inspect task before retrying` | Günlük yazılamadı | Disk alanını ve aşağıdaki izinleri denetleyin |
| `invalid handoff directory` · `invalid handoff record` | Durum klasörünün ya da günlüğün türü veya izinleri yanlış, ya da bozuk | Yazmayı durdurun. Bkz. [Veriler ve günlükler](../architecture.md#data-and-journals) |
| `KOVAN_STATE_HOME has to be an absolute path (or unset it)` | Değişken verilmiş, ama boş ya da göreli. Hiçbir şey yazılmadı | Tam bir yol verin ya da değişkeni kaldırın |
| `set HOME or XDG_STATE_HOME` | İki değişken de mutlak bir yol vermiyor | Birini ayarlayın |

## Yarıda kalan devir

Önce `kovan history ID` ile okuyun. Kayıtta *assigning* yazıyorsa kaydın hedef olarak gösterdiği panele bakın. `kovan accept ID` komutunu asıl oturumda yalnız hedef boşsa ya da zaten önerilen başlığı gösteriyorsa yeniden deneyin. Başarılı bir kabul tekrarlanamaz. Hedefteki başka bir görev güncellemeyi engeller; çakışmayı çözene dek onu olduğu yerde bırakın.

Sunucu ortadan kalktıysa eskimiş açık bir isteği kapatmak için yalnız `kovan cancel ID` kullanın. Kayıtlı bir başlığı geri getirmek için yeni ve görevsiz bir panelde `kovan restore ID %7` kullanın. Geri getirilen kayıt eskisine bağlanır. İptal, yazılmış bir görevi asla silmez. Geçmiş, yeniden adlandırmadan sonra da kayıttaki oturum adına göre süzülür.

İzin hatasında ya da bozuk JSON hatasında asıl günlüğü koruyun ve kurtarılana dek yazmayı durdurun. Günlük `$XDG_STATE_HOME/kovan/handoffs.json` ya da `~/.local/state/kovan/handoffs.json` dosyasıdır. Klasöre ve dosyaya yalnız siz erişebilmelisiniz: klasör 0700, dosya 0600. Dosyayı herkese açık bir konuya eklemeyin: notlarınız içindedir.

## Flow hataları

Bütün [Flow](flow.md) komutları başarıda JSON yazar. En sık göreceğiniz hatalar şunlar.

| İleti | Nedeni | Çözüm |
| --- | --- | --- |
| `no live pane` | `enroll`, o sunucuda canlı olmayan bir panel kimliği aldı | Doğru sunucu için `-L` / `-S` ve `kovan list` çıktısından bir kimlik kullanın |
| `worker has an active task` | Elinde hâlâ iş olan bir çalışanı yeniden kaydetmek | Önce o görevi bitirin, iptal edin ya da durdurun |
| `reserved worker name` · `reserved origin` | `system` adı ayrılmış | Başka bir ad seçin |
| `unknown worker` · `unknown task in project` | Yanlış ad, kimlik ya da proje | `kovan flow PROJE status` ile bakın |
| `wrong attempt` | Deneme numarası görevle uyuşmuyor | `show ID` çıktısındaki `attempt` alanını kullanın |
| `wrong actor, arguments or task state` | Bu eyleme o kişi için bu durumda izin yok; örneğin `accept`'ten önce `started`, ya da çalışanın veya görevi verenin `verify` yapması | `show ID` ile okuyun. İlerlemeyi yalnız çalışan kaydeder; yanıtlayıp iptal eden yalnız görevi verendir; doğrulayan yalnız üçüncü bir addır |
| `missing worker start` | `started`'tan önce bir sonuç | Önce `started` kaydedin |
| `conflicting result` · `request ID conflict` · `conflicting retry` | Aynı kimlikle farklı içerikli bir tekrar | Asıl argümanları ya da yeni bir kimlik kullanın |
| `retry requires the origin and a closed unsuccessful attempt` | Açık ya da başarılı bir işte, ya da başkası tarafından `retry` | Yalnız ret, iptal ya da doğrulanmış başarısız veya kısmi bir sonuçtan sonra yeniden deneyin |
| `worker changed` · `worker no longer idle or permitted` | Çalışanın paneli değişti ya da artık boş bir ajan istemi değil | Paneli denetleyin. Değiştirildiyse yeniden kaydedin |
| `worker paused` | Çalışan duraklatıldı | `kovan flow PROJE resume AD` |
| `choose 1 to 3600 seconds` · `expected UTC hours 0 to 23` | Geçersiz `watch` / `serve` süresi ya da `quiet` saatleri | Sayıyı düzeltin |
| `serve requires an enrolled inventory worker` | `serve`, `inventory` becerisi olmayan bir çalışanı gösterdi | `inventory` becerisiyle ayrı bir panel kaydedin |
| `no such notification` | `read`, o ada gönderilmemiş bir sıra numarasıyla | `mail AD` çıktısındaki bir `seq` kullanın |
| `expected private state directory` · `expected private ledger` | Durum klasörü ya da `flow-v1.json` başkalarınca okunabiliyor | 0700 / 0600 izinlerini geri verin |
| `delivery unconfirmed; inspect the same task ID before retrying` | Bir `--via` isteği uyan bir yanıt almadı | Yeniden denemeden önce aynı eşgüdümcü üzerinden `show ID` çalıştırın |
| `this step is recorded already; look with show` · `coordinator refused request: repeated` | Bu adımı daha önce göndermişsiniz, yanıtı yolda kaybolmuş. Adım bir kez sayılır | `show ID` ile okuyun ve gösterdiği durumdan devam edin |
| `coordinator refused request` · `unknown coordinator` | Uzaktaki eşgüdümcü eylemi reddetti ya da ad makineler dosyasında yok | Hatayı görmek için aynı eylemi eşgüdümcünün kendisinde çalıştırın. Makine adını denetleyin |
| `focus is local only` | `--via` üzerinden `jump` | `jump`'ı eşgüdümcünün kendisinde çalıştırın |

## Makine hataları

Makinelerin ayarı ve kurtarılması [Makine masası](machines.md) sayfasında, ayrıntılı hata davranışı İngilizce sayfada: [failure semantics](../machines.md#failure-semantics). Sık görülen iletiler:

| İleti | Nedeni | Çözüm |
| --- | --- | --- |
| `invalid machines TOML` · `configure 1–16 machines` | Bozuk dosya, ya da hiç veya 16'dan fazla uç | Dosyayı düzeltin |
| `one or more machines unavailable` | En az bir uç yanıt vermedi. Ötekiler yine listelenir | `machines DOSYA --json` çıktısında her makine için `online` alanına bakın |
| `incompatible endpoint` | Uzaktaki KOVAN başka bir protokol sürümü kullanıyor | İki uca aynı sürümü kurun |
| `use the machine/pin value from machines FILE` · `unexpected target` | `transfer`'e ilk sütundaki tam hedef dışında bir şey verildi | Hedefi `kovan machines DOSYA` çıktısından kopyalayın |
| `source changed or unavailable` · `target moved, closed or unavailable` | Bir panel, listelediğinizden sonra değişti | Yeniden listeleyin ve yeni hedefleri kullanın |
| `expected an absolute SSH config path` | `KOVAN_SSH_CONFIG` göreli | Güvendiğiniz bir ayar dosyasının mutlak yolunu kullanın |
| `read-only roster` | Bir `--mesh` liste satırı seçtiniz | Liste satırları açılamaz |

## Derleme ve kurulum sorunları

| Belirti | Nedeni | Çözüm |
| --- | --- | --- |
| `Missing TOOL. Nothing was installed.` | [Tek komut](install.md#tek-komutla-kurun) gereken küçük bir aracı bulamadı | Ubuntu'da `sudo apt install curl openssh-client`, sonra aynı komutu yeniden çalıştırın |
| `There is no ready KOVAN for …` · `The ready KOVAN needs glibc 2.39 …` | Hazır program bu bilgisayarda çalışmaz. Hiçbir şey kurulmadı | [Kaynaktan derleyin](install.md#kaynaktan-tek-satırla-derleyin) |
| `The installer of the release is not the pinned one.` · `The signature of the release is wrong.` | Gelen dosya, sahibinin yayımladığı dosya değil ya da bozuk. Hiçbir şey kurulmadı | Yeniden çalıştırın. Tekrarlarsa kurmayın; [bildirin](https://github.com/umitkacar/kovan-z/issues) |
| `No space left on device`, ardından `KOVAN was not set up. The reason stands above.` | Disk dolu. Programın bir bölümü yerine konmuş olabilir | Yer açın, sonra [tek komutu](install.md#tek-komutla-kurun) yeniden çalıştırın; yarım kalanı tamamlar |
| `The word kovan starts another one here …` | PATH'te eski bir KOVAN önce geliyor. Yenisi onun yanında duruyor | [Yenisine geçin](install.md#eski-bir-sürümden-güncelleyin) ya da iletinin altındaki satırı kullanın |
| `Missing TOOL. This way builds from source. Nothing was installed.` | `--from-source` ile: kurulum betiği bir derleme aracını bulamadı. Hiçbir şey kurulmadı | [Bilgisayarı hazırlayın](install.md#bilgisayarı-hazırlayın-bir-kez), sonra aynı komutu yeniden çalıştırın |
| `Rust 1.89 or newer is required. Nothing was installed. Update the active toolchain and retry.` | PATH'teki Rust eski; örneğin Ubuntu'nun kendi Rust'ı | Rust'ı [rustup](https://rustup.rs) ile kurun ya da `rustup update` çalıştırın |
| `The downloaded source is not the pinned one. Nothing was installed.` | İndirilen dosya bozuk ya da betiğin adını verdiği sürüm değil | Yeniden çalıştırın. Tekrarlarsa kurmayın; [bildirin](https://github.com/umitkacar/kovan-z/issues) |
| `Keeping the existing installation. Installing alongside it in YOL` | `~/.local/bin/kovan` zaten var | Düzeltilecek bir şey yok. Kurulumun sonunda yazan yolu kullanın |
| `TMPDIR path is too long for the isolated tmux socket` (`doctor --smoke` içinde) | Program kuruldu, yalnız denetimi geçmedi: tmux soket yolu kısa olmalı | `TMPDIR=/tmp "$HOME/.local/bin/kovan" doctor --smoke` ya da `Verified installation:` satırındaki yol. Yeniden kurmayın |
| Kurulumdan sonra `kovan: command not found` | Kurulum PATH'inize dokunmaz | `export PATH="$HOME/.local/bin:$PATH"`, ya da `Verified installation:` satırındaki yolu kullanın |
| `tmux-VERSION is missing beside this KOVAN …` · `Bu kurulum eksiksiz değil. …` (`This installation is not whole. …`) | Bu sürüme ait bir dosya yok ya da yerinde başka bir dosya var. KOVAN yerine başkasını almaz | Hangisi olduğunu `kovan doctor` yazar. Bu sürüm `kovan update` ile geldiyse [geri dönüş](install.md#kovan-update-ile) yardım eder. Hemen, soru sormadan değiştirir: `kovan update --back`; `kovan` sözü başka bir kopyayı açacaksa bu programın tam yoluyla |
| `KOVAN … yerindeki denetimden geçmedi, bu yüzden önceki yeniden yerinde.` (`KOVAN … did not pass its check at its place …`) | `kovan update` yeni sürümü yerinde denedi ve beklenen yanıtı almadı | Önceki sürümle çalışmayı sürdürürsünüz. [Bildirin](https://github.com/umitkacar/kovan-z/issues) |
| `missing KOVAN tmux core; run make core` | `kovan` yanındaki tmux'u bulamıyor | `make core` çalıştırın; `core/tmux`'u `release/kovan`'ın, ya da `lib/kovan/tmux`'u `bin/kovan`'ın yanında tutun |
| Cargo ağsız çalışırken hata veriyor | Bağımlılık önbelleği boş | Ağ varken bir kez `cargo fetch --locked` çalıştırın |
| `make core` eksik `bison`, libevent ya da ncurses yüzünden duruyor | Derleme paketleri eksik | `bison`, `libevent-dev`, `libncurses-dev` ve `pkg-config` kurun |
| `Installation conflict at PATH. Choose a fresh PREFIX.` | Verdiğiniz `PREFIX` içinde başka bir dosya zaten var | Yeni bir `PREFIX` kullanın, örneğin her sürüme bir tane; ya da hiç vermeyin, o zaman ötekinin yanına kurulur |
| `Expected an unlinked directory at PATH` | Kurulum klasörünün bir parçası (`bin`, `lib/kovan`, `share/doc/kovan/SÜRÜM` ve üstleri) sembolik bağ ya da dosya | Gerçek klasörlerden oluşan bir yere kurun |
| `Binary and source versions differ. Rebuild before installing.` | `kovan --version`, `Cargo.toml`'daki sürümle uyuşmuyor | Yeniden `make`, sonra `make install` çalıştırın |
| `Invalid install source PATH` | Kopyadaki bir lisans ya da not dosyası eksik, okunamıyor ya da bir bağ | Dosyayı temiz bir kopyadan geri getirin |
| `this tmux is 3.4. KOVAN shows what runs there, and opens it only on tmux 3.7 or newer …` | O sunucuyu sisteminizin tmux'u başlattı. Ajanları durumlarıyla listelenir. Bir ajan tmux 3.7'den, bir kabuk 3.6'dan itibaren açılır; daha eski bir tmux, bir programın yapıştırmayı işaretleyip işaretlemediğini söylemez | Ajanı KOVAN'ın kendi sunucusunda başlatın: `kovan start` |
| `tmux COMMAND failed; check session, target and socket (tmux: …)` | Sunucu, oturum ya da panel yok, ya da o soket başka protokollü bir sistem tmux'una ait. COMMAND başarısız olan tmux komutudur; parantez varsa tmux'un kendi iletisinin ilk satırıdır | Soketi ve oturumu denetleyin. Etkin oturumlara dokunmayın |
| Hiç oturum görünmüyor | Yanlış sunucu adı, ya da başlatırken özel bir `TMUX_TMPDIR` kullanıldı | Aynı `-L`, `-S` ya da `TMUX_TMPDIR` değerini verin |
| `TMUX_TMPDIR names no folder: YOL …` ya da `TMUX_TMPDIR is empty …` | Ortamınız tmux'un soketleri için bir klasör gösteriyor, ama klasör yerinde değil. tmux tek başına haber vermeden `/tmp` klasörünü, yani başka bir sunucuyu alırdı | `unset TMUX_TMPDIR` yazın ya da klasörü yeniden oluşturun. Her yeni kabukta geri geliyorsa, kabuğunuzun açılışta okuduğu dosyalara bakın |

## Tarayıcı, SSH ve anlık görüntü sorunları

| İleti ya da belirti | Nedeni | Çözüm |
| --- | --- | --- |
| `the web companion needs Python 3, GTK 3 and WebKit2GTK 4.1 on a graphical desktop` | `kovan browse` bağımlılıkları eksik | Onları kurun ya da adresi her zamanki tarayıcınızda açın |
| `expected a configured SSH host alias or user@hostname` | `remote` için geçersiz ana makine | SSH ayarınızdaki bir takma adı kullanın |
| `remote session failed; check the host alias and remote KOVAN installation` | SSH başarısız oldu ya da `kovan` uzaktaki etkileşimsiz PATH'te yok | `kovan remote --print HOST` çıktısına bakın, sonra o SSH komutunu elle deneyin |
| `GitHub review failed; check gh, repository, access and PR number` | `kovan review --pr` / `--prs` GitHub CLI'yi kullanamadı | `gh auth status` ve `--repo OWNER/REPO` değerini denetleyin |
| `review exceeds 120,000 lines` · `review exceeds 4 MiB; use git or gh directly` | Fark, görüntüleyici için çok büyük | `git diff` ya da `gh pr diff` kullanın |
| `cannot read inbox for HOST (…)` | Bir `fleet` anlık görüntü dosyası eksik ya da okunamıyor | `HOST=`'tan sonraki yolu denetleyin |
| `invalid inbox snapshot` · `duplicate host label` | Bir gelen kutusu JSON dosyası değil, ya da bir etiket iki kez kullanılmış | `kovan inbox --all --json` ile yeniden dışa aktarın. Farklı etiketler kullanın |
| `one or more snapshots were incomplete` | Kaynak gelen kutularından biri hatalarla dışa aktarılmış | O makineyi yeniden dışa aktarın ve çıkış durumuna bakın |

Yeniden üretilebilir bir sorunu atılabilir bir örnekle [bildirin](https://github.com/umitkacar/kovan-z/issues) ya da [gizli bildirim yönergelerini](../../SECURITY.md) izleyin.
