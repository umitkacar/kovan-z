[KOVAN](../../README.tr.md) / [Belgeler](README.md) / [Komut başvurusu](cli.md#modules) / [English](../modules.md)

# Kovan-Z modülü yazın

Linux'ta `kovan modules --json`, listenize eklediğiniz modülleri gösterir. KOVAN, listede açık olan ve dosya denetimlerinden geçen her programı kısa bir `hello` isteğiyle başlatır. Program o sırada sizin hesabınızın yetkileriyle çalışır. Bu yüzden bir programı açmadan önce inceleyin. SHA-256 değerinin tutması, programa güvenebileceğinizi tek başına göstermez.

## `hello` isteğini yanıtlayın

Yeni bir kabuk açın ve daha önce kullanılmamış bir modül klasörüyle başlayın. Aşağıdaki adımların hepsini aynı kabukta yapın.

```sh
umask 077
mkdir ~/mesh-sundial
mkdir ~/mesh-sundial/source ~/mesh-sundial/active ~/mesh-sundial/data
mkdir -p ~/.config/kovan
chmod 700 ~/.config/kovan
```

Bu örneği `~/mesh-sundial/source/__main__.py` olarak kaydedin.

```python
import json
import sys
from pathlib import Path

if sys.argv[1:] != ["hello"]:
    sys.exit(2)

print(json.dumps({
    "contract": "mesh.module/1", "name": "mesh-sundial", "version": "1.0.0",
    "data": str(Path(sys.argv[0]).parent.parent / "data"), "data_schema": 1,
    "profile": "personal-local", "identity": "label", "reaches": "this-computer",
    "capabilities": ["sundial"], "needs": [], "uses": [], "leaves": [],
    "requires_core": False, "pane_input": False, "view": False
}))
```

KOVAN, `active/` klasöründe `/usr/bin/python3 -ISB /absolute/path/active/mesh-sundial.pyz hello` komutunu girdi vermeden çalıştırır. Programa yalnızca `HOME`, `PATH=/usr/bin:/bin` ve `LANG=C.UTF-8` değişkenlerini verir. Standart hatayı atar ve istek bitince süreç grubunu sonlandırır. Programınız iki saniye içinde 0 koduyla çıkmalıdır. UTF-8 olarak tek bir JSON nesnesi yazın: **tek satırda ve sonunda tek bir LF ile**. LF dahil en çok 65.536 bayt olabilir. Hiçbir anahtarı yinelemeyin. `hello` yanıtlanırken kayıt okumayın, hiçbir şey yazmayın ve soru sormayın. Çalışma ortamı uygun değilse 4, programınız daha yeni bir veri biçimini okuyamıyorsa 5 koduyla çıkın.

- Adlar `mesh-` ile başlar. Kalan bölüm `[a-z][a-z0-9-]{0,47}` kuralına uymalı ve `capabilities` içinde yer almalıdır. KOVAN yalnızca bu yeteneği gösterir. `data_schema` değerini 1 olarak bırakın; `profile`, `identity`, `reaches` ve doğru/yanlış alanlarını da örnekteki gibi bırakın. Yanıttaki bilinmeyen alanlar yok sayılır.
- Sürüm üç sayıdan oluşur. İsterseniz ardından `-` ve küçük ASCII harf, rakam ve noktadan oluşan bir ek gelebilir. Sürüm en çok 64 bayt olabilir.
- Her listede en çok 32 öğe olabilir ve hiçbiri yinelenmez. `uses` boş kalır. Gereken modülleri `needs` içine adı ve sözleşmenin ana sürümüyle yazın, örneğin `mesh-calendar/1`. Birbirini gerektiren modüllerin gereksinimi karşılanmış sayılmaz. `leaves` içine, ayarlarında bu modülün hâlâ bir kaydı bulunan programları yazın. Her program adı ve her yetenek de yukarıdaki kurala uyar.

## Sayı sunun (isteğe bağlı)

Modülünüz mesaj saklıyorsa KOVAN ona kaç mesajın beklediğini sorabilir. Bunun için `hello` yanıtına `"counts": ["unread"]` ekleyin. Biri `kovan modules count mesh-sundial --json` komutunu çalıştırınca KOVAN önce `hello` isteğini gönderir, sonra programınızı `sundial count --json` ile yeniden başlatır. `--as LABEL` verilirse argümanlar `sundial count --as LABEL --json` olur. Yukarıdaki örnek bunlarda 2 koduyla çıkar; bu yüzden sayıyı sunmadan önce iki biçimi de karşılayın.

`{"unread": 3}` biçiminde, sonunda tek bir LF bulunan tek bir satır yazın; başka alan eklemeyin ve iki saniye içinde 0 koduyla çıkın. Sayı 0 ile 999999 arasında bir tam sayı olmalıdır. Ad verilmediyse bütün adların mesajlarını birlikte sayın. Kimsenin kullanmadığı bir ad için 0 yazın. Yalnızca sayın: Hiçbir kaydı değiştirmeyin, hiçbir mesajı okundu diye işaretlemeyin. Sayıyı bilemiyorsanız 0'dan başka bir kodla çıkın. KOVAN o zaman sayıyı 0 diye değil, bilinmiyor diye bildirir. Bkz. [alanlar ve nedenler](json-api.md#modules-count).

Modülünüz birkaç ada birden sorulan soruları da saklıyorsa bunlar için üç sayı sunabilir. `counts` alanına `"questions"` ekleyin; `"unread"` olsa da olmasa da geçerlidir. `kovan modules questions mesh-sundial --json` için KOVAN önce `hello` isteğini gönderir, sonra `sundial questions --json` komutunu başlatır. `{"waiting": 0, "unhandled": 1, "newer": 1}` biçiminde, sonunda tek bir LF bulunan tek bir satır yazın; yalnızca bu üç alanı kullanın ve iki saniye içinde 0 koduyla çıkın. Her biri 0 ile 999999 arasında bir tam sayıdır; bütün adları birlikte ve üçünü de aynı an için sayın: `waiting` beklemesi süren soruları, `unhandled` beklemesi biten, ama soranın sonucunu henüz işaretlemediği soruları (soranın erken bitirdiği bekleme işaretlenmiş sayılır), `newer` bekleme bittikten sonra gelen ve henüz işaretlenmeyen yanıtları tek tek sayar. İçine metin, başlık ya da ad koymayın, hiçbir kaydı değiştirmeyin. Birini bilemiyorsanız 0'dan başka bir kodla çıkın. Bkz. [alanlar ve nedenler](json-api.md#modules-questions).

İki özet daha aynı yoldan çalışır; her birinin `counts` içinde kendi sözcüğü vardır. Yukarıdaki örnek bunlarda da 2 koduyla çıkar; bu yüzden sunmadan önce her biçimi karşılayın:

- **Modülünüz görev saklıyorsa `"turns"`.** KOVAN `sundial turns --json` komutunu başlatır. `{"assign": 0, "submit": 2, "attach_evidence": 0, "review": 1, "resubmit": 0, "close": 0}` yazın. Açık her görevi, şu anda beklediği adımın altında bir kez sayın; bitmiş görevi saymayın. Bkz. [alanlar](json-api.md#modules-turns).
- **Modülünüz karar ve yanıt saklıyorsa `"recent"`.** KOVAN `sundial recent --json` komutunu başlatır. `{"decisions": 26, "posts_24h": 1, "replies_24h": 3}` yazın: bütün kararlar, son 24 saatte eklenen kararlar ve son 24 saatte gelen yanıtlar. Bu sayılar kimin neyi okuduğunu söylemez. Bkz. [alanlar](json-api.md#modules-recent).

Kurallar sorulardakiyle aynıdır: yalnızca bu alanların bulunduğu tek bir satır; bütün adlar için birlikte ve aynı ana ait, 0 ile 999999 arasında tam sayılar; iki saniye içinde 0 çıkış kodu. İçine metin koymayın, hiçbir kaydı değiştirmeyin. Her sayıyı noktasız yazın: `2.0` değil, `2`. Biri bile uygun değilse KOVAN hiçbirini almaz. Sayılardan birini bilemiyorsanız 0'dan başka bir kodla çıkın.

### Bir işlem plan istiyorsa bunu söyleyin

Bir modül, bir işlemi sunup ona yalnızca bir planla izin verebilir. `hello` isteğine yine yanıt verir ve `ready` olur. Aynı yanıtta `counts` içindeki her sözcük için ne geçerliyse onu yazın:

```json
"access": {"unread": "allowed", "questions": "plan_required"}
```

KOVAN, `plan_required` dediğiniz işlem için programınızı başlatmaz. Sayı göstermez, neden olarak `plan-required` verir. Bu alan yoksa ya da başka bir sözcük yazılıysa o işlem `unknown` sayılır ve KOVAN eskisi gibi sorar. Kararı programınızda her seferinde yeniden verin: bu alan insanlara ne bekleyeceklerini söyler, hiçbir şeyi korumaz.

Yanıt `hello` isteğinden sonra değiştiyse `{"access": "plan_required"}` satırını tek bir LF ile bitirerek yazın ve 6 koduyla çıkın. KOVAN 6 kodunu yalnızca bu satırla birlikte böyle anlar. 6 kodunu başka bir şey için kullanmayın; `hello` içindeki 4 ve 5 kodlarının da kendi anlamları vardır.

## Derleyin, listeye ekleyin ve denetleyin

Sürümü göstermek için derlemeden önce `source/` klasörüne isteğe bağlı,
sıkıştırılmamış bir `module.json` koyabilirsiniz. En fazla 2.048 baytlık bu dosyada yalnızca
iki alan bulunur. Örnek olarak `{"name":"mesh-sundial","version":"1.0.0"}`
kullanabilirsiniz. Ad, arşivin `.pyz` öncesindeki adıyla aynı olmalıdır.
Sürüm biçimi `hello` ile aynıdır. Dosya yoksa “belirtilmemiş” görünür.
Dosya var ama geçerli değilse `add` programı kabul etmez.
`display.json` ayrı kalır. Sürüm, yazarın beyanıdır. KOVAN sürümü
öğrenmek için programı çalıştırmaz.

İsterseniz `source/` klasörüne sıkıştırılmamış bir `display.json` ekleyin (en çok 2.048 bayt). İçinde yalnızca `en` ve `tr` bulunur; her birinde düz metin olarak bir `title` (en çok 48 bayt) ve bir `summary` (en çok 180 bayt) yer alır. Geçerli bir gösterim metni yoksa sayfada modülün adı görünür.

```sh
python3 -ISB -m zipapp ~/mesh-sundial/source -o ~/mesh-sundial/active/mesh-sundial.pyz
sha256sum ~/mesh-sundial/active/mesh-sundial.pyz
```

## Listeyi yönetin

Kendi terminalinizde `kovan modules add "$HOME/mesh-sundial/active/mesh-sundial.pyz"`
komutunu çalıştırın. Yolu, bildirilen sürümü ve özeti kontrol edin. Onaylarsanız
yeni kayıt kapalı olarak eklenir. `kovan modules on mesh-sundial` ayrıca sorar.
Yalnızca her denetimde programın sizin yetkilerinizle çalışmasına güveniyorsanız
onaylayın. Enter iptal eder. Sonucu `kovan modules --json` ile görün.

Program kaldırılmış olsa da `kovan modules off mesh-sundial` çalışır ve terminal
istemez. Ardından `kovan modules forget mesh-sundial` onayla listeden çıkarır.
Arşiv ve veriler kalır. Ekleme, açma ve listeden çıkarma için terminal gerekir.
Komutu başlatan süreçler arasında ajan olmamalıdır. Bu denetim yanlışlıkları
önlemeye yardımcı olur. Hesabınızdaki bir program dosyayı doğrudan yazabilir.

Güncellemeden sonra aynı yolda yeniden `add` kullanın. Eski ve yeni özetleri
karşılaştırın. Eski sürüm, özeti eşleşen bir arşiv saklanmışsa okunabilir.
Onaylanan yeni sürüm siz açana kadar kapalı kalır. Aynı arşivi tekrar eklemek
durumu değiştirmez. Yolu değiştirmek için önce kapatın ve eski kaydı listeden
çıkarın. Siz yanıt verirken liste değişirse baştan başlayın. Yazarken sıra ve
boşluklar değişebilir. Düzenleme komutlarında çıkış kodu 0 başarı veya
değişiklik gerekmediğini, 1 iptal veya hatayı, 2 yanlış argümanı bildirir.

### Elle düzenleme

Bu yol, `kovan modules add` ve `on` komutlarının yerine geçer. `add` kullandıysanız kaydınız zaten listededir. İkinci kez eklemeyin: KOVAN aynı adın iki kez geçtiği listeyi reddeder.

`~/.config/kovan/modules-v1.json` dosyasında `modules` içine kendi kaydınızı ekleyin. Var olan kayıtları koruyun. Yalnızca burada gösterilen alanları kullanın. İki örnek değerin yerine arşivin bağlantı içermeyen tam yolunu ve küçük harfli onaltılık SHA-256 değerini yazın.

```json
{
  "version": 1,
  "modules": {
    "mesh-sundial": {
      "enabled": false,
      "path": "/absolute/path/active/mesh-sundial.pyz",
      "sha256": "REPLACE_WITH_64_LOWERCASE_HEX_DIGITS"
    }
  }
}
```

Listede daha önce eklenmiş bir modül varsa dosyada, aralarında virgül olan iki kayıt bulunur. Burada o modül `mesh-calendar`; kaydı olduğu gibi kalır.

```json
{
  "version": 1,
  "modules": {
    "mesh-calendar": {
      "enabled": true,
      "path": "/absolute/path/mesh-calendar/active/mesh-calendar.pyz",
      "sha256": "REPLACE_WITH_64_LOWERCASE_HEX_DIGITS"
    },
    "mesh-sundial": {
      "enabled": false,
      "path": "/absolute/path/mesh-sundial/active/mesh-sundial.pyz",
      "sha256": "REPLACE_WITH_64_LOWERCASE_HEX_DIGITS"
    }
  }
}
```

Tek bir kaydın `sha256` alanında bile örnek değer kalırsa KOVAN listeyi bütün modüller için reddeder.

Listeyi yukarıdaki kabuğun dışında, bir düzenleyicide yazdıysanız dosyayı başkaları da okuyabiliyor olabilir. O zaman KOVAN listenin tamamını reddeder. Dosyayı yalnızca kendinize açın:

```sh
chmod 600 ~/.config/kovan/modules-v1.json
```

Liste en çok 65.536 bayt ve 32 modül olabilir. Her modüle ayrı bir klasör verin. Ev klasörünüzü, onun üstündeki bir klasörü ya da başka bir modülün içindeki bir klasörü kullanmayın. Yolda bağlantı bulunmasın. Klasörler yalnızca size açık olsun. Liste ve arşiv sizin olan, tek bir adı bulunan sıradan dosyalar olsun (kip `0600`). Üst klasörler size ya da root'a ait olmalı; grup ve diğer kullanıcılar oraya yazamamalıdır. Arşiv en çok 16 MiB olabilir.

`kovan modules --json` komutunu çalıştırın. `disabled` görmelisiniz. Sonra `enabled` değerini `true` yapıp yeniden çalıştırın. Bu kez `ready` görmelisiniz. SHA-256 değerini yenisiyle değiştirmeden önce programdaki değişiklikleri inceleyin. Bir modülü kapatmak, diğer programların ayarlarını değiştirmez.

| Durum | Anlamı |
| --- | --- |
| `ready` | Program yanıt verdi ve gerektirdiği modüller hazır. |
| `disabled` | Program listede kapalı. |
| `missing` | Yolu, izinleri, boyutu ve SHA-256 değerini denetleyin. |
| `unavailable` | `/usr/bin/python3 -ISB ~/mesh-sundial/active/mesh-sundial.pyz hello` komutunu kendiniz çalıştırın: programın hatası yalnızca orada görünür. Sonra çalışma ortamını, yanıtın biçimini ve süreyi denetleyin. |
| `module_too_old` | Modülü güncelleyin. |
| `host_too_old` | Yanıtınızdaki `data_schema` 1 değilse düzeltin. 1 ise KOVAN'ı güncelleyin. |
| `dependency_missing` | `needs` içinde kalan gereksinimleri giderin. |

Sonuç, ada göre sıralı bir dizidir. Boş dizi, listede modül olmadığını gösterir. Biçimi bozuk tek bir kayıt, örneğin değiştirilmemiş bir SHA-256 değeri, listenin tamamını okunamaz yapar (çıkış kodu 1). `usable` yalnızca `ready` durumunda `true` olur. Modülün kayıtlarının sağlam olup olmadığı ve içeriği bilinmez. Bkz. [JSON alanları ve nedenler](json-api.md#modules---json).

<!-- en: e92dd0211713 -->
