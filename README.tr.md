<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Anthill Tasks</h1>

Projenizin komutlarını çalıştırır, girdisi değişmeyen görevleri atlar, kalanları paralel yürütür.

[Web sitesi](https://anthill-tasks.nafru.com/) | [İndirme](https://github.com/0furkancolak/anthill-tasks/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/0furkancolak/anthill-tasks)](https://github.com/0furkancolak/anthill-tasks/releases/latest)
[![CI](https://github.com/0furkancolak/anthill-tasks/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/anthill-tasks/actions/workflows/ci.yml)
[![Lisans](https://img.shields.io/badge/Lisans-Apache--2.0-blue)](LICENSE)

</div>

![Anthill Tasks hangi görevlerin neden çalışacağını açıklıyor, yalnızca değişenleri çalıştırıyor ve bağımlılıkları diyagram olarak yazıyor](docs/ekran.png)

## Neden

Projenizde birkaç adım var: derleme, sıkıştırma, belge üretme, test. Bir betikte toplandıklarında hepsi her seferinde baştan çalışıyor. `make` ise dosya tarihine baktığı için git'te dal değiştirince, aslında hiçbir şey değişmediği halde aynı iş tekrarlanıyor.

Anthill Tasks dosyaların içeriğini karşılaştırır. Girdileri, komutları ve bağımlılıkları aynı olan görev atlanır, birbirini beklemeyen görevler aynı anda çalışır.

## Özellikler

- **Nedenini söyler.** `--dry-run` hiçbir şey çalıştırmadan, her görevin neden çalışacağını ya da atlanacağını açıklar.
- **Hataları baştan bulur.** Döngüler, bilinmeyen alanlar ve aynı çıktıyı yazan iki görev, hiçbir şey başlamadan hata olarak bildirilir.
- **Yarım kalan işi yineler.** Başarısız olan, süresi dolan veya yarıda kesilen görev hiçbir zaman güncel sayılmaz.
- **Geride süreç bırakmaz.** Ctrl+C ya da kapanan terminal, görevlerin alt süreçlerini de sonlandırır.
- **Dosyalarınızı izler.** `--watch` bir girdi değişince yalnızca etkilenen görevleri yeniden çalıştırır.
- **Çıktıları geri getirir.** İsteğe bağlı yerel önbellek, eski bir girdiye döndüğünüzde çıktıyı geri yükler.
- **Projeyle birlikte büyür.** `--set` ile değişkenler, alt dizinler için görev dosyaları, yeniden denemeler, süre sınırları ve tek bir sisteme özel görevler.
- **Programlar da okuyabilir.** `--json` her olayı bir JSON satırı olarak yazar, `--graph` Mermaid veya DOT diyagramı üretir.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile:

```sh
brew install 0furkancolak/tap/anthill-tasks
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install anthill-tasks
```

**Kurulum dosyaları ve arşivler** [son sürümün sayfasındadır](https://github.com/0furkancolak/anthill-tasks/releases/latest):

| Sistem | Dosya |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, yalnızca sizin kullanıcınız için kurar ve programı `PATH` değerine ekler, ya da `.zip` |
| Debian ve Ubuntu (x86_64) | `.deb` |
| Diğer Linux sistemleri (x86_64) | `.tar.gz` |
| macOS (Apple Silicon ve Intel) | `.zip` |

Mac paketi imzalı ve Apple onaylıdır. Windows dosyaları imzasızdır, elle indirdiğiniz dosyayı ilk açışınızda Windows uyarır. İndirdiğiniz dosyanın bozulmadığını aynı sayfadaki `SHA256SUMS` ile denetleyebilirsiniz.

**Kaynaktan** kurmak için Rust 1.89 veya yenisi gerekir:

```sh
git clone https://github.com/0furkancolak/anthill-tasks
cd anthill-tasks
cargo install --locked --path .
```

## Hızlı başlangıç

Görevler `tasks.toml` adlı dosyada anlatılır. `anthill-tasks --init` çalışan bir örnek yazar. macOS ve Linux'ta örnek şudur:

```toml
[vars]
name = "world"

[tasks.greeting]
description = "Writes a greeting"
outputs = ["build/greeting.txt"]
vars = ["name"]
commands = ['mkdir -p build', 'echo "Hello, $name" > build/greeting.txt']

[tasks.show]
description = "Shows the greeting, every time"
inputs = ["build/greeting.txt"]
deps = ["greeting"]
always = true
commands = ["cat build/greeting.txt"]
```

```sh
anthill-tasks --init                   # örnek bir tasks.toml yazar
anthill-tasks                          # güncel olmayan her şeyi çalıştırır
anthill-tasks show --set name=Ada      # aynı görevi başka bir değerle çalıştırır
anthill-tasks --dry-run                # neyin neden çalışacağını gösterir
anthill-tasks --watch                  # her değişiklikte yeniden çalışır, Ctrl+C ile durur
```

Komutlar `sh` ile, Windows'ta ise söz dizimi farklı olan `cmd` ile çalışır. Kayıtlar görev dosyasının yanındaki `.anthill-tasks` dizinindedir, git bu dizini ayar gerekmeden yok sayar. `build/` gibi kendi çıktılarınızı `.gitignore` dosyanıza eklemeniz gerekir.

## Sınırlar

- **Yalnızca görevde yazılanlar izlenir.** Listede olmayan bir dosya, yazılmamış bir ortam değişkeni ya da yeni bir derleyici sürümü görevi yeniden çalıştırmaz.
- Başka bir görevin çıktısını okuyan görev onu `deps` içinde saymalıdır. Eksik kayıt için uyarı yalnızca `inputs` ve `outputs` bunu gösteriyorsa yazılır.
- Arka plandaki süreçler görevle birlikte sonlandırılır, bu yüzden bir görevle kalıcı sunucu başlatılamaz.
- Bir dizinde aynı anda tek çalıştırma olabilir, `--watch` de bir çalıştırma sayılır.
- Çıktı önbelleği yereldir, uzak önbellek yoktur.
- Kısa ve tahmin edilebilir bir `env` değeri kayıttaki özetinden bulunabilir. Windows'ta proje kullanıcı klasörünüzün dışındaysa kayıtları başka kullanıcılar okuyabilir.
- Yollar yazıldığı gibi karşılaştırılır. `build/a` ile `Build/A` çoğu Mac ve Windows diskinde aynı dosyadır, ama bu fark edilmez.
- **Windows'ta henüz elle kullanılmadı.** Testler orada GitHub'ın Windows Server 2022 makinesinde koşar. Mac paketinin Intel bölümü Rosetta ile denendi, gerçek bir Intel Mac'te denenmedi.

Her sistemde nelerin denenmediği de [tam listededir](docs/usage.tr.md#sınırlar).

## Belgeler

- [Kullanım kılavuzu](docs/usage.tr.md): bütün seçenekler ve görev alanları, değişkenler, dahil edilen dosyalar, çıktı önbelleği, Windows, JSON olayları, nasıl çalıştığı ve sınırların tam listesi.
- [Değişiklikler](CHANGELOG.md) (İngilizce)
- [Güvenlik](SECURITY.md) (İngilizce)

## Katkı

Hataları ve önerilerinizi [issue](https://github.com/0furkancolak/anthill-tasks/issues) olarak yazabilirsiniz. Değişiklik göndermeden önce `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` ve `cargo test --locked` komutlarının temiz geçmesi beklenir. Güvenlik sorunları herkese açık bir issue olarak yazılmamalıdır, nasıl özel olarak bildirileceği [SECURITY.md](SECURITY.md) dosyasındadır.

## Destek

Anthill Tasks ücretsizdir. İşinize yarıyorsa [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz, olmasanız da bütün özellikler ücretsiz kalır.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.

Geliştiren: [Nafru](https://nafru.com). Diğer konular için [iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.
