[KOVAN](../../README.tr.md) / [Komutlar](cli.md) / [Harita](wiki/worktrees.md) / [English](../worktrees.md)

# Kendi çalışma ağacında bir ajan

Aynı klasördeki iki ajan birbirinin dosyalarının üstüne yazabilir. git'in buna bir çözümü var: *çalışma ağacı* (worktree). Bu, aynı depodan gelen, kendi dosyaları ve kendi dalı olan ikinci bir klasördür. KOVAN bir ajan için böyle bir ağaç açabilir, açtıklarını gösterir ve içinde kaybolacak bir şey yoksa kaldırır.

**Siz açana kadar kapalıdır.** Bir kez, bir terminalde açarsınız:

```bash
kovan settings worktrees use
```

Bunu başka kimin yasaklayabileceği [anahtarlar](cli.md#ayarlar) bölümünde yazar. Yasak olduğunda da ağaçları listeleyebilir ve kaldırabilirsiniz.

## Bir ajanı orada başlatın

```bash
kovan launch claude ~/code/shop 'Giriş sayfasını düzelt' --worktree
kovan launch claude ~/code/shop 'Giriş sayfasını düzelt' --worktree giris
```

Adı siz verirsiniz ya da ad görevden çıkar; görev yoksa `--session` değerinden ya da ajandan gelir. En çok 40 karakterdir: `a-z`, `0-9` ve `-`. Hiçbir şey yapılmadan önce klasörün nerede duracağını, dalın adını, hangi commit'ten başladığını, dosyaların ne kadar yer tuttuğunu ve nelerin oraya gitmeyeceğini okursunuz. Enter ağacı açar ve ajanı orada başlatır.

- Klasör, ev klasörünüzdeki `.local/share/kovan/worktrees/DEPO-xxxxxxxx/AD` yolundadır. Dal `kovan/AD` adını alır.
- Deponun kökünün altındaki bir klasörü verirseniz ajan yeni ağaçta da aynı klasörde başlar.
- Dosyalarınız, index'iniz ve stash'iniz olduğu gibi kalır. Deponuza yalnızca dal ve git'in bu ağaç için tuttuğu kendi klasörü eklenir.
- Bir betik `--yes --wait --json` ile ağaç açtırabilir. Yanıttaki `worktree` alanında `name`, `path`, `branch`, `base` ve `links` bulunur.

**Oraya gitmeyenler:** commit edilmemiş değişiklikler, yeni dosyalar, git'in yok saydığı her şey (`node_modules`, `.env`, derleme çıktıları; ağır bir klasörün yerine [bir bağlantı](#ağır-klasörler-için-bağlantı) konabilir), ajanın `.claude/settings.local.json` gibi yerel ayarları ve deponuzun üstündeki klasörlerde duranlar, örneğin bir `CLAUDE.md`. Ajan klasöre güvenip güvenemeyeceğini yeniden sorabilir.

KOVAN ağacı açarken **hiçbir kanca (hook) ve filtre çalışmaz.** Git LFS dosyası küçük işaretçisi olarak gelir.

**Ajanın git'i kendi ağacında kalır.** `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE` ve benzerleri ajanın ortamından çıkarılır. git'e `GIT_CONFIG_*` ile verdiğiniz ayarlar kalır.

KOVAN şu durumlarda ağaç açmaz ve nedenini söyler: çıplak (bare) depo, alt modüllü (submodule) depo, kısmi klon (partial clone), seyrek checkout (sparse checkout), hiç commit'i olmayan depo, yarıda duran bir merge ya da rebase, başka bir hesaba ait depo ve zaten kullanılan bir ad.

## Ağır klasörler için bağlantı

Yeni bir ağaçta `node_modules` ve `.venv` yoktur; onları yeniden doldurmak zaman ve yer ister. KOVAN oraya, sizde zaten duran klasöre giden bir bağlantı koyabilir. Bunun ayrı bir anahtarı vardır ve siz açana kadar yasaktır:

```bash
kovan settings links use
kovan launch claude ~/code/shop 'Giriş sayfasını düzelt' --worktree --link node_modules
```

Her klasörün adını deponun kökünden başlayarak siz verirsiniz. KOVAN'ın kendiliğinden bağladığı bir klasör yoktur.

**Bağlanan klasör, iki adı olan TEK bir klasördür.** Ajan orada ne yaparsa sizinkine yapar: `npm install` onu değiştirir, `npm ci` önce onu boşaltır. Sonunda eğik çizgi olan `rm -r node_modules/` onu geri dönüşü olmadan boşaltır. Bağlanmış bir `.venv` içinden `pip install -e .` çalıştırılırsa sizin klasörünüzdeki Python da ajanın kodunu kullanır. Paketleri değiştiren bir görevde bağlantı vermeyin.

**Akılda tutulacak kural: başkalarının yazdığı, sizin yalnızca kurduğunuz şeyi bağlayın; bir derlemenin yazdığı hiçbir şeyi bağlamayın.**

Ağaç kaldırılınca bağlantı da kalkar, gösterdiği klasör ise yerinde kalır. O sırada bağlantının yerinde başka bir şey duruyorsa ağaç kalır ve bunu söyler.

KOVAN şu durumlarda bağlantı koymaz ve nedenini söyler:

- git klasördeki dosyaları biliyorsa ya da o adda bir bağlantıyı yok saymayacaksa. Eğik çizgili `node_modules/` kuralı yalnızca klasörler içindir: git bağlantıyı yeni bir dosya sanır, ajan da onu commit edebilir. Commit edilmiş bir `.gitignore` dosyasındaki ya da `.git/info/exclude` içindeki `/node_modules` satırı bunu çözer;
- klasör sizin çalışma klasörünüze geri dönüyorsa: npm'in workspace'i, `-e` ile kurulmuş bir Python paketi ya da PHP composer'ın `vendor` klasörü böyledir. Ajan o zaman kendi kodunu değil sizinkini sınardı. KOVAN ilk iki düzeye ve Python'un `site-packages` içine yazdıklarına bakar, daha derine bakmaz. Projeyi kendisinin iki klasör üstünde arayan bir Node paketi sizin klasörünüzü bulur; KOVAN bunu göremez;
- cargo ya da CMake derleme çıktısını orada tutuyorsa (`target`, `build`). Bu araçlar dosyaların saatine bakar: ajan derledikten sonra kendi klasörünüzdeki `cargo run` ajanın programını başlatır ve hiçbir şey söylemez. Aynısı `make` ve başka araçlar için de geçerlidir; KOVAN hepsini tanımaz. Paketleri bağlayın, derleme sonuçlarını bağlamayın;
- içinde, iki düzeye kadar, ayrı bir depo duruyorsa;
- klasörün kendisi bir bağlantıysa ya da ona giden yolda bir bağlantı varsa;
- klasör `.git` ise ya da adı `.env` gibi bir anahtarı veya parolayı andırıyorsa;
- içinde KOVAN'ın çalışma ağaçları için kullandığı klasör varsa.

## Ağaçları görün

```bash
kovan worktrees
kovan worktrees --all
```

İlki içinde bulunduğunuz deponun ağaçlarını, ikincisi hangi depodan olursa olsun KOVAN'ın açtığı bütün ağaçları gösterir.

Listeyi git tutar; KOVAN ayrı bir liste tutmaz. `--json` çıktısında `version`, `worktrees` ve `without_repository` bulunur. Her ağacın `name`, `path`, `repository`, `branch`, `state` (`ready`, `not_finished`, `locked`, `gone` ya da `not_kovan`) ve `by_kovan` alanları vardır. Deposu başka yere taşınmış bir ağacın adı yazılır ve ona dokunulmaz.

## Birini kaldırın

```bash
kovan worktrees remove giris
```

**Dal, üstündeki bütün commit'lerle birlikte kalır.** KOVAN hiçbir dalı silmez ve hiçbir şeyi zorla kaldırmaz. Yalnızca kendi açtığını kaldırır.

Önce bakar ve git'in bildiği her dosyayı okur. Şunlardan biri varsa ağaç yerinde kalır; nedenini ve adları okursunuz:

- değişmiş, yeni ya da bir işaretle git'ten gizlenmiş bir şey (`skip-worktree`, `assume-unchanged`),
- diskteki hâli git'in sakladığından farklı olan, filtreli bir dosya; örneğin sonuçları ayıklanan bir notebook,
- yarıda kalmış bir rebase, merge ya da benzeri,
- klasörlerinden birinde ayrı bir depo,
- içinde çalışan bir program ya da başkasının koyduğu bir kilit.

İki şey yalnızca adını verirseniz silinir:

| Seçenek | Neye izin verir |
| --- | --- |
| `--drop PATH` | PATH'teki ve altındaki, git'in yok saydığı dosyalar; örneğin `--drop node_modules`. Başka hiçbir yerde yokturlar ve geri gelmezler |
| `--drop-commits` | Hiçbir dalda olmayan commit'ler; örneğin ayrık (detached) bir HEAD'de yapılanlar |

Sonra nelerin gideceğini gösterir ve sorar. Bir betikte `--yes` bu soruyu yanıtlar. `--drop` ile verilen yolun altında adı bir anahtarı ya da parolayı andıran bir dosya varsa veya orada bir depo duruyorsa `--yes` yetmez: bunun için terminal başında bir insan gerekir. Çıkış kodu 4, kimsenin evet demediğini ve hiçbir şeyin kaldırılmadığını bildirir.

Bir çökme ya da dolan disk yüzünden yarıda kesilen başlangıç, listede `not finished` olarak görünür. Onu da aynı komut kaldırır.

## KOVAN'ın sizin yerinize yapamayacakları

- Ajanı içeride tutmaz. Ajan sizin haklarınızla çalışır: klasöründen çıkabilir ve `git worktree` komutunu kendisi yazabilir.
- Yalnızca sizin hesabınızın, o anki klasörü ağacın içinde olan programlarını görür. Başka yerde başlatılmış ve ağaçtan bir dosyayı açık tutan bir düzenleyici görünmez.
- Son bakışla kaldırma arasında kısa bir an vardır. O anda oluşan ve git'in yok saydığı bir dosya da ağaçla birlikte gider.
- Kabuğunuzda etkin olan Python ortamı ajanla birlikte gelir (`VIRTUAL_ENV`, `PYTHONPATH`). Projeniz o ortama "editable" olarak kuruluysa ağaçtaki testler eski klasörünüzle çalışır. KOVAN'ı bu ortamın etkin olmadığı bir kabuktan başlatın.
- İki çalışma ağacı dosyaları ayırır; portları, veritabanlarını ve hesapları ayırmaz.
