# Çalışma ağaçları

**Tek bir ajana ait bir klasör ve bir dal (branch).** Aynı klasördeki iki ajan birbirinin dosyalarının üstüne yazabilir. git'in çalışma ağacında (worktree) her birinin, aynı depodan gelen kendi dosyaları olur.

## Deneyin

Siz açana kadar kapalıdır. Bir kez, bir terminalde açarsınız:

```sh
kovan settings worktrees use
kovan launch claude "$PWD" "Giriş sayfasını düzelt" --worktree giris
```

Klasörün nerede duracağını, dalın adını ve nelerin oraya gitmeyeceğini okursunuz. **Enter** ağacı açar ve ajanı orada başlatır.

```sh
kovan worktrees
kovan worktrees remove giris
```

## Birini kaldırmak

Dal, üstündeki bütün commit'lerle birlikte kalır. KOVAN bir klasörü kaldırmadan önce git'in bildiği her dosyayı okur. Bir şey kaybolacaksa klasör yerinde kalır ve bunun ne olduğunu okursunuz: bir değişiklik, yeni bir dosya, içinde çalışan bir program. git'in yok saydığı dosyalar yalnızca `--drop` ile adını verirseniz silinir.

## Neyi yapmaz?

- **Ajanı içeride tutmaz.** Ajan sizin haklarınızla çalışır ve klasöründen çıkabilir.
- **git'in bilmediği hiçbir şeyi getirmez:** `node_modules`, `.env` ve commit edilmemiş değişiklikler oraya gitmez.
- **Kanca (hook) ve filtre çalıştırmaz.** Git LFS dosyası yalnızca işaretçi olarak gelir.
- **Dal silmez ve hiçbir şeyi zorla kaldırmaz.**
- **Dosyaları ayırır; portları, veritabanlarını ve hesapları ayırmaz.**

<!-- made by scripts/docs-graph.py -->

## İlgili sayfalar

- Parçası olduğu: [Başlatma](launch.md). Bir klasörde, bir görevle yeni ajan. Bir şey başlamadan önce hepsini görürsünüz.
- Götürdüğü: [İnceleme](review.md). Değişikliği terminalde okuyun, pull request'i açın, yorumları ajana ulaştırın.

| | |
| --- | --- |
| **Komutlar** | [`kovan worktrees`](../cli.md) |
| **Daha derine** | [Kendi çalışma ağacında bir ajan](../worktrees.md) |
| **Kodda** | [`src/worktree.rs`](../../../src/worktree.rs) · [`src/worktree/make.rs`](../../../src/worktree/make.rs) · [`src/worktree/away.rs`](../../../src/worktree/away.rs) · [`src/worktree/links.rs`](../../../src/worktree/links.rs) · [`src/worktree/tests.rs`](../../../src/worktree/tests.rs) · [`src/mux/worktrees.rs`](../../../src/mux/worktrees.rs) |
| **Kanıtlayan testler** | [`worktrees.rs`](../../../tests/worktrees.rs) |

[KOVAN haritası](README.md)

<!-- end -->
