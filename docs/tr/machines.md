[KOVAN](../../README.md) / [Türkçe](README.md)

# Makineler (SSH)

Makine masası yerel ve SSH uç noktalarını tek bir listede izler. Her `[[machine]]` girdisi varsayılan olarak yalnız izler; `input = true` yalnız yazmak istediğiniz kişisel bir uç nokta içindir. Yönetilen uçlara bununla da yazılmaz; sahiplerinin ayrıca izin vermesi gerekir. İngilizce asıl sayfa: [Live machine desk](../machines.md).

## Yerelde deneme

tmux dışında, sıradan bir terminalde deneyin. `desk-a` ve `desk-b` adlarını başka bir sunucu kullanmıyor olmalı.

```sh
kovan -L desk-a start --detach studio
kovan -L desk-b start --detach studio
```

`machines.toml` (özel bir klasörde):

```toml
[[machine]]
name = "east"
server = "desk-a"
input = true

[[machine]]
name = "west"
server = "desk-b"
```

```sh
kovan machines machines.toml
kovan machines machines.toml --json
kovan desk --machines machines.toml
```

- `kovan machines machines.toml`: canlı envanter
- `kovan desk --machines machines.toml`: en az 60 sütun

**F9** soldaki listeye geçer, **/** arar, **Enter** seçileni açar, **F10** terminale döner, listede **q** kapatır. Arama yalnız açık duran makinelerde yapılır; **a** hepsini açar.

Bir makineye tıklamak ya da **1–9** ile ona atlamak yalnız listedeki seçimi değiştirir: **sağdaki terminal öncekine bağlı kalır, yazdıklarınız oraya gider.** Başka bir panele yazmak için onu **Enter** ile açın.

Bu dosyadaki bir değişiklik, masayı kapatıp yeniden açınca geçerli olur.

Uzak grup başlığındaki UTC saati, masanın son listeyi ne zaman aldığını gösterir. Ekran yenilenirken bağlantı kesilmeden önce alınan bir yanıt görüntülenebilir. Bu nedenle masa kesintiyi algılayana kadar saat ilerleyebilir. Kontrol başarısız olursa panellerin yerinde **Bağlantı yok** yazar.

Yazılabilir SSH görünümü kapandığında veya etkin makine çevrimdışı olduğunda rayda **Tuşlar doğrulanmadı** uyarısı görünür. Kesinti sırasında bastığınız tuşlar geç ulaşabilir veya kaybolabilir. Yeniden yazmadan önce uzak paneli kontrol edin. Listenin yenilenmesi tek başına teslimatı doğrulamaz.

## Rayda işaretler

- **Ana** (`Host`) yerel, **Harici** (`External`) SSH ile ulaşılan makinedir.
- **SO** (`RO`) yalnız izlenen (`input = true` olmayan) makineyi gösterir; o makinenin her panel satırı durum kelimesinden sonra **%** taşır, böylece yalnız izleyebildiğiniz bir satır yazabileceğiniz bir satırla karışmaz.
- Ulaşılamayan bir makine listede kalır ve "Bağlantı yok · son görülme …" gösterir (İngilizce arayüzde "No connection · last seen …"). Üç nokta okumanın sürdüğünü, **YOK** (`OFF`) başarısız olduğunu gösterir. Bağlantı koptuğunda masa tuşları kendiliğinden başka bir makineye yönlendirmez; ulaşılabilen bir satırı siz seçersiniz.

## iTerm2 (macOS)

`python3 examples/iterm2-desk.py machines.toml` masayı ayrı bir iTerm2 sekmesinde açar. iTerm2'nin Python API'si açık, `iterm2` paketi kurulu ve pencere en az 60 sütun olmalıdır; ayrıntılar İngilizce sayfadaki "Open the rail in iTerm2" bölümündedir.

## Akış bildirimleri

`kovan flow PROJE mail AD` komutu, ayarı değiştirmeden bildirimlerin sessize alındığı UTC saatlerini `quiet_window` alanında gösterir. Örneğin `[22, 7]` gece 22.00’den ertesi sabah 07.00’ye kadar geçerlidir. Aralık ayarlanmadığında veya `quiet AD 0 0` ile temizlendiğinde değer `null` olur. `quiet` ise bildirimlerin şu anda sessizde olup olmadığını gösterir.

## SSH makinesi

Uzak makineye aynı KOVAN sürümünü kurun; `ssh MAKİNE kovan --version` orada `kovan`'ı bulmalı ve çalışma alanı açık olmalı. Bulamıyorsa makinenin kaydına tam yolunu yazın: `program = "/opt/tools/bin/kovan"`. Parolasız (etkileşimsiz) giriş yapan güvenilir bir SSH takma adı kullanın:

```toml
[[machine]]
name = "build"
ssh = "build-box"
server = "kovan"
```

Sunucu adı verilmezse `kovan` kullanılır; sunucu kendine ait bir soketteyse `server` yerine `socket = "/mutlak/yol"` yazılır. `ssh` ile birlikte bu, o bilgisayardaki yoldur ve yalnız harf, rakam ve `/ . _ -` içerebilir. SSH komutları toplu kipte çalışır; rayda parola sorulmaz. Dosyada 1–16 makine olabilir; adları ve yolları birbirinden farklıdır. Bir ad en çok 48 ASCII harf, rakam, `_` ve `-` içerir ve `-` ile başlamaz; Türkçe harf kabul edilmez.

### Önce Ethernet, sonra Wi-Fi ve Tailscale

`ssh = "Mac-ts"` biçiminde tek bir takma ad kullanabilir veya **aynı makineye
ve aynı sunucuya** ulaşan güvenilir SSH yollarını öncelik sırasıyla yazabilirsiniz.

```toml
[[machine]]
name = "Mac"
ssh = ["Mac-ethernet", "Mac-wifi", "Mac-ts"]
```

Aynı bilgisayara giden bütün takma adlara SSH ayarınızda aynı `HostKeyAlias` değerini verin:

```
Host Mac-ethernet Mac-wifi Mac-ts
  HostKeyAlias my-mac
```

SSH böylece her yolda sunucu anahtarını `my-mac` için bildiği anahtarla karşılaştırır
ve başka bir bilgisayara çıkan takma adı reddeder. Bunun için SSH'nin sunucu anahtarı
denetimi açık olmalı: `StrictHostKeyChecking no` ile öbür bilgisayarı da kabul eder.
Etkileşimli bağlantı ve görev devri hedef bölmeyi ayrıca denetler. Flow'un bunu fark
etmesinin başka yolu yoktur.
SSH anahtarı yeni adla sakladığı için değişiklikten sonra bir kez elle bağlanın.

KOVAN verdiğiniz sırayı izler. Boş liste, boş takma ad ve yinelenen yol
kabul edilmez. Masa, bağlantının kurulmasını son yolda dört, diğerlerinde iki saniye bekler.
Son başarılı yolu bellekte tutar. Daha öncelikli yolları en fazla
60 saniyede bir yeniden dener. Yeni bir süreç ilk takma addan başlar.

`kovan machines DOSYA` çıktısında örneğin `Mac · online via Mac-wifi` görünür.
`kovan machines DOSYA --json` çıktısında her makinenin `mode` alanı, `input = true` ise `interactive`, aksi hâlde `monitor` değerini alır. Bu izin, bağlantı durumundan bağımsızdır. Sonucun eksiksiz olup olmadığını `complete` alanı ve her makinenin `online` değeri söyler; eksikse komut sıfırdan farklı bir kodla çıkar.
Yan panelde de seçilen yol gösterilir. JSON çıktısındaki `route` alanı yerel
veya çevrimdışı makinelerde `null` olur. Çevrimdışı makine için denenen
yollar ve her denemenin kısa hata açıklaması listelenir.

KOVAN yalnızca SSH 255 koduyla sonlandığında, standart çıktı boşken ve
bağlantı ya da ad çözümleme hatası kesin olarak tanındığında sıradaki yola
geçer. Kimlik doğrulama reddinde, belirsiz kopmalarda ve uzak komut hatalarında
durur. Birden çok yol varsa Flow, görev devri ve etkileşimli bağlantı önce
veri göndermeden `true` komutuyla bağlantıyı sınar. Asıl istek seçilen yola
bir kez gönderilir. Ardından bağlantı koparsa işlem yapmadan önce görev geçmişini inceleyin (`kovan history ID`).

### Masanın açık tuttuğu tek bağlantı

SSH girişi, masanın sorduğu şeyden çok daha uzun sürer. Bu yüzden masa her makineye ilk okumasının ardından tek bir SSH bağlantısı açar;
okumalar ve açtığınız terminaller bu bağlantıdan geçer. Bağlantı yoksa ya da iki saniye içinde yanıt vermezse okuma, eskisi gibi kendi
girişiyle yapılır. Sona eren bir terminali yeniden siz açarsınız. `kovan machines`, `flow` ve `transfer` bu bağlantıyı kullanmaz.

Bağlantı, masa hangi yoldan kapanırsa kapansın onunla birlikte biter; bilgisayar uykudan uyanınca da biter. Mac'te tek bir istisna
vardır: Bir terminal açıkken masa ile yanındaki küçük program (`kovan internal-machines keep`) aynı anda zorla sonlandırılırsa bağlantı, o
terminal kapanana kadar sürer. On dakikada bir yerini yeni bir
giriş alır; yani kaldırdığınız bir anahtar okumaları en geç on dakikada durdurur. Açık bir terminal, siz onu ya da masayı kapatana kadar
sürer. **Bir bilgisayarın erişimini hemen kesmek için karşı taraftaki SSH oturumlarını da sonlandırın.** Hat sessizce koparsa o makinenin
bütün terminalleri birkaç saniye birlikte donar, sonra kapanır.

Bağlantının soketi yalnızca sizin hesabınızın girebildiği bir klasördedir (`$XDG_RUNTIME_DIR/kovan-ssh`, Mac'te kendi geçici klasörünüz).
Hesabınızdaki her program, SSH anahtarlarınızı kullanabildiği gibi, açık olduğu sürece bu bağlantıyı da kullanabilir. KOVAN onun üzerinden
port, ajan ya da ekran yönlendirmesi istemez.

Masa şu durumlarda bağlantı tutmaz. Her yeni girişten önce yeniden bakar; SSH ayarlarınızdaki bir değişiklik en geç on dakikada geçerli olur:

- makinenin girdisinde `keep = false` varsa,
- o makine için SSH ayarlarınızda kendi `ControlMaster` ya da `ControlPath` değeriniz varsa,
- soket için bir klasör yoksa: Linux'ta `XDG_RUNTIME_DIR` tanımlı değilse (cron işinde ya da `su` ardından olduğu gibi), yolu bir
  soket için çok uzunsa ya da içinde boşluk varsa. Bunu `kovan doctor` söyler; o zaman her okuma kendi girişini yapar,
- anahtar dokunma istiyorsa (`sk-…`), akıllı kart kullanılıyorsa, SSH ayarlarınız o makine için ayrı bir ajan adı veriyorsa
  (`IdentityAgent`; 1Password ya da Secretive gibi) ya da anahtar dosyasının yanında `.pub` eşi yoksa. Bunlarda `keep = true`
  izin verir. **O zaman tek dokunuş, masa açık kaldığı sürece ona o bilgisayara giriş izni verir ve bir daha sorulmaz.** Alışılmış ajanın (`SSH_AUTH_SOCK`) anahtarın her kullanımında size sorup
  sormadığını KOVAN göremez; öyleyse `keep = false` yazın.

### Öteki bilgisayarda bir kabuk

Bir makinenin kaydındaki `start = true`, KOVAN Desktop gibi bir pencerenin orada, önünüzdeki ajanın yanında bir kabuk açmasına izin verir:

```toml
[[machine]]
name = "lab"
ssh = "lab"
input = true
start = true
```

Kabuk aynı tmux sunucusunda, o ajanın klasöründe açılır. Klasör artık yoksa ev klasöründe açılır ve bunu söyler. Tuşa bir kez basınca, bağlantı arada kopsa bile, aynı anda hiçbir zaman iki kabuk olmaz. Pencere ya da bağlantı gidince kabuk kalır; `exit` ile bitirin.

- **Bu bir duvar değildir.** Anahtar sizi kendi yanlışınızdan korur. Oraya SSH ile girebilen herkes, KOVAN olmadan da orada her şeyi başlatabilir. `authorized_keys` içinde belirli komutlara bağlanmış bir anahtar, `machine-begin` komutunu ancak sahibi izin verirse geçirir.
- `input = true` ister ve `operator = true` ile birlikte yazılamaz: izin dosyası oturumları adıyla sayar, yeni oturum ise hiçbirinde yoktur. Yönetilen bir sunucu bunu reddeder.
- İki bilgisayarda da bunu bilen bir KOVAN gerekir. **Buradaki** eskiyse yalnız bu anahtarı değil, dosyanın tamamını reddeder.
