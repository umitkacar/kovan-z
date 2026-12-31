# Kenar çubuğu

**Pencerenin solunda dar bir liste: oturumun her paneli, [durumu](agent-state.md) ve oraya götüren tek tuş.** Kendisi de sıradan bir paneldir; tmux'un çalıştığı her yerde çalışır.

## Deneyin

`kovan start` ile açılan oturumda zaten vardır. Kendi tmux'unuzda:

```sh
kovan open
```

| Tuş | Kenar çubuğunda |
| --- | --- |
| **Tab** | geldiğiniz terminale döner |
| **↑ ↓**, **Enter** | bir panel seçer, oraya gider |
| **/** | arar |
| **n** | yalnızca sizi bekleyenleri gösterir |
| **?** | bütün tuşlar |
| **q** ya da **Esc** | yalnızca kenar çubuğunu kapatır. Arama açıksa Esc önce aramayı bitirir |

Kenar çubuğu olmadan `kovan next`, önce sizi bekleyen sonraki panele, yoksa bitmiş olana gider.

Bir pencereyi `tmux move-window` ile başka bir oturuma taşıdığınızda kenar çubuğu yeni oturumun panellerini gösterir. Eski oturum son penceresini kaybedip kapansa da bu böyledir. Pencereyi `tmux link-window` ile paylaşırsanız kenar çubuğu, pencere mevcut oturumdan ayrılana kadar o oturumu gösterir.

Bir pencerenin son kabuğundan `exit` ile çıktığınızda kenar çubuğu kalır, oradan devam edebilirsiniz. O pencereye artık kimse bakmıyorsa kenar çubuğu bir iki dakika içinde kendiliğinden kapanır; oturumda başka bir şey açık değilse oturum da kapanır. Kendi tmux oturumunuzda bunu hiç yapmaz. Bir [düzen saklanıyorsa](checkpoint.md), örneğin bir ajanınki, sunucunun son kenar çubuğu açık kalır.

## Bir satır ne söyler?

Panelin adını ve durumunu, tek sözcük ve bir renkle. **YENİ SONUÇ** (dar bir kenar çubuğunda **YENİ**), siz başka yerdeyken biten işi gösterir. Ajanların üstünde oturumun pencereleri vardır; tıklayınca oraya gidersiniz. [Düzen kaydedilemiyorsa](checkpoint.md) bunu son satır söyler.

## Adlar

KOVAN ajanı çalışan programdan tanır; Linux'ta Python betiği olan bir ajanı da. Başka bir program onu gizliyorsa siz söyleyin.

Kullandığınız KOVAN ile gelen tmux'u kullanın: `kovan doctor` yolunu **Core** yanında gösterir. Onu tırnakların arasına yazın. [Adım adım](../terminal-guide.md#bildiğiniz-terminalden-başlayın)

```sh
core="/home/siz/.local/lib/kovan/tmux"
"$core" set-option -p @kovan-agent codex
"$core" set-option -p @kovan-name reviewer
```

Kendi tmux sunucunuzda onun istemcisini kullanın. [Eski bir istemci neden `server exited unexpectedly` hatası verebilir?](../troubleshooting.md#oturum-ve-hedef-hataları)

Panelin dışından ya da bir programdan [`kovan name PIN TEXT`](../cli.md#name) aynı adı verir ve ad olamayacak bir metni reddeder.

## Neyi yapmaz?

- **Hiçbir panele yazmaz.** Tıklama ya da Enter odağı taşır, o kadar.
- **Kendiliğinden geri gelmez.** Kapattıysanız kapalıdır. `kovan open` geri getirir.
- **Tek oturumu gösterir.** Bütün sunucu için [masa](desk.md), birden çok bilgisayar için [makineler](machines.md).
- **Odak değişince başkaları da görür,** aynı oturuma bakıyorlarsa: tmux'ta etkin pencere herkes için birdir.

<!-- made by scripts/docs-graph.py -->

## İlgili sayfalar

- Üzerinde çalıştığı: [Sunucu ve oturum](server.md). Terminallerinizin sahibi olan tmux sunucusu. Pencere kapansa da onlar yaşar.
- Gösterdiği: [Ajan durumu](agent-state.md). Çalışıyor, sizi bekliyor, bitti, hazır, kapalı ya da belirsiz; her zaman nedeniyle birlikte.
- Gösterdiği: [Görev panosu](board.md). Her panele bir başlık ve bir sütun; ajanın şu anda ne yaptığından ayrı.
- Götürdüğü: [Sizi bekleyenler](attention.md). Şu anda size kimin ihtiyacı var, tek listede; ve bu olana kadar bekleyen bir komut.

| | |
| --- | --- |
| **Komutlar** | [`kovan open`](../cli.md#open) · [`kovan next`](../cli.md#next) · [`kovan list`](../cli.md#list) · [`kovan name`](../cli.md#name) |
| **Ayarlar** | [`NO_COLOR`](../settings.md) |
| **Panel seçenekleri** | [`@kovan-sidebar`](../settings.md#panel-seçenekleri) · [`@kovan-sidebar-pid`](../settings.md#panel-seçenekleri) · [`@kovan-name`](../settings.md#panel-seçenekleri) · [`@kovan-window-sidebar`](../settings.md#panel-seçenekleri) · [`@kovan-sidebar-width`](../settings.md#panel-seçenekleri) |
| **Daha derine** | [Terminal rehberi](../terminal-guide.md) · [Klavye](../keyboard.md) |
| **Kodda** | [`src/sidebar.rs`](../../../src/sidebar.rs) · [`src/detect/memory.rs`](../../../src/detect/memory.rs) · [`src/rail.rs`](../../../src/rail.rs) · [`src/watch.rs`](../../../src/watch.rs) · [`src/zoom.rs`](../../../src/zoom.rs) · [`src/raw.rs`](../../../src/raw.rs) · [`src/mux/workspace/lonely.rs`](../../../src/mux/workspace/lonely.rs) · [`src/mux/name.rs`](../../../src/mux/name.rs) |
| **Kanıtlayan testler** | [`experience.py`](../../../tests/experience.py) · [`terminal_gone.py`](../../../tests/terminal_gone.py) · [`sidebar_hint.rs`](../../../tests/sidebar_hint.rs) · [`sidebar_race.sh`](../../../tests/sidebar_race.sh) · [`window_sidebar.sh`](../../../tests/window_sidebar.sh) · [`moved_sidebar.sh`](../../../tests/moved_sidebar.sh) · [`open_all.sh`](../../../tests/open_all.sh) · [`lonely_sidebar.sh`](../../../tests/lonely_sidebar.sh) · [`pane_name.sh`](../../../tests/pane_name.sh) |

[KOVAN haritası](README.md)

<!-- end -->
