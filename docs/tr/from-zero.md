[KOVAN](../../README.tr.md) / [English](../from-zero.md)

# Sıfırdan kurulum

Mac ya da Ubuntu bir bilgisayarınız var ve terminali neredeyse hiç kullanmadınız. Birkaç dakikada KOVAN çalışır, ilk ajanınızı içinde açabilirsiniz. Her satırı terminale kopyalayın, Enter'a basın ve ekranda çıkanı buradakiyle karşılaştırın.

**Bu sayfa** Intel ya da AMD işlemcili bilgisayarda Ubuntu 24.04 ve Apple Silicon işlemcili Mac içindir. Başka bir bilgisayarda KOVAN'ın derlenmesi gerekir: araçları ve satırı [Bilgisayarı hazırlayın](install.md#bilgisayarı-hazırlayın-bir-kez) bölümünde bulursunuz; sonra 4. adım için buraya dönün.

Ajanın kendisi dışında buradaki hiçbir şey hesap ya da anahtar istemez.

## Ajanınız kursun

Bilgisayarda Claude Code ya da Codex zaten var mı? Şunu yapıştırın:

```text
Bu bilgisayara benim için KOVAN'ı kur. Önce şu sayfayı oku ve
sistemime (macOS ya da Ubuntu) uyan adımları izle:
https://raw.githubusercontent.com/umitkacar/kovan-z/main/docs/tr/from-zero.md

- Her komutu, neyi değiştireceğiyle birlikte, çalıştırmadan önce
  bana göster.
- install.sh dosyasını çalıştırmadan önce oku ve ne yaptığını bana
  iki cümleyle anlat.
- Önce neyin kurulu olduğuna bak, yalnızca eksikleri kur.
- sudo isteyen her şeyi ben çalıştırırım: komutu ver, sonra bekle.
- Hazır ve imzalı programı kur. Ben söylemedikçe kaynaktan derleme.
- Var olan bir kovan'a dokunma, hiçbir tmux sunucusunu durdurma.
- PATH satırını yalnızca henüz yoksa ekle.
- Kendi kabuğunda kovan'ı, kurulumun "Verified installation"
  yanında yazdığı tam yolla çağır.
- Kurulumu kısa bir TMPDIR ile çalıştır: curl ... | TMPDIR=/tmp sh
- Hiçbir korumayı kapatma: izin kipi, güvenlik duvarı, anahtarlık,
  kurulumun denetimleri. Bir adım bunu gerektiriyor gibiyse dur ve
  bana söyle.
- Bir adım olmazsa dur ve bana mesajı göster.
- En sonda o yolla "doctor --smoke" çalıştır ve sonucu göster. İlk
  oturumumu nasıl açacağımı ve hepsini nasıl kaldıracağımı söyle.
```

Aşağıdakiler aynı adımların elle yapılanıdır.

## 1. Terminali açın

- **Mac:** <kbd>Command</kbd> + <kbd>Boşluk</kbd> tuşlarına basın, `Terminal` yazın, <kbd>Enter</kbd>'a basın.
- **Ubuntu:** <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>T</kbd> tuşlarına basın.

## 2. Yalnızca Ubuntu'da: iki küçük araç

**Mac:** Gereken her şey zaten var. 3. adımla devam edin.

**Ubuntu:** Araçlardan biri KOVAN'ı indirir, öteki imzasını denetler. İlk satır parolanızı ister ve siz yazarken hiçbir şey göstermez. İkincisi `Do you want to continue? [Y/n]` diye sorarsa <kbd>Enter</kbd>'a basın. İkisi de zaten varsa yalnızca güncellenirler.

```sh
sudo apt update
sudo apt install curl openssh-client
```

## 3. KOVAN'ı kurun

```sh
curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh
```

İsterseniz önce [betiği okuyun](../../install.sh). Hazır programı indirir, sahibinin imzasını denetler, KOVAN'ı sizin hesabınıza kurar ve sürümünü okumak için bir kez başlatır. Parola istemez. Sona doğru şu satırı arayın:

```text
Verified installation: /Users/siz/.local/bin/kovan
```

Ubuntu'da yol `/home/` ile başlar. **Bu satır yok mu?** O zaman devam etmeyin: neyin eksik ya da yanlış olduğunu ileti söyler. Altında bu terminalin kovan sözünü henüz tanımadığı yazabilir (`does not know the word kovan yet`): bu, 4. adımdır. En son satır, ilk bir bakış isterseniz KOVAN'ı hemen açar; çıkmak için <kbd>q</kbd> tuşuna basın.

## 4. Terminale yerini söyleyin

Kurulum hiçbir ayarınızı değiştirmez; bu yüzden terminal komutu henüz tanımaz. Bir kez:

**Mac**

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

**Ubuntu**

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc
```

**Verified installation** yanında başka bir yol mu yazıyor? O zaman `$HOME/.local/bin` yerine o klasörü yazın.

Terminali kapatıp yenisini açın. Şimdi:

```sh
kovan --version
```

Yanıt `kovan 0.9.0-alpha.25` ile başlar. Önce bir bakmak ister misiniz? `kovan demo` hesap ve internet istemeden üç terminalli bir örnek açar. Çıkmak için <kbd>Ctrl</kbd> + <kbd>b</kbd>, sonra <kbd>d</kbd>.

## 5. İlk ajanınız

Bir projenizin klasörüne gidip başlatın. Henüz yoksa ilk satır boş bir klasör açar:

```sh
mkdir -p ~/projem
cd ~/projem
kovan start
```

Solda bir liste, sağda bildiğiniz terminal açılır. Listedeki `bash` satırı bu terminaldir; içinde henüz ajan çalışmıyor. En alttaki satır en önemli tuşları gösterir. Burada durabilir, başka bir gün sürdürebilirsiniz.

Ajan için büyük bölüme her zamanki gibi `claude` ya da `codex` yazın. KOVAN kendi içinde ajan getirmez: nasıl kurulacağını [Claude Code](https://code.claude.com/docs/en/setup) ve [Codex](https://github.com/openai/codex) sayfaları anlatır; ikisi de kendi hesabınızı ister.

Ajan kenar çubuğunda belirir: çalışıyor, bitti ya da sizi bekliyor.

- **Çalışır bırakıp çıkmak:** <kbd>Ctrl</kbd> + <kbd>b</kbd>, sonra <kbd>d</kbd>. Ajan çalışmayı sürdürür.
- **Geri dönmek:** yeniden `kovan start`.
- **Bir terminal daha:** <kbd>Ctrl</kbd> + <kbd>b</kbd>, sonra <kbd>c</kbd>.

## 6. Telefonunuzda

[Kovan-Z](https://github.com/umitkacar/kovan-z-app) aynı ajanları iPhone'da gösterir. Onun [başlangıç sayfası](https://github.com/umitkacar/kovan-z-app/blob/main/docs/tr/start.md) bu sayfanın bittiği yerden sürer.

## Kaldırmak isterseniz

Önce neyin kapatılacağını ve hangi dosyaların KOVAN'a ait olduğunu [kaldırma sayfası (İngilizce)](../install.md#remove-kovan) anlatır. Oradaki kapatma komutları `kovan` adlı sunucudaki bütün oturumları kapatır; bu bilgisayarda başka bir KOVAN varsa onunkileri de. Önce `list-sessions` çıktısına bakın. Sonra `~/.zshrc` dosyasını (Ubuntu'da `~/.bashrc`) açıp 4. adımdaki satırı çıkarın. Rust ve öteki araçlar kalabilir; KOVAN çalışmak için onlara ihtiyaç duymaz.

## Bir şey yolunda gitmezse

| Ekranda yazan | Yapılacak |
| --- | --- |
| `command not found: kovan` | 4. adım, sonra **yeni** bir terminal penceresi. |
| `command not found: brew` | Homebrew'un **Next steps** altındaki iki satırı eksik. Kurulumunu yeniden çalıştırın, en sonda yazar. |
| `Missing cargo` ya da başka bir araç | 2. adım, sonra yeniden 3. adım. |
| `Rust 1.89 or newer is required` | Mac: `brew upgrade rust`. Ubuntu: `rustup update`. |
| `Keeping the existing installation` | Sizde eski bir KOVAN vardı ve yerinde duruyor. Yenisi, en sonda yazan yoldadır. |

Geri kalan her şeye `kovan doctor` bakar. Dahası: [Sorun giderme](troubleshooting.md) · [Daha uzun ilk tur](getting-started.md) · [Öteki kurulum yolları](install.md)
