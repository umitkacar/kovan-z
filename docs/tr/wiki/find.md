# Yukarıda kalanlarda arama

**Bir panelin yazdığı her şeyde, ekranın üstünde kalan binlerce satırda da bir söz arayın.** Bir saat önceki o hata neredeydi? Yazarsınız ve bir yerden ötekine geçersiniz.

## Deneyin

```sh
kovan -L kovan find PIN
```

`PIN`, panelin tam adresidir; `kovan -L kovan snapshot` verir. Bir kabuk için ya da panelde ne çalışıyorsa onun için `--follow-pane` ekleyin. Sonra yazın. En yeni eşleşme hemen görünür.

| Tuş | Ne yapar? |
| --- | --- |
| Enter | Yukarıdaki, yani daha eski eşleşme |
| Ctrl+N; terminaliniz bildiriyorsa Shift+Enter | Aşağıdaki, yani daha yeni eşleşme |
| Yukarı, Aşağı, fare tekerleği, Page Up, Page Down, Home, End | Aramadan gezinme |
| Ctrl+U | Alanı boşaltır |
| Ctrl+R | Paneli yeniden okur ve aynı satırda kalır |
| Escape | Geri |

`3 / 17` en yeniden başlayarak sayar; bu yüzden eski satırlar okunurken numara değişmez. `3 / 17+` okumanın sürdüğünü söyler.

## Bilmekte yarar var

- **Küçük harf ikisini de bulur, büyük harf yalnız kendisini.** Küçük harfle yazdığınız sürece `ı`, `i`, `I` ve `İ` bir sayılır.
- **Birkaç satıra yayılan bir satır tek satırdır.** Eşleşme iki satıra yayılabilir. Terminaliniz panel kadar genişse kopyaladığınız satır da bütün çıkar.
- **Başladığı anı gösterir** ve saatini yazar. Yeni satırlar Ctrl+R ile gelir.
- **Okuma sürerken arayabilirsiniz.** En yeni satırlar hemen gelir. 100 harflik 100.000 satırın tamamı, yoğun bir Linux bilgisayarda yaklaşık 3 saniye sürdü.

## Neyi yapmaz?

- **Panele asla yazmaz.** Kendi başına bir programdır ve tuş göndermez. Bilgisayarla aranızdaki hatta ne olursa olsun, burada yazdığınız yalnızca kendi alanına gider.
- **Kimsenin görüntüsünü oynatmaz.** tmux'un kopyalama kipini kullanmaz.
- **Aradıklarınızın listesini tutmaz;** aradığınız söz işlem listesinde de görünmez.
- **Bir düzenleyici ya da sayfalayıcı satırlarını kendi tutar.** O sırada tmux'ta onların hiçbiri yoktur. KOVAN bunu söyler ve ekranı gösterir.
- **tmux'ta ne kaldıysa onu okur.** Sunucunun `history-limit` sınırını aşan satırlar gitmiştir.
- **Sonu gelmeyen bir satırı böler.** Ekranda 5.000 satırdan fazla yer tutan tek bir satır parça parça aranır; tam bölündüğü yere denk gelen eşleşme bulunmaz.

<!-- made by scripts/docs-graph.py -->

## İlgili sayfalar

- Okuduğu: [Sunucu ve oturum](server.md). Terminallerinizin sahibi olan tmux sunucusu. Pencere kapansa da onlar yaşar.
- Okuduğu: [Anlık görüntü](snapshot.md). Bir sunucunun bütün panelleri tek okumada, JSON olarak: kim, durumu, nedeni ve okunduğu an.

| | |
| --- | --- |
| **Komutlar** | [`kovan find`](../cli.md#find) |
| **Daha derine** | [Komut başvurusu](../cli.md) |
| **Kodda** | [`src/mux/find.rs`](../../../src/mux/find.rs) |
| **Kanıtlayan testler** | [`find.sh`](../../../tests/find.sh) |

[KOVAN haritası](README.md)

<!-- end -->
