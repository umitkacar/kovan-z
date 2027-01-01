[KOVAN](../../README.tr.md) / [İlk oturum](getting-started.md) · [English](../install.md)

**Intel ya da AMD işlemcili bilgisayarda Ubuntu 24.04 mü, Apple Silicon işlemcili bir Mac mi kullanıyorsunuz?** [Tek komut](#tek-komutla-kurun) hazır ve imzalı programı kurar. Hiçbir şey derlenmez.

**Terminale alışık değil misiniz?** [Sıfırdan kurulum](from-zero.md) sizi satır satır götürür. Bu sayfa bütün yolları ve ayrıntıları anlatır.

# KOVAN'ı kurun

tmux dışında, sıradan bir terminal kullanın. Tanıtımı denemek için bir model hesabı gerekmez.

| Elinizdeki | Nasıl kurulur | Gerekenler |
| --- | --- | --- |
| x86-64 bilgisayarda Ubuntu 24.04 ya da Apple Silicon işlemcili Mac | [Tek komut](#tek-komutla-kurun) | `curl` ve `ssh-keygen`; derleme aracı ve yönetici yetkisi gerekmez |
| Ubuntu ya da macOS'ta kaynak kopyası | `bash Install.command` | Rust ve derleme araçları |
| macOS'ta kaynak kopyası, [iTerm2 önizlemesiyle](iterm2.md#tek-komutla-kurun) | `KOVAN_ITERM2=1 bash Install.command` | Ayrıca bir iTerm2 AutoLaunch kaydı ve Python bağımlılıkları kurar |
| Uygun bir hazır arşiv | Açın ve `bash Install.command` çalıştırın | Arşivin derlendiği sistemdeki çalışma kitaplıkları |
| Yerel bir Ubuntu paketi | `.deb` dosyasını APT ile kurun | Hedef bilgisayarda yönetici yetkisi |

[GitHub Releases](https://github.com/umitkacar/kovan-z/releases) sayfasında x86-64 bilgisayarda Ubuntu 24.04 ve Apple Silicon işlemcili Mac için hazır dosyalar vardır. Ötekiler için kaynaktan derlenir.

[Hazır paketlerin durumu (İngilizce)](../distribution.md) · [Sağlık denetimi](cli.md#kurulum-denetimi)

## Tek komutla kurun

Intel ya da AMD işlemcili bilgisayarda Ubuntu 24.04 ve Apple Silicon işlemcili Mac için (macOS 26'da denendi). Mac'te gereken her şey vardır. Ubuntu'da eksik olabilecek iki aracı `sudo apt install curl openssh-client` getirir. Sonra:

```sh
curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh
```

[0.9.0-alpha.25](https://github.com/umitkacar/kovan-z/releases/tag/v0.9.0-alpha.25) sürümünün hazır programını yalnızca sizin hesabınız için, `~/.local` altına kurar ve parola istemez. Betik depodan indirilip çalıştırıldığı için isterseniz önce [kendisini](../../install.sh) okuyun.

1. Bilgisayara bakar. Hazır program yoksa ya da bir araç eksikse bunu söyler.
2. O sürümün kurulum betiğini indirir ve kendi içinde yazan özetle karşılaştırır.
3. O betik, dosya listesinin [imzasını](#i̇mzayı-denetleyin) ve arşivin SHA-256 değerini denetler.
4. KOVAN'ı kendi tmux'uyla ancak bundan sonra kurar ve sürümünü okumak için yeni programı bir kez başlatır.

Denetimlerden biri tutmazsa hiçbir şey kurulmaz; nedenini ileti söyler. **Sonunda `Verified installation:` ve programın yolu yazar.** Bu satır yoksa o kopyayı kullanmayın, komutu yeniden çalıştırın. İlk `curl` betiğin kendisini indiremezse bunu yalnızca `curl` söyler.

**İmza neyi gösterir, neyi göstermez?** Paketin sahibinden geldiğini ve bozulmadığını gösterir. `install.sh` dosyasının kendisinin sahibinden geldiği ise GitHub'a ve satırdaki adrese dayanır. Bundan fazlasını isterseniz paketi elle indirin ve [İmzayı denetleyin](#i̇mzayı-denetleyin) bölümünü izleyin.

Betik onun altına nasıl devam edeceğinizi yazar:

- **KOVAN'ı hemen açın.** Son satır eksiksiz bir komuttur, örneğin `"/home/siz/.local/bin/kovan" home`. Olduğu gibi kopyalayıp tmux dışındaki bir terminale yapıştırın; hemen çalışır. Açılan ekranda büyük harfle <kbd>N</kbd> tuşuna basın ve bilgisayarınızda varsa Claude Code ya da Codex'i seçin. KOVAN kendiliğinden ajan başlatmaz.
- **`kovan` sözü.** Bu terminal onu henüz tanımıyorsa betik bir `export PATH=…` satırı yazar. Hiçbir kabuk dosyasını değiştirmez. Her yeni terminalde geçerli olması için o satırı `~/.zshrc` (macOS) ya da `~/.bashrc` (Ubuntu) dosyasına kendiniz ekleyin.

Sonra deneyin:

```sh
kovan doctor
kovan demo
```

**`~/.local` içindeki başka bir KOVAN olduğu gibi kalır;** operatör izinleri ve açık oturumları da. Yenisi onun yanına, `~/.local/kovan-0.9.0-alpha.25` klasörüne kurulur. Nasıl geçeceğinizi [Eski bir sürümden güncelleyin](#eski-bir-sürümden-güncelleyin) anlatır. Klasörü kendiniz seçmek için komutu `| sh` yerine `| KOVAN_PREFIX="$HOME/.local/kovan-09" sh` ile bitirin.

**Bu komutu eskiden de kullandınız mı?** Eskiden KOVAN'ı kaynağından derlerdi. O yol [`--from-source`](#kaynaktan-tek-satırla-derleyin) ile duruyor. Betik birinden ötekine kendiliğinden geçmez.

## Bilgisayarı hazırlayın (bir kez)

Yalnızca kaynaktan derlemek için gerekir: bilgisayarınız için hazır program yoksa ya da kendiniz derlemek istiyorsanız.

**macOS** (Apple Silicon). `brew` yoksa önce [Homebrew](https://brew.sh)'u kurun; parolanızı sorar. Uyumlu bir Rust zaten kuruluysa `rust`'ı atlayın.

```sh
xcode-select --install
brew install rust pkgconf bison libevent
```

- `xcode-select --install`: komut satırı araçları için bir pencere açılır; kuruluysa atlayın

Bu paketler zaten kuruluysa `brew install` onları ve onlara bağlı her şeyi de günceller. Bunu istemiyorsanız ikinci satırı atlayın: kurulum betiği eksik olan aracın adını söyler, yalnız onu eklersiniz.

**Ubuntu 24.04.** Rust 1.89 ya da yenisi, Cargo ile birlikte gerekir. Ubuntu'nun kendi Rust'ı daha eskidir; güncelini [rustup](https://rustup.rs/) verir.

```sh
sudo apt update && sudo apt install git curl build-essential pkg-config bison libevent-dev libncurses-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

Sorduğunda Enter'a basın.

## Kaynaktan tek satırla derleyin

Aynı betiğe `--from-source` derseniz 0.9.0-alpha.25 sürümünün kaynağını [500799ac kaydından](https://github.com/umitkacar/kovan-z/commit/500799acb8e4a24cd98a390c88dded6187857fa6) indirir, arşivin SHA-256 değerini denetler, KOVAN ile tmux'u derler ve `~/.local` altına kurar. Yukarıdaki derleme araçları gerekir. Kabuk ayarlarınızı değiştirmez ve ilgisiz bir kurulumun üstüne yazmaz.

```sh
curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh -s -- --from-source
```

Betik `Cannot fetch` ve ardından `Nothing was installed` yazarsa KOVAN kaynağı veya tmux arşivi indirilememiştir. Daha sonra ana daldaki güncel `install.sh` ile yeniden deneyin. İlk `curl` komutu betiğin kendisini indiremezse bu ileti görünmez. Yeni kopyayı kullanmadan önce `Verified installation:` satırını ve programın yolunu kontrol edin.

Betik indirmeden önce araçları denetler, eksik olanın adını söyler. Kurduktan sonra programı `doctor --smoke` ile dener. Son satırı `Verified installation:` ve `kovan`'ın yoludur (kuruldu ve doğrulandı demektir). Yeni bir hesapta bu yol `~/.local/bin/kovan` olur. Varsayılan yerde `kovan` ya da onun tmux'u zaten duruyorsa betik `~/.local/kovan-REVISION/bin/kovan` yolunu seçer; eski komutunuz, operatör izinleriniz ve kabuk ayarlarınız olduğu gibi kalır. Klasörü kendiniz seçmek için komutu `| KOVAN_PREFIX="$HOME/.local/kovan-09" sh -s -- --from-source` ile bitirin. Sağlama değeri tutmazsa ya da açıkça verdiğiniz klasörde çakışan dosyalar varsa betik durur.

Sonra bu terminale `kovan`'ın yerini söyleyin ve deneyin. Son satırdaki yol başkaysa `$HOME/.local/bin` yerine o yolun klasörünü yazın; yoksa eski sürüm açılır:

```sh
export PATH="$HOME/.local/bin:$PATH"
kovan doctor
kovan demo
```

Her yeni terminalde geçerli olsun istiyorsanız aynı `export` satırını `~/.zshrc` (macOS) ya da `~/.bashrc` (Ubuntu) dosyasına ekleyin.

## Kaynak kopyasından kurun

Kaynağı daha önce indirdiyseniz onun klasöründe `bash Install.command` satırından başlayın. İlk kez indiriyorsanız temiz bir klasörde:

```sh
git clone --depth 1 https://github.com/umitkacar/kovan-z.git
cd kovan-z
bash Install.command
"$HOME/.local/bin/kovan" demo
```

[Kurulum betiği](../../Install.command) paketteki tmux kaynağını denetler, kilitli Rust bağımlılıklarını indirir, ikisini birlikte derler ve `~/.local` altına kurar. Cargo ya da rustc bulunamazsa betik `$CARGO_HOME/bin` klasörüne (varsayılanı `~/.cargo/bin`) de bakar; bu yalnız kurulum süresince geçerlidir. macOS'ta kaynaktan derleme Homebrew'un durağan libevent arşivini kullanır; hazır paket çalışırken sistemin kitaplıklarını kullanır. Rust bağımlılıkları daha önce indirildiyse internetsiz kurmak için: `CARGO_NET_OFFLINE=true bash Install.command`. Hiçbir kabuk dosyası değiştirilmez.

Başka bir sürümü bozmadan kurmak için yeni bir mutlak klasör verin, örneğin `bash Install.command "$HOME/.local/kovan-09"`. 0.9.0-alpha.26 kurulum betiği yarıda kalmış bir kopyalamayı sürdürebilir: aynı komutu yeniden çalıştırın. Hedefteki bir dosyanın bütün baytları oraya ait dosyanın başıyla aynıysa betik onu tamamlar; farklı her dosyayı, boş olanı da, geri çevirir. Hangi kopyayı çalıştırdığınızı `"$HOME/.local/kovan-09/bin/kovan" --version` gösterir.

## İmzayı denetleyin

Bir sürümün dosyalarının listesi `SHA256SUMS`, sahibinin bu listeye attığı imza `SHA256SUMS.sig` dosyasındadır. İkisi birlikte, dosyaların sahibinin yayımladıkları olduğunu gösterir. Anahtarı indirdiğiniz yerden değil, bu depodan alın. `ssh-keygen` macOS'ta hazır gelir; Ubuntu'da `openssh-client` paketiyle gelir.

<!-- release-key -->
Anahtarın parmak izi `SHA256:Dbc3BOto8JBui3lET8jj9AwXvwK+PLCUwjLO1ZLzh+o`. İndirdiğiniz dosyaların bulunduğu klasörde:

```sh
printf '%s\n' 'kovan-release namespaces="kovan-release" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHnFabB+ffgSQRfL9tstxwWZcJf+cxfQBt/PCAbAYR34' > kovan-signers
ssh-keygen -Y verify -f kovan-signers -I kovan-release -n kovan-release -s SHA256SUMS.sig < SHA256SUMS &&
  shasum -a 256 --ignore-missing -c SHA256SUMS
```

Beklenen: `Good "kovan-release" signature` ve indirdiğiniz her dosyanın arkasında `OK`. Başka bir şey görürseniz kurmayın. Listede kendi satırı olmayan dosya sürümün parçası değildir. Dosya adlarındaki sürüme de bakın: eski bir sürümün imzası da geçerlidir.
<!-- /release-key -->

Bir sürümün `install.sh` dosyası kurmadan önce aynı denetimi yapar. Kendine kefil olamaz; bu depodan almadıysanız önce onu burada denetleyin. [Tek komut](#tek-komutla-kurun) o betiğin özetini kendi içinde taşır ve sizin yerinize karşılaştırır. `--from-source` ile betik sabitlenmiş bir kaynağı derler ve imzayı kullanmaz.

## Hazır bir arşivi kurun

İşletim sistemi, işlemci ve çalışma kitaplıkları uymalı. Mac paketi Apple Silicon içindir. Yalnız macOS 26'da denendi; daha eski sürümlerde çalıştığı kanıtlanmadı. Arşivi ve ona ait SHA-256 dosyasını birlikte tutun; sağlama değerini güvendiğiniz bir kaynakla karşılaştırın. Sağlama değeri bozulmayı yakalar, yayımlayanı doğrulamaz.

```sh
name="kovan-0.9.0-alpha.26-$(uname -s)-$(uname -m)"
shasum -a 256 -c "$name.tar.gz.sha256" &&
  tar -xzf "$name.tar.gz" &&
  bash "$name/Install.command"
```

`~/.local` içinde başka bir KOVAN varsa olduğu gibi kalır, açık oturumları da sürer. Yenisi `~/.local/kovan-SÜRÜM` klasörüne kurulur; kurulumun son satırı onu adıyla söyler.

**Mac'te, tarayıcıyla indirdiyseniz,** macOS `tmux` ve `kovan` açılsın mı diye her biri için bir kez sorabilir. **Aç**'ı seçin. Kurulum bu yanıtı bekler. `curl` ile indirilen dosyada böyle bir işaret yoktur ve bir şey sorulmaz.

Linux'ta `sha256sum -c` de olur. Arşivin kurulum betiği kurmadan önce platformu ve dosyaların sağlama değerlerini denetler. Derleyici, Rust, Cargo ya da ağ gerekmez. Programlar sistemin kitaplıklarına dinamik olarak bağlanır. macOS'ta Apple Silicon arşivini kullanın. Ubuntu'da arşivin derlendiği sisteme uyan çalışma paketlerini kurun ya da bağımlılıkları kendiliğinden çözen Debian paketini kullanın. Kurmadan çalıştırmak için açılan klasörü bir arada tutun ve `"$name/release/kovan" demo` kullanın.

## Yerel bir Ubuntu paketini kurun

Intel ya da AMD işlemcili bilgisayarda Ubuntu 24.04 içindir. KOVAN terminalde çalışır; bu yüzden paket, uygulama menüsüne simge eklemez. Ayrı pencereli [Kovan-Z Masaüstü](../../README.tr.md) deneme aşamasındadır, henüz indirilemez.

**1. İndirin.** <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>T</kbd> ile bir terminal açın. `dpkg --print-architecture` komutu `amd64` yanıtını vermelidir. Aşağıdaki satırlar bir klasör açar ve içine dört dosya indirir: paket, paketin sağlama toplamı, sürümdeki bütün dosyaların listesi ve bu listenin imzası.

```sh
mkdir -p ~/kovan-download && cd ~/kovan-download
release=https://github.com/umitkacar/kovan-z/releases/download/v0.9.0-alpha.26
wget "$release/kovan_0.9.0-alpha.26-1_amd64.deb" \
  "$release/kovan_0.9.0-alpha.26-1_amd64.deb.sha256" \
  "$release/SHA256SUMS" "$release/SHA256SUMS.sig"
```

Tarayıcıyla indirmek isterseniz dört dosya [alpha.26](https://github.com/umitkacar/kovan-z/releases/tag/v0.9.0-alpha.26) sayfasında, **Assets** başlığının altındadır. Hepsini boş bir klasöre kaydedin ve o klasörde bir terminal açın.

**2. Denetleyin.** Aynı terminalde [İmzayı denetleyin](#i̇mzayı-denetleyin) bölümündeki satırları çalıştırın. Yalnızca `Good "kovan-release" signature` yazısını ve paketin yanında `OK` gördüyseniz devam edin.

**3. Kurun.** `sudo` bilgisayarınızın parolasını sorar; siz yazarken ekranda bir şey görünmez.

```sh
file=kovan_0.9.0-alpha.26-1_amd64.deb
sha256sum -c "$file.sha256" &&
  sudo apt install "./$file"
```

APT’nin bitmesini bekleyin. `N: Download is performed unsandboxed` notu, APT’nin yerel dosyayı yönetici olarak okuduğunu belirtir. Yalnızca kurulum başarılıysa devam edin. Parola istemi kapandıktan sonra şu komutu ayrı çalıştırın.

```sh
/usr/bin/kovan --version
```

Sürüm satırı `kovan 0.9.0-alpha.26` ile başlamalıdır.

**4. Açın.** Bunun için hesap da ajan da gerekmez.

```sh
mkdir -p ~/projem && cd ~/projem
/usr/bin/kovan start
```

Solda bir liste, sağda bildiğiniz terminal açılır. Listedeki `bash` satırı bu terminaldir; içinde henüz ajan çalışmıyor. En alttaki satır en önemli tuşları gösterir.

- **Çalışır durumda bırakın:** <kbd>Ctrl</kbd> + <kbd>b</kbd> tuşlarına basın, bırakın, sonra <kbd>d</kbd> tuşuna basın.
- **Geri dönün:** aynı klasörde yeniden `/usr/bin/kovan start` yazın.
- **İlk ajanınız:** KOVAN kendi içinde ajan getirmez. [Sıfırdan kurulumun 5. adımı](from-zero.md#5-i̇lk-ajanınız) buradan sürer.
- **Yalnızca bakmak için:** `/usr/bin/kovan demo` internet istemeden üç terminalli bir örnek açar.

APT `/usr/bin/kovan`, `/usr/lib/kovan/tmux` ve `/usr/share/doc/kovan` altındaki notları yönetir. PATH'te daha önce gelen bir kullanıcı kurulumu öne geçebilir; `command -v kovan` ile bakın. Paket sistemin `tmux` komutuna dokunmaz.

## Eski bir sürümden güncelleyin

Önce hangi sürümü kullandığınıza bakın: `kovan --version`.

| Sizdeki | Yolu |
| --- | --- |
| `~/.local` gibi kendi klasörünüzde 0.9.0-alpha.24 ya da daha yenisi | [`kovan update`](#kovan-update-ile) |
| `~/.local` içinde daha eskisi | Bir kez [elle](#elle) |
| Size ait başka bir klasörde daha eskisi | [Onun yanına](#elinizdekinin-yanına) |
| Ubuntu paketi | [Yeni `.deb` dosyasını](#yerel-bir-ubuntu-paketini-kurun) üstüne kurun |

### kovan update ile

Bu komut 0.9.0-alpha.24 ile geldi. Linux'ta ve Apple Silicon işlemcili bir Mac'te, deneme için hazırlanmış sürümlerle denendi. Linux'ta, daha düşük numaralı bir deneme kopyası yayımlanmış bir sürümü de herkese açık adresinden indirip ona geçti; o sırada içindeki işler sürdü. Yayımlanmış bir sürümden sonrakine bu yolla henüz kimse geçmedi. Sizde çalışmazsa KOVAN'ınızı olduğu gibi bırakın ve yeni sürümü [onun yanına](#elinizdekinin-yanına) kurun.

1. Bir terminalde yazın:

   ```sh
   kovan update
   ```

   En yeni sürümün hangisi olduğunu sorar, onu indirir ve imzasını KOVAN'ınızın içindeki anahtarla denetler. Sonra yeni programı ayrı bir klasörde dener. Siz evet diyene kadar KOVAN'ınız olduğu gibi kalır.

2. Gösterdiklerini okuyup yanıt verin. KOVAN'ı Türkçe kullanıyorsanız yazılar Türkçe olur, siz de `e` ya da `h` yazarsınız. Örneğin:

   ```text
   En yeni sürüm soruluyor …
   KOVAN 0.9.0-alpha.25 indiriliyor ve denetleniyor …

   KOVAN 0.9.0-alpha.24 → 0.9.0-alpha.25
   /home/siz/.local/bin/kovan
   Çalışanlar sürer: sunucular, ajanlar ve açık pencereler kalır.
   Yeni sürüme geçilsin mi? e/h:
   ```

   Bir operatör masasına `machine-operator.toml` ya da `operator.toml` ile izin verdiyseniz ya da onu `activity.toml` ile kısıtladıysanız her dosya, ne söylediğiyle birlikte orada yazar. Yeni sürüm için de geçerli olur. Biri doğru değilse `h` yazın, açık masayı kapatın, dosyayı değiştirin ve yeniden başlayın.

3. Evet dediğinizde iki program tek adımda yer değiştirir. Hiçbir şeyi kapatmanız gerekmez: sunucular, ajanlar, kabuklar ve açık pencereler çalışmayı sürdürür. Kenar çubuklarını yenileyen satırı, `kovan open --all`, ekranda yazdığı gibi kopyalayın: `kovan` sözü başka bir kopyayı açıyorsa orada programın tam yolu yazar. İçine yazabildiğiniz açık bir masayı yeniden başlatmak için **F9** ile listeye geçin, **q** tuşuna basın ve masayı yeniden açın. Yalnızca bakılan bir masayı **q** tek başına kapatır.

**Önceki sürüme dönmek.** Aşağıdaki komut KOVAN'ınızı **hemen, soru sormadan** değiştirir ve internet istemez. `kovan update` bu komutu sonunda yazar. Onu yazdığı gibi kopyalayın: `kovan` sözü başka bir kopyayı açacaksa ya da bulunamıyorsa komutta programın tam yolu yer alır.

```sh
kovan update --back
```

Ardından kenar çubuklarını yeniden yenileyin. İkinci kez yazmak bir şey değiştirmez; yeniden ileri gitmek için `kovan update` yazın, komutta tam yol vardıysa yine o yolla.

Önceki sürüm aynı kurulumun `lib/kovan/` klasöründe, kendi numarasını taşıyan klasörde durur; `~/.local` için bu `~/.local/lib/kovan/` olur. O klasöre ve yanındaki `tmux-…`, `versions` ve `turns` dosyalarına dokunmayın: KOVAN'a gerekir.

`kovan update` durursa nedenini yazar. [İletiler ne anlama gelir?](troubleshooting.md#derleme-ve-kurulum-sorunları)

### Elinizdekinin yanına

Bu yol her kuruluma uyar ve onda hiçbir şey değiştirmez. [Tek komutu](#tek-komutla-kurun) çalıştırın. `~/.local` içinde zaten bir KOVAN varsa yeni sürüm kendi klasörüne kurulur. Onu `Verified installation:` arkasındaki tam yolla başlatın, örneğin `"/home/siz/.local/kovan-SÜRÜM/bin/kovan" home`. `kovan` sözü eskisini açmayı sürdürebilir.

### Elle

**Yalnızca bir durum için:** kurulum betiğinin `~/.local` içine koyduğu, 0.9.0-alpha.24'ten eski bir sürüm. Tarif iki dosyayı taşır: `bin/kovan` ve `lib/kovan/tmux`. `kovan update` ile değişmiş bir KOVAN daha çok dosyadan oluşur; başka bir klasörde de yollar tutmaz. O zaman [elinizdekinin yanına](#elinizdekinin-yanına) kurun.

Tek komut da `Install.command` da kurulu bir programın yerine geçmez. Tek komut yeni sürümü eskisinin yanına kurar ve `kovan` sözü eskisini başlatmayı sürdürür. Yenisine geçmek için eski programı kenara, yenisini onun yerine koyun. Hiçbir şeyi kapatmanız gerekmez: ajanlar, kabuklar ve tmux sunucusu çalışmaya devam eder, `~/.local/state/kovan/` içindeki kayıtlarınız yerinde kalır.

1. [Tek komutu](#tek-komutla-kurun) çalıştırın. `Verified installation:` arkasında yeni programın yolu yazar, burada `~/.local/kovan-0.9.0-alpha.25/bin/kovan`. Başka bir yol yazıyorsa onun `/bin/kovan` olmadan kalan klasörünü buradaki ilk satıra yazın. Hiçbir şey taşınmadan önce iki dosya da kopyalanır; ad yanlışsa ya da disk doluysa eski sürüm olduğu gibi kalır; ikinci kez çalıştırmak bir şey değiştirmez:

   ```sh
   new="$HOME/.local/kovan-0.9.0-alpha.25"
   old="$HOME/.local/kovan-before"
   bin="$HOME/.local/bin" lib="$HOME/.local/lib/kovan"
   "$new/bin/kovan" --version && ! cmp -s "$new/bin/kovan" "$bin/kovan" && mkdir -p "$old/bin" "$old/lib/kovan" &&
     cp "$new/bin/kovan" "$bin/kovan.new" && cp "$new/lib/kovan/tmux" "$lib/tmux.new" &&
     mv "$lib/tmux" "$old/lib/kovan/tmux" && mv "$lib/tmux.new" "$lib/tmux" &&
     mv "$bin/kovan" "$old/bin/kovan" && mv "$bin/kovan.new" "$bin/kovan"
   "$bin/kovan" --version
   ```

   Son satır yeni sürümü göstermelidir. Sonra programın eksiksiz olup olmadığına bakın:

   ```sh
   "$bin/kovan" doctor --json | grep -o '"ready":true'
   ```

   Yanıt `"ready":true` olmalıdır. Sürüm başkaysa ya da bu komut hiçbir şey yazmıyorsa burada durun ve kenar çubuklarını yenilemeyin; nedeni yukarıdaki bir iletide yazıyor olabilir. Yeni sürüm, ilk satırdaki klasörde eksiksiz durur. Onu oradan `"$new/bin/kovan"` ile başlatın, burada `~/.local/kovan-0.9.0-alpha.25/bin/kovan`.

2. KOVAN sunucusundaki kenar çubuklarını yenilemek için `"$bin/kovan" open --all` komutunu çalıştırın. Başka bir sunucu için `"$bin/kovan" -L AD open --all` kullanın. Genişlikler ve odak korunur. Klavye odağı bir kenar çubuğundaysa yazmayı bitirin, çalışma paneline geçin ve komutu yeniden çalıştırın. [Otomatik açmayı kapatmadıysanız](settings.md) eksik kenar çubukları da açılır. İçine yazabildiğiniz açık bir masayı yeniden başlatmak için **F9** ile listeye geçin, **q** tuşuna basın ve masayı yeniden açın.

   Eski program dosyası silindiğinde macOS kenar çubuğunu artık tanıyamıyorsa `open --all` onu olduğu gibi bırakır. O kenar çubuğunu **q** ile kapatıp yeni sürümle `kovan open` komutunu çalıştırın.

3. Geri dönmek için `~/.local/kovan-before/bin/kovan` programını başlatın ya da iki dosyasını aynı yolla geri taşıyın. Bu klasörde tek sürüm durur: en son kenara koyduğunuz. Onu artık istemiyorsanız `~/.local/kovan-before/` klasörünü ve yeni sürümün yanındaki klasörünü silin.

`machine-operator.toml` ve `activity.toml` dosyaları `~/.local/lib/kovan/` içindedir. Yerlerinde kalırlar ve onları yalnız `~/.local` içindeki program okur. Ubuntu paketi kullanıyorsanız bunun yerine yeni `.deb` dosyasını eskisinin üstüne kurun.

### Ubuntu paketi ile kendi kopyanız yan yanaysa

Tek komut, paketin kurulu olup olmadığına bakmaz. Bilgisayarda ikisi de varsa `kovan`, PATH'te önce geleni başlatır; Ubuntu'da bu `~/.local/bin` klasörüdür. O zaman paketi güncellemek sizin gördüğünüz sürümü değiştirmez. Hangileri var, bakın:

```sh
type -a kovan
/usr/bin/kovan --version
```

- `type -a kovan`: ilk satır, başlayan programdır

İkisi de aynı oturumlarla ve aynı kayıtlarla çalışır; oturum açıkken geçiş yapabilirsiniz. Paketi kullanmak için kendi kopyanızı kenara koyun:

```sh
old="$HOME/.local/kovan-aside"
mkdir "$old" && mkdir "$old/bin" "$old/lib" &&
  mv "$HOME/.local/bin/kovan" "$old/bin/kovan" &&
  mv "$HOME/.local/lib/kovan" "$old/lib/kovan" &&
  hash -r && kovan --version
```

- `File exists`: `kovan-aside` daha önceden var ve hiçbir şey taşınmadı. İlk satırda başka bir ad kullanın
- `hash -r`: açık duran terminal hâlâ eski yere bakar

`machine-operator.toml`, `operator.toml` ve `activity.toml` kopyanızla birlikte kenara gider; paket onları okumaz. Kendi kopyanızı kullanmak isterseniz `sudo apt remove kovan` çalıştırın.

## KOVAN'ı kaldırın

KOVAN'ın arka planda çalışan bir servisi yoktur ve kabuk ayarlarınıza dokunmaz. Kaldırmak, oturumlarını kapatıp dosyalarını silmek demektir.

1. **İşinizi bitirin.** Bir oturumu kapatmak içindeki ajanları ve kabukları da kapatır. `kovan start` ve `kovan demo` kendi tmux sunucularını kullanır: `kovan` ve `kovan-demo`. Neyin açık olduğuna bakın:

   ```sh
   core="/home/siz/.local/lib/kovan/tmux"
   "$core" -L kovan list-sessions
   "$core" -L kovan-demo list-sessions
   ```

   Tırnakların arasına `kovan doctor` çıktısında **Core** yanında yazan tam yolu koyun.

   `error connecting to` ya da `no server running on`, orada açık bir şey olmadığını gösterir. **Ctrl-b d** ile ayrıldığınız bir tanıtım hâlâ açıktır.

   Sonraki satırlar `kovan` ve `kovan-demo` adlı sunuculardaki bütün oturumları kapatır; bu bilgisayardaki başka bir KOVAN'ın oturumlarını da. Önce `list-sessions` çıktısına bakın. Sonra listelenenleri kapatın:

   ```sh
   "$core" -L kovan kill-server
   "$core" -L kovan-demo kill-server
   ```

   Bunu 2. adımdan önce yapın, çünkü 2. adım bu komutun programını siler. Kendi tmux'unuzla açtığınız oturumlar etkilenmez; oradaki bir KOVAN kenar çubuğunu **q** ile kapatın.

2. **Programı silin.** Varsayılan klasör için bütün dosyaları bunlardır. Başka bir klasör kullandıysanız `~/.local` yerine onu yazın.

   | Yol | İçindekiler |
   | --- | --- |
   | `~/.local/bin/kovan` | İstemci |
   | `~/.local/lib/kovan/` | tmux çekirdeği; `kovan update` kullandıysanız önceki sürüm ve ona ait dosyalar; oluşturduysanız `machine-operator.toml`, `operator.toml` ya da `activity.toml` |
   | `~/.local/share/doc/kovan/` | Lisanslar ve notlar |

   Kurulum betikleri var olan bir kopyayı korur ve `~/.local/kovan-SÜRÜM/`, kaynaktan derlendiyse `~/.local/kovan-REVISION/` klasörünü eklemiş olabilir; böyle her klasör eksiksiz bir kurulumdur. Ubuntu paketi için bunun yerine `sudo apt remove kovan` çalıştırın. macOS'ta iTerm2 önizlemesini kurduysanız önce onun [kaldırma komutunu](iterm2.md) çalıştırın; AutoLaunch kaydını o kaldırır.

3. **Kayıtlarınıza karar verin.** `~/.local/state/kovan/` (ya da `$XDG_STATE_HOME/kovan/`) devir notlarını, Flow kayıtlarını ve klasör yollarıyla pencere adlarını içeren kayıtlı çalışma alanı düzenlerini tutar. Bir güncelleme bunlara ihtiyaç duyar. Klasörü yalnız artık istemiyorsanız silin.

4. **Artakalanları temizleyin.** Kurulum betikleri indirdiklerini geçici klasörünüzde `kovan-one.*`, `kovan-install.*` ya da `kovan-source.*` adlı bir klasörde bırakır. `kovan update` bir sürüm indirdiyse oradaki klasörünün adını yazar: `kovan-update-…`. `~/.cache/kovan/` yalnız boş kilit klasörleri tutar.

## Paketleri derleyin ve doğrulayın

Hedef işletim sisteminde ve işlemcide çalıştırın. Kaynak gereksinimlerine Python 3.9+ ve jq'yu ekleyin. Ubuntu'da `make check-deb` ayrıca `dpkg-dev`, `binutils` ve GNU temel araçlarını ister. Çapraz derleme ayarları olmayan temiz bir kopya kullanın.

```sh
cargo fetch --locked
make check-package
make check-deb
```

- `make check-package`: hazır arşivi derler ve dener
- `make check-deb`: yalnızca Ubuntu'da; Debian paketini de derler ve dener

Yalnız paketlemek için `make package` ya da `make deb` kullanın. `target/dist/` içindeki her çıktının ayrı bir SHA-256 dosyası vardır. Paketlere derlemenin değil commit'in zamanı yazılır; bu yüzden aynı programlardan yapılan ikinci paket bayt bayt aynı dosyadır (başka bir zaman için `SOURCE_DATE_EPOCH` verin). [Paket oluşturucu](../../scripts/package.py) Rust programını, tmux çekirdeğini, notları ve bağımlılık lisanslarını içerir. [Paket testleri](../../tests/package.sh) atılabilir bir tmux sunucusu kullanır ve geçici bir ev klasörüne kurar. Debian doğrulaması dosyaları açar, sistemin paket veritabanına dokunmaz.

Hazır paket testleri Ubuntu 24.04 x86-64 ve macOS 26.6.2 arm64 üzerinde yapıldı. Mac testi salt okunur bir DMG kurulumunu da içeriyordu. 0.9.0-alpha.8'in Mac paketi Developer ID ile imzalıdır ve Apple tarafından onaylanmıştır (notarized). Geliştirici araçları olmayan ayrı bir Mac, 26'dan eski bir macOS ve Intel Mac henüz denenmedi. Bkz. [dağıtım ve sağlık denetimleri](../distribution.md).
