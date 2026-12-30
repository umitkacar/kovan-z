# Sundial · unsigned example

One local Python program reports its name and capabilities. It stores no records.
The ZIP contains a manifest with SHA-256 values and no signature. Only compare it
with a checkout you trust independently. The checker rebuilds the example and
compares every byte without running the downloaded program.

On Ubuntu 24.04 with Python 3, from the repository root, use the following
commands. Skip the first one if you already have the ZIP. The last command
requires a new, unused directory named `mesh-sundial` in your home.

```sh
python3 -ISB examples/mesh-sundial/build.py build mesh-sundial-1.0.0.zip
python3 -ISB examples/mesh-sundial/build.py check mesh-sundial-1.0.0.zip
python3 -ISB examples/mesh-sundial/build.py prepare mesh-sundial-1.0.0.zip
```

The command `kovan modules add` must appear in `kovan --help`. Version
0.9.0-alpha.20 only reads a list. See [manual registration](https://github.com/umitkacar/kovan-z/blob/main/docs/modules.md)
for that version. A newer build with the command accepts the inner program.

```sh
kovan modules add "$HOME/mesh-sundial/active/mesh-sundial.pyz"
kovan modules --json
```

Compare the program digest with the second line of the check. Confirm in your
own terminal. The new entry starts disabled. Review the source before choosing
`kovan modules on mesh-sundial`. Each check then runs it with your account's
rights. To stop it, use `kovan modules off mesh-sundial` and then
`kovan modules forget mesh-sundial`. The program and the empty data folder
remain. This example has one release and no automatic updates. Keep a backup
before changing a real module. Do not replace a running program.

## Güneş saati · imzasız örnek

Bu program yalnızca kendini tanıtır. Kayıt tutmaz. ZIP imzasızdır. Üstteki
komutları güvendiğiniz kaynak kopyasının kökünde çalıştırın. ZIP elinizdeyse
ilk satırı atlayın. İkinci satır arşivi yeniden oluşturup bütün baytları
karşılaştırır. Yayımcı kimliğini doğrulamaz. Üçüncü satır, ev klasörünüzde
henüz bulunmayan `mesh-sundial` klasörünü ve içeriğini hazırlar.

`kovan --help` içinde `kovan modules add` varsa ikinci komut grubunu kullanın.
0.9.0-alpha.20 yalnızca listeyi okur. Bu sürüm için
[elle kayıt kılavuzuna](https://github.com/umitkacar/kovan-z/blob/main/docs/tr/modules.md) bakın. Arşivin içindeki
programın özetini denetimin ikinci satırıyla karşılaştırıp kendi terminalinizde
onaylayın. Kayıt kapalı başlar. Açtığınızda program sizin yetkilerinizle çalışır.
Kapatıp listeden çıkardığınızda program ve veri klasörü kalır. Bu örneğin tek
sürümü vardır. Kendiliğinden güncellenmez.
