<p align="center">
  <img src="docs/media/logo.png" width="120" alt="Logo: üzerinde K harfi olan altın renkli bir petek gözü ve bir işçi arı">
</p>
<h1 align="center">Kovan-Z</h1>
<p align="center">
  <a href="README.md">English</a> · <strong>Türkçe</strong> · <a href="https://github.com/umitkacar/kovan-z-app/blob/main/README.tr.md">iPhone uygulaması</a><br>
  <sub>Kovan-Z projenin adı. Program KOVAN, komutu <code>kovan</code>.</sub>
</p>

<p align="center">
  <img src="docs/media/hive-tr.gif" width="100%" alt="Kovan-Z: kod yazan ajanlarınız için tek terminal. Kraliçesiyle bir kovan; dört işçi arı petekle çiçekler arasında uçuyor, biri dans ediyor.">
</p>

<p align="center">
  <strong>Claude Code, Codex ve kabuklarınız tek bir tmux çalışma alanında.</strong><br>
  Sizi bekleyen paneli bulun, yanıtlayın, görevi incelemeye kadar izleyin.
</p>

<p align="center">
  <a href="#hızlı-başlangıç"><strong>Kurun</strong></a> &nbsp;·&nbsp;
  <a href="docs/media/kovan-tour.mp4"><strong>31 saniyelik tanıtımı izleyin</strong></a> &nbsp;·&nbsp;
  <a href="docs/tr/getting-started.md"><strong>İlk oturum</strong></a>
</p>

<p align="center">
  <a href="CHANGELOG.md">0.9 alfa</a> &nbsp;·&nbsp;
  <a href="docs/install.md">Ubuntu ve macOS</a> &nbsp;·&nbsp;
  <a href="src/detect/manifests">22 ajan profili</a> &nbsp;·&nbsp;
  <a href="LICENSE">MIT</a> &nbsp;·&nbsp;
  <a href="#çalışma-alanlarını-karşılaştırın">Karşılaştırma</a> &nbsp;·&nbsp;
  <a href="#belgeler">Belgeler</a>
</p>

<p align="center">
  <img src="docs/media/mac-workspace-tr.png" width="100%" alt="macOS'ta bir Terminal penceresinde KOVAN. Kenar çubuğunda altı ajan var: biri onay bekliyor, ikisi çalışıyor, biri okunmadı. Yanında Claude Code, değişikliğini Git'e işleyip (commit) işleyemeyeceğini soruyor.">
</p>
<p align="center"><sub>macOS'ta gerçek bir pencere: örnek bir projede, örnek yanıtlarla Claude Code. OKUNMADI yerine artık YENİ SONUÇ yazar.</sub></p>

<p align="center">
  <img src="docs/media/linux-workspace-tr.png" width="100%" alt="Ubuntu'da bir GNOME Terminal penceresinde KOVAN. Kenar çubuğunda yedi ajan var: biri onay bekliyor, biri soru soruyor, ikisi çalışıyor, üçünün işi bitti ve henüz okunmadı. Yanında Claude Code değişikliğini Git'e işlemek (commit) için izin istiyor, Codex bir testi düzeltmiş.">
</p>
<p align="center"><sub>Ubuntu'da gerçek bir pencere: örnek bir projede Claude Code ve Codex, örnek cevaplarla. OKUNMADI yerine artık YENİ SONUÇ yazar.</sub></p>

<p align="center">
  <img src="docs/media/mac-board-tr.png" width="100%" alt="Dört sütunda altı görevle görev panosu: yapılacak, yapılıyor, inceleme ve bitti">
</p>

[![Çevrimdışı terminal tanıtımı. Tasarım ajanı bir karar için durur. api aranır, testlere geçilir ve pano incelenir.](docs/media/sidebar.gif)](docs/media/kovan-tour.mp4)

<p align="center">
  <a href="docs/media/kovan-tr.vtt">Türkçe altyazı</a> ·
  <a href="docs/media/cover.png">Durağan görüntü</a> ·
  <a href="docs/examples.md">Metni (İngilizce)</a>
</p>

## Tek aile: bir kişi için de, bir şirket için de

| | Ne işe yarar | Bugün |
| --- | --- | --- |
| **KOVAN**, bu depo | Kod yazan ajanlarınız ve kabuklarınız terminalde, bu bilgisayarda ve SSH ile ötekilerde | [Kurun](#hızlı-başlangıç). Açık kaynak, Ubuntu ve macOS |
| **Kovan-Z Masaüstü** | Aynı ajanlar kendi penceresinde: durumlar tek listede, iki terminal yan yana | Testte, henüz indirilemiyor |
| **[Kovan-Z App](https://github.com/umitkacar/kovan-z-app/blob/main/README.tr.md)** | Ajanlarınız telefonunuzda: kim sizi bekliyor, canlı terminal, izin ver ya da reddet | iPhone, kaynağından Xcode ile derlenir. Android hazırlanıyor |
| **[Mesh-Z](https://github.com/umitkacar/mesh-z/blob/main/README.tr.md)** | Bir şirketin ajanları tek ekip olarak: her sonuç kanıtıyla gelir ve başka bir ajan kontrol eder | Ticari, talep üzerine kurulur |

<p align="center">
  <img src="docs/media/desktop-tr.png" width="100%" alt="Örnek verilerle Kovan-Z Masaüstü: yedi ajan ve durumları bir listede, on dört testin sonucu bir terminalde, seçilecek üç yanıtıyla bir soru.">
</p>
<p align="center"><sub>Örnek verilerle Kovan-Z Masaüstü. Testte; henüz indirilemiyor.</sub></p>

İngilizcede Kovan-Z Masaüstü ile uygulamanın adı Hive-Z'dir.

**Ürün kataloğu**, sekiz sayfa: [Türkçe (PDF)](https://github.com/umitkacar/mesh-z/blob/main/catalogue/Kovan-Z-Mesh-Z-TR.pdf) · [English (PDF)](https://github.com/umitkacar/mesh-z/blob/main/catalogue/Hive-Z-Mesh-Z-EN.pdf)

## Hızlı başlangıç

**Bunlara yabancı mısınız?** [Sıfırdan kurulum](docs/tr/from-zero.md) sizi Mac'te ya da Ubuntu'da satır satır götürür. İçinde Claude Code'a ya da Codex'e verebileceğiniz bir metin de var; kurulumu onlar yapar.

macOS'ta sekmeler, bölmeler ve Toolbelt görünümleri için isteğe bağlı [iTerm2 önizlemesine](docs/tr/iterm2.md#tek-komutla-kurun) bakabilirsiniz.

**API anahtarı olmadan deneyin.** Çevrimdışı tanıtım, ayrı bir tmux sunucusunda üç örnek terminal açar. Bilgisayarınızdaki örnek konuşmaları kullanır, hiçbir model sağlayıcısına bağlanmaz.

**Size hangisi uygun?**

| Bilgisayarınız | En kısa yol | Gerekenler |
| --- | --- | --- |
| Ubuntu 24.04, x86-64 | [Tek komut](#ubuntu-ve-macosta-tek-komutla-kurulum) ya da bir [sürümün](https://github.com/umitkacar/kovan-z/releases) `.deb` [paketi](docs/tr/install.md) | Komut için `curl` ve `openssh-client`; paket için yönetici yetkisi |
| Apple silicon işlemcili Mac | [Tek komut](#ubuntu-ve-macosta-tek-komutla-kurulum) ya da bir [sürümün](https://github.com/umitkacar/kovan-z/releases) [hazır paketi](docs/tr/install.md) | Başka bir şey gerekmez. macOS 26'da denendi |
| Başka bir Linux ya da Intel işlemcili Mac | [Kaynaktan derleyin](docs/tr/install.md#kaynaktan-tek-satırla-derleyin). Orada denenmedi | Derleme araçları ve Rust 1.89 ya da sonrası |
| Windows | Windows sürümü yok | |

### Ubuntu ve macOS'ta tek komutla kurulum

Hazır ve imzalı programı sizin hesabınıza kurar. Hiçbir şey derlenmez, parola istenmez. Ubuntu'da `curl` ve `openssh-client` gerekir: `sudo apt install curl openssh-client`. tmux dışında, sıradan bir terminalde çalıştırın:

```sh
curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh
```

[Kurulum betiği](install.sh) **0.9.0-alpha.22** sürümünü indirir; sahibinin [imzasını](docs/tr/install.md#i̇mzayı-denetleyin) ve SHA-256 değerini denetledikten sonra KOVAN'ı kendi tmux'uyla kurar. Bir denetim tutmazsa hiçbir şey kurmaz ve nedenini söyler. Yazdırdığı **Verified installation** yolunu kullanın. Varsayılan yerde eski bir kurulum varsa yenisi onun yanına kurulur, var olan komutunuz değişmez. [Adım adım ne yapar?](docs/tr/install.md#tek-komutla-kurun) · [Kaynaktan derlemek isterseniz](docs/tr/install.md#kaynaktan-tek-satırla-derleyin)

Yazdırdığı son satır, tmux dışındaki bir terminalde KOVAN'ı hemen açar. Orada büyük harfle <kbd>N</kbd> tuşu, bilgisayarınızda varsa Claude Code ya da Codex'i seçmenizi sağlar.

Kabuk ayarlarınıza dokunmaz. Komutun yerini bir kez söyleyin, yeni bir terminal açın ve başlayın. Yazdırdığı yol başkaysa `$HOME/.local/bin` yerine o yolun klasörünü yazın:

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

Ubuntu'da `~/.zshrc` yerine `~/.bashrc` yazın.

```sh
kovan demo
cd ~/projem && kovan start
```

- `kovan demo`: hesap istemeyen bir örnek
- `cd ~/projem && kovan start`: kendi projeniz; içinde `claude` ya da `codex` yazın

**Bir şey mi takıldı?** [Derleme ve kurulum sorunları](docs/tr/troubleshooting.md#derleme-ve-kurulum-sorunları) · Sizin için kuran bir ajan adımlarını [AGENTS.md](AGENTS.md#install-kovan) içinde bulur.

Elinizdeki kaynağı derlemek için ayrı bir kurulum klasörü kullanın:

```sh
git clone --depth 1 https://github.com/umitkacar/kovan-z.git
cd kovan-z
prefix="$HOME/.local/kovan-alpha16"
bash Install.command "$prefix"
export PATH="$prefix/bin:$PATH"
kovan --version
kovan doctor
kovan demo
```

**Tanıtımda şunu deneyin** · <kbd>Tab</kbd> tuşuna basın, `/api` yazıp <kbd>Enter</kbd>'a basın. Terminal, çalışan teste geçer. Örnek sonucu görmek için yeniden <kbd>Enter</kbd>'a basın. Ayrılmak için <kbd>Ctrl</kbd> + <kbd>b</kbd>, ardından <kbd>d</kbd>.

<details>
<summary><b>tmux'u zaten kullanıyor musunuz? Kendi oturumlarınızla başlayın</b></summary>

- **Ortak bir sunucuyu izleyin:** tmux dışında `kovan desk`. `kovan start` ile açtığınız sunucu için `kovan -L kovan desk` yazın; `-L` olmadan masa, tmux'un `default` sunucusuna bakar. Kaynağa hiçbir istemci bağlanmaz; pencere boyutlarına ve klavye odağına dokunulmaz.
- **Kenar çubuğu ekleyin:** bulunduğunuz tmux penceresinde `kovan open`. Aynı oturumu paylaşan öteki istemciler, pencere seçimindeki değişiklikleri görebilir.
- **Kendi sunucunuzda yazın:** `kovan -L kovan desk --interactive`. Liste için <kbd>F9</kbd>, terminal için <kbd>F10</kbd>. Yönetilen soketler etkileşimli erişimi geri çevirir.

[Masa](docs/tr/desk.md) · [Klavye](docs/tr/keyboard.md) · [Sorun giderme](docs/tr/troubleshooting.md)

</details>

<details>
<summary><b>Kurulum seçenekleri, paketlerin durumu ve çevrimdışı tur</b></summary>

**Platformlar** · Ubuntu 24.04 x86-64 ve macOS 26 yüklü Apple Silicon, kurulum denetimlerinden geçti. Mac için hazır paket imzalıdır ve Apple tarafından onaylanmıştır. Yalnız macOS 26'da denendi; daha eski sürümlerde çalıştığı kanıtlanmadı. Mac'te kaynaktan derleme Homebrew kullanır. Tarayıcı penceresi Linux ve WebKitGTK gerektirir. Windows için hazır bir paket yoktur.

<!-- release-key -->
**Sürüm anahtarı** · `SHA256:Dbc3BOto8JBui3lET8jj9AwXvwK+PLCUwjLO1ZLzh+o` · [İndirilen dosyayı denetleme](docs/tr/install.md#i̇mzayı-denetleyin)
<!-- /release-key -->

**Sağlık denetimi** · `kovan check-up --smoke`, oturumlarınıza dokunmadan özel bir terminali dener. `kovan doctor --json`, yerel yolları içermeyen, paylaşabileceğiniz bir rapor verir. [Paket kanalları](docs/distribution.md)

Kurulum, Rust istemcisini ve ona uyan tmux 3.8a çekirdeğini birlikte derler; kabuk ayarlarınızı değiştirmez. Her sürüm için yeni bir klasör seçin. Kopyalama yarıda kalırsa [yeniden deneme](docs/install.md#install-from-source) bölümüne bakın.

[Arşiv ve Ubuntu paketi](docs/tr/install.md) · [Yayımlanan sürümler](https://github.com/umitkacar/kovan-z/releases) · [Derleme](docs/tr/terminal-guide.md#her-iki-bileşeni-derleyin)

Çevrimdışı tanıtım için indirdiğiniz klasördeki `docs/index.html` dosyasını açın ya da [tek bir HTML dosyası olarak dışa aktarın](docs/tr/examples.md#gezintiyi-çevrimdışı-izleyin).

</details>

## Nereye bakacağınızı bilin

<p align="center">
  <img src="docs/media/linux-question-tr.png" width="100%" alt="Bir ajan kendi sorusunu soruyor: arama neyi bulsun? Kenar çubuğunda SİZİ BEKLİYOR yazıyor.">
</p>
<p align="center"><sub>Karar bekleyen ajan bunu kenar çubuğunda söyler: SİZİ BEKLİYOR.</sub></p>

| Gördüğünüz | Yapmanız gereken |
| --- | --- |
| **SİZİ BEKLİYOR** ya da **ONAY BEKLİYOR** · Tasarım bir seçim bekliyor | Kenar çubuğunda yalnız sizi bekleyenleri görmek için `n`'ye basın. Home ekranında soruyu `p` ile önizleyin. |
| **ÇALIŞIYOR** · API testleri sürüyor | Paneli çalışmaya bırakın. Değişikliği beklemek için `kovan wait` komutunu bir zaman sınırıyla kullanın. |
| **BİTTİ** · Sürüm notları hazır | Paneli açıp sonuca bakın; farkı okumak için depoda `kovan review` çalıştırın. |
| **HAZIR ✎** · Yazı alanında gönderilmemiş bir satır duruyor | Satırı gönderin ya da silin. O zamana kadar KOVAN oraya bir şey göndermez. |
| **BELİRSİZ** · Ekrandan kesin anlaşılmıyor | İş vermeden önce terminale bakın. Flow, durumu belirsiz ajanlara kendiliğinden iş vermez. |

KOVAN, görünen terminali ve kısa ömürlü durum bildirimlerini okur. Durum, bakmanız gerektiğini söyleyen bir işarettir; işi yine bir inceleyen denetler. [Algılama nasıl çalışır](docs/tr/terminal-guide.md#durum-etiketleri) · [Durum sözcükleri](docs/tr/README.md#panelde-durum-kelimeleri)

## Ajanın durumunu çevrimdışı inceleyin (v2 önizlemesi)

Bir Codex turu, devrettiği görev sürerken bitebilir. KOVAN'ın ikisini nasıl ayırdığını görmek için [yeniden oynatma örneğini](docs/agent-state-v2.md#basic-engine-and-replay) deneyin: tur `done` bildirir, görev `delegated` görünür, `task.verified` ise `false` kalır.

Önizlemenin tanıdığı durumları `kovan observe --catalog` listeler. Kaydedilmiş bir gözlemi incelemek için Claude Code ya da Codex JSON'unu boruyla (`|`) `kovan observe --v2 claude` ya da `kovan observe --v2 codex` komutuna aktarın. `--v2` olmayan komutlar v1 çıktısını korur.

Yeniden oynatma, verdiğiniz olayların bir denemedeki sırasını denetler. Ajanın şu an uygun olup olmadığını söylemez, yeni iş verme yetkisi vermez. Durum `unknown` ise önce terminale bakın.

## Bir göreve kendi çalışma alanında başlayın

```sh
kovan launch shell "$PWD" "Kenar çubuğunu incele"
```

Programı, klasörü ve görevi denetleyin. Görevi etiket olarak taşıyan yeni bir oturum açmak için **bir kez Enter'a basın**. İlk istemi gerçek bir ajana vermek isterseniz, oturum açılmış bir CLI ile şu komutlardan birini kullanın:

```sh
kovan launch codex "$PWD" "Bozulmanın nedenini bul ve başarısız testi göster"
kovan launch claude "$PWD" "Değişiklikleri incele ve eksik testleri belirt"
```

Gerçek ajanlar kredi harcayabilir ve var olan izinleriyle hareket eder. Görev metnine gizli bilgi yazmayın. [Başlatma ve sınırları](docs/tr/workspace-recovery.md#görevi-önce-görün)

## Bir görevi incelemeye kadar izleyin

**Ajan isteği aldı mı? Gerçekten başladı mı?** Flow her adım için ayrı bir olay tutar. Bir görevin kaydını açıp soruları, yanıtları, ilerlemeyi ve son kanıtı okuyabilirsiniz.

![Örnek Flow olayları: atamadan kabule, başlangıca, sonuca ve doğrulamaya](docs/media/task-flow.svg)

Çizim beş dönüm noktasını gösterir. İlerlemeyi ajanlar ve entegrasyonlar bildirir, doğrulamayı ise başka bir inceleyici adı kaydeder. Flow, güvenilen tek bir işletim sistemi hesabı için tasarlanmıştır.

| Deneyin | Komut |
| --- | --- |
| Derledikten sonra, Bash ve jq ile, özel bir tanıtımda bir görevin el değiştirmesini görün | `bash examples/first-tour.sh` |
| Bir projedeki ajanları ve görevleri izleyin | `kovan -L kovan flow studio desk` |
| Tanıtımda ilgi bekleyen işlere bakın | `kovan -L kovan-demo -t demo inbox` |

[İlk görev](docs/tr/flow.md) · [Devir örnekleri](docs/tr/examples.md) · [CLI ve JSON](docs/tr/json-api.md)

## Makineler arasında geçin, yerinizi kaybetmeyin

`kovan desk --machines machines.toml` ile bu bilgisayardaki ve SSH'teki oturumları tek listede izleyin. Yalnız sizin yazdığınız makineler sorgulanır. Kendi makinelerinizden birine yazabilmek için onun kaydına `input = true` ekleyin. [İki makineyi ayarlama](docs/tr/machines.md)

**Yeniden başlatmadan önce** bir kayıt noktası alın. Gerektiğinde yeni bir oturuma geri yükleyin.

```sh
kovan -L kovan start --detach studio
kovan -L kovan -t studio save-workspace before-review
kovan -L kovan recover-workspace before-review recovered
```

Kayıt noktası düzeni, klasörleri, etiketleri ve elle seçilmiş sütunları yeni kabuklara geri yükler. Claude Code ya da Codex çalışan panelleri, yeniden açmak için yazacağınız satırla birlikte gösterir; ajanı siz açarsınız. Çalışan işlemler, konuşmalar ve kaydedilmemiş değişiklikler kayıt noktasında yer almaz. [Kurtarma rehberi](docs/tr/workspace-recovery.md)

<details>
<summary><b>Home, görev panosu ve terminal mimarisi</b></summary>

![Gruplanmış yerel oturumlar ve önizlemeyle Home](docs/home.png)

![Süren, incelenen ve biten işleri gösteren görev panosu](docs/board.png)

![Etkileşimli liste, özel tmux istemcisi, algılayıcı ve yerel günlük](docs/img/architecture.png)

</details>

## Çalışma alanlarını karşılaştırın

**17 Aralık 2026** tarihli tablo 19 masaüstü yeteneğini kapsar. İsteğe bağlı entegrasyonlarla birlikte, ürünlerin kendi istemcilerinde belgelenmiş özellikleri sayar. Eşit puan, hızın, güvenilirliğin ya da kullanım kolaylığının da eşit olduğu anlamına gelmez.

| Masaüstü çalışma alanı | Karşılanan | Ne deneyebilirsiniz |
| --- | ---: | --- |
| **KOVAN 0.9** | **19 / 19** | Listeyi kaybetmeden makine değiştirin. Bir [görevi](docs/tr/flow.md) teslim alınmasından kaydedilen incelemesine kadar izleyin. |
| Orca | 19 / 19 | Uzak çalışma alanlarında ajanları yönetin, değişiklikleri inceleyin. |
| T3 Code | 19 / 19 | Konuşmaların içinde iş devredin, alt işlerin bitmesini bekleyin. |
| cmux | 18 / 19 | Okunmamış bildirimler ve bağlı ajanlar arasında gezinin. |
| Ruflo | 18 / 19 | Bir çalışmayı Mission Control'de inceleyin ya da görevi başka bir ajana verin. [Ön koşullar](docs/comparison.md#ruflo--19). |
| Herdr | 16 / 19 | Kayıtlı makinelerdeki kalıcı terminalleri yönetin. |
| tmux | 9 / 19 | Terminalleri bölün, etkinliği izleyin, yeniden bağlanın. |

[Güncel kanıtlar ve ölçümler](docs/competition.md) · [Tam karşılaştırma](docs/comparison.md) · [Kendi ölçütlerinizi seçin](docs/compare.html) · [14 Aralık arşivi](docs/comparison-archive.md) · [Ağ denemesi](docs/network-test.md) (İngilizce)

<details>
<summary>Mobil ve iki bilgisayarlı deneme</summary>

**Mobil de sayıldığında KOVAN, Orca ve T3 Code gibi 20 ölçütün hepsini karşılar; Ruflo ve cmux 19'unu.** Eşit puan önde olmak demek değildir: ötekilerin mağazada ya da denemede bir uygulaması var, [bizimki](https://github.com/umitkacar/kovan-z-app) kaynağından derleniyor. KOVAN birden çok makinedeki terminal oturumlarını tek listede yönetir. Ruflo'nun eşleştirilen bir telefon istemcisi vardır. Ruflo'nun federasyon denetimlerini doğrulayabildik; birden çok makineyi tek yerde toplayan bir terminal yöneticisini doğrulayamadık. [20 ölçüt](docs/comparison.md#ruflo--19)

Masaüstü görünümü hiçbir proje için mobil kullanımı saymaz; tam karşılaştırma mobil desteği yirminci ölçüt olarak ekler. İki bilgisayarla yapılan bir Linux denemesinde, aynı numarayı taşıyan üç panelde **5 deneme işaretinin 5'i** de yalnız hedeflenen panele ulaştı. SSH bağlı kaldığı hâlde uzaktaki uygulamaya bir süre erişilemedi.

Birleştirme isteklerini görmek için GitHub CLI'da oturum açmış olmanız gerekir.

</details>

## Dil

KOVAN Türkçe ve İngilizce konuşur, İngilizce açılır. `kovan language tr` Türkçeyi kalıcı olarak seçer, `kovan language en` İngilizceye döner. Sisteminizin dili ancak `kovan language system` derseniz belirleyici olur. `KOVAN_LANGUAGE=tr` ya da `en`, tek bir açılış için hepsinin önüne geçer. Ekranların hepsi iki dildedir ve tuşları aynıdır. Yalnız sorular kendi dilinde yanıtlanır: Türkçede **e** ya da evet, İngilizcede **y** ya da yes; ekran hangisi olduğunu yazar. Komutların yazdığı metinlerin çoğu henüz İngilizcedir.

## Belgeler

Linux'ta `kovan modules add PATH` kurulu bir modülü kapalı olarak listeye ekler.
Açmadan önce programı inceleyin. [Modül listesini yönetin](docs/tr/modules.md).

**[KOVAN haritası](docs/tr/wiki/README.md):** on sekiz kavram, her biri için kısa bir sayfa; komutları, ayarları, kaynak dosyaları ve testleriyle birbirine bağlı. Harita programla karşılaştırılarak denetlenir; sessizce eskiyemez.

| Başlarken ve her gün | Başvuru ve ayrıntılar |
| --- | --- |
| [Hızlı başlangıç](docs/tr/README.md) · [İlk oturum](docs/tr/getting-started.md) | [Kurulum](docs/tr/install.md) · [Örnekler](docs/tr/examples.md) · [Sorun giderme](docs/tr/troubleshooting.md) |
| [Klavye](docs/tr/keyboard.md) · [Masa](docs/tr/desk.md) | [Terminal rehberi](docs/tr/terminal-guide.md) · [Flow](docs/tr/flow.md) · [İş akışları](docs/tr/workflows.md) |
| [Makineler](docs/tr/machines.md) | [CLI](docs/tr/cli.md) · [JSON](docs/tr/json-api.md) · [Mimari](docs/architecture.md) · [Verilerin kullanımı](SECURITY.md) |

## Kaynaklar

KOVAN, **Dr. Ümit Kaçar**'ın bağımsız projesidir. Kenar çubuğu, görev panosu, inceleme araçları ve tarayıcı penceresi özgün çalışmalardır. Depo şu kaynak kodları içerir:

| Proje | KOVAN'ın kullandığı | Koşulları |
| --- | --- | --- |
| [tmux / tmux](https://github.com/tmux/tmux/tree/f07aba2f99e150d262f28844c2ccd6a8a34fb809) | **Kaynağı içerilir.** [vendor/tmux](vendor/tmux) altındaki 3.8a sürümü terminal çekirdeğidir. | [ISC ve dosyalardaki bildirimler](vendor/tmux/COPYING) |
| [herdrdev / herdr](https://github.com/herdrdev/herdr/tree/2ecf19a92fc3a7fff75b6ce3655ef04f4625ec01) | **Uyarlanmış kaynak.** v0.9.5'ten Rust algılama kodu ve 22 TOML dosyası; KOVAN bunların üçünü değiştirdi. Ayrı bir Herdr sunucusu gerekmez. | [Apache 2.0](https://github.com/herdrdev/herdr/blob/v0.9.5/LICENSE) |

Kaynak sürümleri ve değişiklikler [NOTICE](NOTICE) dosyasında, derlemeye giren C dosyaları ve koşulları [THIRD_PARTY.md](THIRD_PARTY.md) dosyasındadır. Rust bağımlılıklarının listesi [İngilizce sayfada](README.md#sources-and-credits).

## Katkıda bulunun

[Bir kayıt açın](https://github.com/umitkacar/kovan-z/issues): KOVAN ve tmux sürümünü, işletim sistemini, terminal boyutunu ve sorunu yineleyen en kısa adımları yazın. Türkçe yazabilirsiniz. Ekran görüntülerinden parolaları, API anahtarlarını, erişim belirteçlerini, özel yolları ve konuşma içeriğini çıkarın. Bir değişiklik öneriyorsanız ona ait bir test ekleyin ya da elle yaptığınız denetimi anlatın.

KOVAN'ın özgün kodu [MIT lisansı](LICENSE) ile dağıtılır. İçerilen kodlar kendi koşullarını korur: Herdr'dan uyarlanan ekran algılama kodu [Apache 2.0](licenses/Apache-2.0.txt), tmux [kendi lisansı](licenses/tmux-COPYING) altındadır. Her parça [NOTICE](NOTICE) dosyasında yazar. Proje, bu kodların geliştiricilerinden bağımsızdır.
