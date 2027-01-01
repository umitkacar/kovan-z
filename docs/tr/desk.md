[KOVAN](../../README.md) / [Türkçe](README.md)

# Masa

Masa, bir tmux sunucusundaki tüm oturumları tek bir rayda gösterir. Seçili panel, `--interactive` ile sağda canlı açılır; onsuz masa salt okunurdur. İngilizce asıl sayfa: [The desk](../desk.md).

## Hangi masa?

| İstediğiniz | Komut | Not |
| --- | --- | --- |
| Bir sunucunun oturumları tek rayda, salt okunur | `kovan desk` | `-L` veya `-S` verilmezse `default` sunucu |
| Aynısı, sağda yazarak | `kovan desk --interactive` | Yalnız kişisel sunucuda; etkinlik akışının yönettiği sokette reddedilir |
| `kovan start` sunucusu | `kovan -L kovan desk` | |
| Rayı ekiplere göre sırala ve adlandır | `kovan desk --groups teams.toml` | Aşağıdaki grup dosyası |
| Birden çok makine tek rayda | `kovan desk --machines machines.toml` | Yazmak için o makinenin kaydına `input = true` gerekir: [Makineler](machines.md) |

## Başlatma

- tmux **dışında** normal bir terminal; masa başka bir tmux istemcisinin içine girmez.
- Etkileşimli düzen için en az **60 sütun**; ray genişliğin üçte biridir (21–38 sütun).
- Sunucuda en az bir çalışan panel.
- Aynı sunucuda sizin ikinci bir masanız açık olamaz. Duvar için `--monitor` bu sınırın ve 60 sütunun dışındadır.

Pencere başlığı sağdaki paneli adlandırır (ör. `KOVAN • Desk — studio / api-tests`). Başlatıcınız pencereyi başlıkla buluyorsa `KOVAN_DESK_TITLE='KOVAN • Teams'` ile sabit bir önek verin.

## Neden iki liste var?

`kovan desk --interactive` başlangıçta solda tek listeyi, sağda yalnızca seçtiğiniz paneli gösterir. Diğer kullanıcıların kenar çubuğu, pencere boyutu ve seçimi değişmez. Kabuk başka bir program başlattığında aynı paneli izlemeye devam edersiniz. Bu görünüm için tmux 3.7 veya üzeri gerekir ve `synchronize-panes` kapalı olmalıdır.

Tek panelde kaynak oturumun durum çubuğu görünmez. Başka bir kullanıcı seçimi değiştirse de sizin seçtiğiniz panel açık kalır. İlk panel güvenli biçimde açılamazsa KOVAN nedenini bildirir ve terminalinize döner.

**Yazmadan önce komut istemini kontrol edin.** Masa paneli izler. Ajan sonlandığında arkasındaki kabuk, ajana yazdığınız bir sonraki satırı komut olarak çalıştırabilir.

Masa küçükse imleci görünür tutmak için panelin bir bölümünü gösterir. Üst veya sol kenar görünmüyorsa program fare olaylarını almaz. Soldaki listeye yine tıklayabilirsiniz. Geçmiş tuşları, fare desteği, bağlantılar ve pano isteklerinin nasıl süzüldüğü için [Bağımsız klavye görünümü](cli.md#bağımsız-klavye-görünümü) bölümüne bakın.

Diğer panelleri görmek için **F9** ile listeye geçin, bir satır seçip **w** tuşuna basın. Pencerenin varsa kenar çubuğu da görünür. Tek panele dönmek için yeniden **F9** ve **w** tuşlarına basın. Yönetici masası her zaman tam pencereyi gösterir.

**F9** ile en soldaki listeye geçin. **F10** ile sağdaki terminale dönene kadar tuşlar soldaki listeye gider. Bir satırı **Enter** tuşuyla veya tıklayarak açtığınızda da klavye odağı sağa geçer. Yazmadan önce sağda hangi panelin etkin olduğunu kontrol edin.

Örneğin `two` sunucusunun `garden` oturumunda yeni pencerelerin kenar çubuğu olmadan açılması için KOVAN ile gelen tmux istemcisini kullanın. Yolunu nasıl bulacağınızı [Paneli etiketleme](#paneli-etiketleme) bölümü anlatır:

```sh
core="/home/siz/.local/lib/kovan/tmux"
"$core" -L two set-option -t garden @kovan-window-sidebar off
```

Kendi sunucu ve oturum adlarınızı yazın; sunucuyu `-L` belirler. Bu ayar açık kenar çubuklarını etkilemez. Birini kapatmak için odağı o kenar çubuğuna taşıyın, aramadan çıkın ve **q** tuşuna basın. Aynı pencereyi paylaşan herkes için kapanır. En soldaki listede **q** tuşu masayı kapatır.

## Tuşlar

| Tuş | Nerede | Ne yapar |
| --- | --- | --- |
| **F9** · **F10** | Her yerde | Soldaki listeye · sağdaki terminale geçer |
| **Ctrl-]** | Tek panelde | Masayı kapatır. Bu tuşu programa göndermek için önce **F9** ve ardından **w** ile tam pencereye geçin |
| **w** | Kişisel masanın listesinde, arama dışında | Seçili panel ile tam pencere arasında geçiş yapar |
| **↑ ↓** ya da **j k**, fare tekerleği | Listede | Seçimi taşır |
| **Enter** ya da satıra tıklama | Listede | O paneli sağda açar ve klavyeyi ona verir |
| **/** | Listede | Arar; **Esc** aramayı temizler |
| **r** | Listede | Hemen yeniler |
| **q** ya da **Ctrl-c** | Listede | Masayı kapatır |

- Tek panelde **Ctrl-b** programa gider. tmux kısayolları için tam pencereye geçin. Bu görünümde seçiminizi diğer kullanıcılar da görür. Kişisel masada tam pencere için `detach-on-destroy` açık olmalıdır.
- Tek panel görünümünde panel sona ererse masa kapanır. Sunucu yanıt vermeyi keserse bağlantı düzeldiğinde listede **Enter** ile paneli yeniden açın.
- Kopyalama kipindeki bir panel açılmaz. Tek başına izlediğiniz panel kopyalama kipine girerse masa kapanır. Kaynakta bu kipten çıktıktan sonra masayı yeniden açın.

## Yazma iznini geri alma

Ayrı bir operatör kurulumunda masadan yazabilmek, kurulumun sahibinin bir dosyada verdiği izne bağlıdır. İznin nasıl verildiğini İngilizce sayfa anlatır: [Local operator keyboard](../desk.md#local-operator-keyboard). KOVAN 0.9.0-alpha.25'ten beri bu dosyaya yalnızca açılışta değil, terminal açık kaldığı sürece saniyede bir bakar.

- **İzni geri almak için** dosyayı kaldırın ya da içine `keyboard = false` yazın. Açık terminal kendiliğinden kapanır ve nedenini yazar. Dosya izin vermediğinde bu bir iki saniye sürer; dosya yerinde değilse, geçersizse ya da artık yalnızca sahibine açık değilse birkaç saniye.
- **Dosyayı değiştirip yazmayı sürdürmek için** yenisini `0600` kipiyle yanına kaydedin ve eskisinin üzerine taşıyın: `mv operator.toml.new operator.toml`. Eskisini önce kaldırmayın; dosya birkaç saniye yerinde olmazsa izin kalkmış sayılır.
- **Neler sürer:** oturum ve içindeki programlar. KOVAN yalnızca bu terminali kapatır, oturumu ya da sunucuyu kapatmaz. Terminal siz yazarken kapandıysa yeniden göndermeden önce son satıra ve son çıktıya bakın.
- **Sonra** listede `Terminal bitti. Kapat: F9, sonra q` yazar. **F9**, ardından **q** tuşuna basın.

`desk --interactive` içinde **F9**, sonra **w** ile açılan tam pencere de, `activity.toml` o sunucunun adını içermeye başladığında ya da geçerliliğini yitirdiğinde aynı biçimde kapanır. Tek panel görünümü ise her tuştan önce izne bakar ve bir sonraki tuşta kapanır.

tmux durmuşken izin kalkar ve tmux tam o anda yeniden çalışmaya başlarsa KOVAN son satırda `Çıkmak için 4821 yazın` diye sorabilir. Rakamlar her seferinde yenidir. Kısa bir süre bekleyin, orada yazan dört rakamı yazın ve hemen **Enter** tuşuna basın. Komut satırı daha önce geri geldiyse **Enter**'a basmayın; tuş o anda orada duran programa gider. Rakamları yazmazsanız komut satırı, hiçbir tuşa basılmadan geçen yaklaşık 30 saniyenin sonunda geri gelir; her tuş süreyi yeniden başlatır. 0.9.0-alpha.25'te yalnızca beklemek işe yarar.

`su` ile geçilen başka bir hesapta KOVAN terminalinizi ikinci kez açamaz. O hesaba kendi terminalinde doğrudan giriş yapın ve masayı orada açın.

Daha eski bir KOVAN'ın açtığı masa, siz sonradan güncellemiş olsanız da dosyaya yalnızca açılışta bakar. İzni geri almadan önce o masayı kapatın.

Bu dosya, aynı hesabı paylaşanlar arasında bir kuraldır, duvar değildir: o hesaba girebilen kişi yalnızca tmux ile de yazabilir.

## Kaç terminal bağlı?

```sh
kovan -L kovan desk --clients
```

Bu sunucuya o anda kaç terminalin bağlı olduğunu yazar; yalnızca izleyenler de sayılır. Başka bir sunucu için `-L` ardına onun adını ya da `-S` ile soketinin yolunu yazın. Terminalleri sayar, kişileri değil: bir kişinin birkaç terminali açık olabilir. Yanıtların anlamı [CLI başvurusunda](cli.md#desk---clients).

**Sıfır, orada kimsenin yazamayacağı anlamına gelmez.** Tek panel görünümü sayılmaz; o, her tuştan önce izne bakar. Askıya alınmış bir terminal de sayılmaz; geri dönebilir.

## Paneli etiketleme

Bir sarmalayıcı ajanın adını gizliyorsa ajanı başlatmadan önce panelde şu komutları çalıştırın.

Kullandığınız KOVAN ile gelen tmux'u kullanın. `kovan doctor` çalıştırın; `kovan` sözü başka bir kopyayı açıyorsa programın tam yolunu yazın. Sonunda `Runtime ready` görürseniz **Core** yanındaki yol o tmux'tur. Yolun tamamını tırnakların arasına yazın, her terminalde bir kez:

```sh
core="/home/siz/.local/lib/kovan/tmux"
"$core" set-option -p @kovan-agent codex
"$core" set-option -p @kovan-name reviewer
```

Sunucuyu bu yol belirlemez. `kovan start` oturumunun içinde komut o oturumun sunucusuna gider. Kendi tmux sunucunuzda onun istemcisini kullanın. [Eski bir istemci neden `server exited unexpectedly` hatası verebilir?](troubleshooting.md#oturum-ve-hedef-hataları)

Araç değiştirirken etiketleri `"$core" set-option -pu @kovan-agent` ve `"$core" set-option -pu @kovan-name` ile kaldırın.

## Durumlar

| Kelime | Anlamı |
| --- | --- |
| ÇALIŞIYOR | Tur canlı |
| ARKA PLAN | Tur bitti, arka planda iş veya izleyici sürüyor |
| HAZIR | Boşta. Yeni bir iş verebilirsiniz |
| HAZIR ✎ | Boşta, ama yazı alanında gönderilmemiş bir satır var. Satırı gönderin ya da silin; o zamana kadar KOVAN oraya bir şey göndermez. Dar sütunda TASLAK |
| ASKIDA | Ajan iş başında: arka plandaki kendi ajanlarını bekliyor ya da beklediğini bildirdi |
| ONAY BEKLİYOR | Bir izin istiyor |
| SİZİ BEKLİYOR | Bir yanıt, seçim veya onay istiyor; hangisi olduğu ekrandan kesin anlaşılmıyor |
| BİTTİ | Ajan bittiğini bildirdi ya da ekranda açık bir bitiş işareti var. İşin başarılı olduğunu kanıtlamaz; sonucu inceleyin |
| HATADA DURDU | Boşta; son turu bir hatada bitti, örneğin bir sınırda ya da girişte. KOVAN bunu şimdilik Claude Code için görür. Açıp hatayı okuyun; yeniden isterseniz sürdürür |
| BELİRSİZ | Ajan tanındı, durumu anlaşılamadı. Açıp bakın |
| KAPALI | Program sona erdi, tmux paneli açık tuttu. Yeniden başlatın ya da kapatın |
| ESKİ | Oturum iki saniye içinde yanıt vermedi; satırlar son iyi okumadan. Sonraki yenilemeyi bekleyin |
| TERM | KOVAN burada bildiği bir ajan tanımadı |

Masa, `kovan language` ile seçtiğiniz dilde açılır. Tek bir açılış için `KOVAN_LANGUAGE=tr kovan desk` yazın ([README](../../README.md#language--dil)).

## Ajan ne soruyor?

Sizi bekleyen bir ajanı seçtiğinizde sorusu listenin altındaki iki satırda görünür: çalıştırmak istediği komut ya da yanıtını beklediği cümle. Böylece terminalini açmadan bakmaya değer mi, bilirsiniz. Sağda görünenden başka bir ajanı seçtiyseniz altındaki satır tuşların nereye götürdüğünü yazar: `↵ tasarım  F10 api-test`.

Bu, okumak için kısaltılmış hâlidir; `…` eksik kalan yeri gösterir. Kararı ajanın kendi terminalinde verin, sorunun tamamı orada durur. `Bir şey soruyor. Terminaline bakın`, KOVAN'ın sözleri okuyamadığı anlamına gelir. Bu satırlar için pencere en az 21 satır olmalıdır. Başka bir bilgisayarda oradaki KOVAN'ın [`kovan question`](cli.md) komutunu bilmesi gerekir; sözleri on saniyede bir yeniden okunur.

Duvara asılabilecek salt okunur izleme ekranı (`--monitor`) yalnızca ajanın bir şey sorduğunu yazar, sözlerini göstermez.

## Grup dosyası

Grup dosyası hiçbir şeyi yeniden adlandırmadan veya taşımadan rayı adlı ekiplere böler. Her grup bir `[[group]]` tablosudur: `name` (zorunlu, raydaki başlık), `session` (zorunlu, tmux oturum adı), `windows` (isteğe bağlı, pencere adları, gösterim sırasıyla). Ad boş olamaz ve dosyada bir kez geçer; başka anahtar kabul edilmez. Hatalı bir dosyayla masa açılmaz.

```toml
[[group]]
name = "Tasarım"
session = "studio"
windows = ["design", "api"]

[[group]]
name = "Diğer"
session = "studio"
```

Gruplar dosyadaki sırayla uygulanır ve her panel uyduğu ilk grupta bir kez görünür. `windows` yazılmayan grup, o oturumda önceki grupların almadığı bütün panelleri alır. Değişiklikten sonra masayı kapatıp yeniden açın.
