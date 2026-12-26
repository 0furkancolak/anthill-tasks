<p align="center"><img src="assets/logo/logo.svg" width="160" alt="anthill-tasks logosu"></p>

# anthill-tasks

[English](README.en.md)

Değişmeyen işi atlar, kalanı paralel yürütür (küçük make). Görevler bir TOML dosyasında durur. Her görevin girdileri, çıktıları, bağımlılıkları ve komutları vardır.

- Girdileri, komutları ve bağımlılıkları değişmemiş, çıktıları da yerinde olan görev atlanır.
- Birbirine bağlı olmayan görevler aynı anda çalışır.
- Bağımlılık döngüsü hiçbir şey çalışmadan yakalanır.
- `--keep-going` hatadan sonra bağımsız görevleri sürdürür, özet hangi görevin ne kadar sürdüğünü gösterir.
- `--dry-run` her görevin neden çalışacağını ya da atlanacağını açıklar.
- `--watch` girdiler değiştikçe yalnızca etkilenen görevleri yeniden çalıştırır.
- Terminalde çalışan görevler ve süreleri canlı görünür. Başka programlar için `--json` çıktısı vardır.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/anthill-tasks
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install anthill-tasks
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/anthill-tasks/releases/latest): Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

**Paketten:** Releases sayfasından sisteminize uygun arşivi ve `SHA256SUMS` dosyasını indirebilirsiniz. macOS (Apple Silicon ve Intel), Linux (x86_64) ve Windows (x86_64) için paket vardır. Arşivi açtıktan sonra programı `PATH` içindeki bir dizine kopyalayabilirsiniz:

```sh
mkdir -p ~/.local/bin
cp anthill-tasks-*/anthill-tasks ~/.local/bin/
```

Mac paketi imzalı ve Apple onaylıdır. Windows paketi imzasızdır, elle indirilirse Windows ilk açılışta uyarır.

**Kaynaktan:** Rust 1.89 veya üstü gerekir. Repo dizininde şu komutu kullanabilirsiniz:

```sh
cargo install --locked --path .
```

## Çalıştırma örneği

Reponun [example](example) dizininde denemeye hazır küçük bir proje var. Komutları `sh` içindir, Windows'ta çalışmaz; orada `anthill-tasks --init` ile başlayabilirsiniz:

```toml
[tasks.header]
description = "Wraps the title in a heading"
inputs = ["title.txt"]
outputs = ["build/header.html"]
commands = ["mkdir -p build", "sed 's|.*|<h1>&</h1>|' title.txt > build/header.html"]

[tasks.body]
description = "Turns every page into a paragraph"
inputs = ["pages/**/*.txt"]
outputs = ["build/body.html"]
commands = ["mkdir -p build", "cat pages/*.txt | sed 's|.*|<p>&</p>|' > build/body.html"]
timeout_secs = 30

[tasks.footer]
description = "Writes the author, taken from SITE_AUTHOR"
outputs = ["build/footer.html"]
env = ["SITE_AUTHOR"]
commands = ["mkdir -p build", "echo \"<footer>${SITE_AUTHOR:-anonymous}</footer>\" > build/footer.html"]

[tasks.site]
description = "Joins the parts into one page"
inputs = ["build/header.html", "build/body.html", "build/footer.html"]
outputs = ["build/index.html"]
deps = ["header", "body", "footer"]
commands = ["cat build/header.html build/body.html build/footer.html > build/index.html"]

[tasks.check]
description = "Counts the lines of the page, every time"
inputs = ["build/index.html"]
deps = ["site"]
always = true
commands = ["wc -l build/index.html"]
```

```console
$ cd example
$ anthill-tasks --list
body    Turns every page into a paragraph
check   Counts the lines of the page, every time (needs site)
footer  Writes the author, taken from SITE_AUTHOR
header  Wraps the title in a heading
site    Joins the parts into one page (needs header, body, footer)

$ anthill-tasks
run   footer: no successful run recorded
run   header: no successful run recorded
run   body: no successful run recorded
done  footer (0.02 s)
done  header (0.02 s)
done  body (0.02 s)
run   site: no successful run recorded
done  site (0.01 s)
run   check: no successful run recorded
[check] 4 build/index.html
done  check (0.01 s)
5 ran, 0 skipped in 0.05 s
times: body 0.02 s, header 0.02 s, footer 0.02 s, site 0.01 s, check 0.01 s

$ echo "Üçüncü sayfa" > pages/3.txt
$ anthill-tasks --dry-run
run    body    input added: pages/3.txt
skip   footer  up to date
skip   header  up to date
run    site    dependency changed: body
run    check   always runs; dependency changed: site
```

Yeni bir projede `anthill-tasks --init` ile çalışır durumda bir örnek `tasks.toml` oluşturabilirsiniz. Var olan dosyanın üzerine yazılmaz.

### Seçenekler

| Kullanım | Anlamı |
| --- | --- |
| `anthill-tasks` | Bütün görevler |
| `anthill-tasks site` | Yalnızca `site` ve bağımlı oldukları |
| `-n`, `--dry-run` | Hiçbir şey çalıştırmadan ve yazmadan açıklar |
| `-w`, `--watch` | Girdiler veya görev dosyası değiştikçe yeniden çalıştırır, Ctrl+C ile biter |
| `-l`, `--list` | Görevleri açıklamaları ve bağımlılıklarıyla listeler |
| `--graph mermaid`, `--graph dot` | Bağımlılıkları diyagram metni olarak yazar. Oklar bağımlılıktan onu bekleyen göreve gider |
| `--set AD=DEĞER` | Görev dosyasındaki bir değişkene başka değer verir, birden çok kez yazılabilir |
| `-k`, `--keep-going` | Hatadan sonra, başarısız göreve bağlı olmayan görevleri sürdürür |
| `--force` | Güncel olsa da çalıştırır. `--force site` yalnızca `site` görevini zorlar, bağımlılıkları olağan kurala göre çalışır. Ad verilmezse bütün görevler zorlanır |
| `--no-cache` | Hash önbelleğini kullanmaz, bütün dosyaları baştan okur |
| `--timings` | Bütün görev sürelerini ve toplam süreyi belirleyen en uzun zinciri gösterir |
| `--json` | Metin yerine satır başına bir JSON nesnesi yazar |
| `--no-progress` | Terminalde canlı ilerleme satırlarını göstermez |
| `--init` | Örnek görev dosyası oluşturur |
| `--completions KABUK` | `bash`, `zsh` veya `fish` için tamamlama betiğini yazar |
| `-j N`, `--jobs N` | Aynı anda en çok N görev (varsayılan: işlemci sayısı) |
| `-f YOL`, `--file YOL` | Görev dosyası (varsayılan: `tasks.toml`) |

Yanlış yazılan görev adı için en yakın ad önerilir: `unknown task 'stie', did you mean 'site'?`

### Görev alanları

| Alan | Anlamı |
| --- | --- |
| `description` | `--list` çıktısında görünen tek satırlık açıklama |
| `inputs` | Dosya, dizin veya `*`, `?`, `[...]`, `**` içeren desenler |
| `outputs` | Görevin oluşturduğu dosya veya dizinler (desen değil, düz yol) |
| `deps` | Önce bitmesi gereken görevler |
| `commands` | Sırayla `sh -c` ile, Windows'ta `cmd /c` ile çalışan komutlar. Biri başarısız olursa sonraki çalışmaz |
| `env` | Değeri değişince görevi yeniden çalıştıran ortam değişkenlerinin adları |
| `always` | `true` ise görev her seferinde çalışır |
| `timeout_secs` | Görevin bütün komutları için toplam süre sınırı (isteğe bağlı) |
| `retries` | Başarısız olan veya süresi dolan görevin kaç kez daha deneneceği. Her deneme baştan başlar ve `timeout_secs` süresini yeniden alır |
| `vars` | Komutların kullandığı değişkenlerin adları, bkz. [Değişkenler](#değişkenler) |
| `only` | `"macos"`, `"linux"`, `"windows"` veya bunların listesi. Başka platformda görev atlanır, ona bağlı görevler çalışır |
| `interactive` | `true` ise komutlar terminali doğrudan kullanır, o sırada başka görev çalışmaz |
| `verify_outputs` | `true` ise elle değiştirilen çıktı fark edilir ve görev yeniden çalışır |
| `cache` | `false` ise çıktılar [çıktı önbelleğine](#çıktı-önbelleği) alınmaz |

Yollar görev dosyasının bulunduğu dizine göredir ve dışına çıkamaz. Komutlar da o dizinde çalışır. Yalnızca `deps` içeren bir görev, başka görevleri gruplamak için kullanılabilir.

### Değişkenler

```toml
[vars]
mode = "debug"

[tasks.build]
inputs = ["src/**"]
outputs = ["build/app"]
vars = ["mode"]
commands = ['./compile.sh --mode "$mode" --output build/app']
```

`anthill-tasks build --set mode=release` bu görevi başka değerle çalıştırır. Değer komut metnine eklenmez, `$mode` adlı ortam değişkeni olarak verilir. Bu yüzden içindeki `;` veya `$(...)` kabuk tarafından çalıştırılmaz. Boşluk içeren değerler için `"$mode"` biçiminde tırnak kullanmanız gerekir.

Değer değişince yalnızca o değişkeni `vars` içinde sayan görevler yeniden çalışır. Görevin saymadığı değişken komutta tanımsızdır. Bilinmeyen ad hatadır.

### Windows

Komutları Windows'un kendi kabuğu `cmd` çalıştırır, bu yüzden söz dizimi farklıdır:

```toml
[tasks.build]
inputs = ["src/**"]
outputs = ["build/app.exe"]
vars = ["mode"]
commands = ['if not exist build mkdir build', 'compile.cmd --mode "%mode%" --output build\app.exe']
```

- Değişkenler `%mode%` diye yazılır. `cmd` değeri komut metnine kendisi yerleştirdiği için `"`, `%`, `&`, `|`, `<`, `>`, `^` veya satır sonu içeren değer kabul edilmez, görev hata verir ve hiçbir şey çalışmaz. Parantez içeren değerler için `"%mode%"` biçiminde tırnak kullanmanız gerekir. Tanımsız değişken `%mode%` olarak kalır.
- `cmd` yalnızca ilk satırı okuduğu için her komut tek satır olmalıdır, birden çok satır hatadır.
- Aynı görev dosyasını her sistemde kullanmak için `only` ile sisteme özel görevler yazabilir ya da Git ile gelen `sh` programını `sh build.sh` biçiminde çağırabilirsiniz.
- `inputs` ve `outputs` içinde `/` ve `\` kullanılabilir. Program yolları her zaman `/` ile gösterir.

### Başka görev dosyaları

```toml
[include]
web = "web/tasks.toml"

[tasks.release]
deps = ["web:build"]
commands = ["./release.sh"]
```

Dahil edilen dosyanın görevleri `web:build` gibi önekli ad alır. Yolları ve komutları kendi dizinine göredir, yani aynı dosya `web/` içinde tek başına da çalışır. İki dosyada aynı adlı değişken varsa dahil eden dosyanın değeri, `--set` verilmişse o geçerli olur. Dahil edilen dosya kendi görevlerine bağımlı olabilir, üst dosyanınkilere olamaz.

### Çıktı önbelleği

```toml
[output_cache]
max_mb = 500
```

Bu bölüm ana görev dosyasında varsa görevlerin çıktıları `.anthill-tasks/outputs` içinde saklanır. Girdiler daha önce görülmüş bir hale dönünce (dal değiştirmek gibi) veya çıktı silinince komutlar çalışmaz, çıktı geri kopyalanır ve satır `cache` ile başlar. Sınır aşılınca en uzun süredir kullanılmayanlar önbellekten silinir. `always` görevleri ve `--force` ile zorlananlar önbellekten alınmaz.

Geri yükleme hiçbir dosyayı silmez. Çıktı dizininde önbelleğin bilmediği bir dosya varsa geri yüklemek yerine görev çalıştırılır. Görevin çıktısının dışında yaptığı işler (sunucuya yükleme gibi) geri yüklemede tekrarlanmaz. Böyle görevlere `cache = false` yazabilirsiniz.

### İzleme

`--watch` önce olağan biçimde çalışır, sonra seçilen görevlerin girdilerini ve görev dosyalarını izler. Değişiklik durulunca yeni tur başlar. Hatalı görev veya bozuk görev dosyası izlemeyi bitirmez, düzeltmeniz beklenir. Görevlerin çıktıları izlenmez, bu yüzden kendi kendini tetiklemez. `--force` yalnızca ilk turda geçerlidir.

### Canlı ilerleme

Çalışma 0,3 saniyeden uzun sürerse terminalin altında çalışan görevler görünür, bitince silinir:

```text
run   assets: no successful run recorded
run   build: no successful run recorded
[build] compiling
0/3 done, 2 running  1.40 s
  assets  1.40 s
  build  1.40 s
```

Çıktı terminale gitmiyorsa, `--json` veya `--no-progress` verildiyse gösterilmez.

### JSON olayları

`--json` ile her satır `event` alanı olan bir nesnedir:

| `event` | Alanlar |
| --- | --- |
| `task_started` | `task`, `reasons` |
| `output` | `task`, `line` |
| `task_retried` | `task`, `error`, `attempt`, `attempts` |
| `task_finished` | `task`, `seconds` |
| `task_failed` | `task`, `error`, `seconds` |
| `task_skipped`, `task_restored` | `task`, `reason` |
| `run_finished` | `ran`, `skipped`, `restored`, `failed`, `not_finished`, `times`, `critical_path`, `seconds`, `interrupted_by` |
| `warning`, `error` | `message` |
| `task_planned` (`--dry-run`) | `task`, `verdict`, `explanation` |
| `task_listed` (`--list`) | `task`, `description`, `needs`, `only` |
| `watching`, `files_changed` (`--watch`) | `files` |

Hiçbir görev başlamadan bulunan hatalar (bozuk görev dosyası gibi) düz metin olarak stderr'e yazılır ve çıkış kodu 2 olur. `--graph`, `--init` ve `--completions` her zaman kendi metnini yazar.

### Kabuk tamamlama

Seçenekler ve o dizindeki görev adları tamamlanır.

- **zsh** (macOS varsayılanı): `~/.zshrc` içinde `compinit` satırından sonra `source <(anthill-tasks --completions zsh)`
- **bash:** `~/.bashrc` içine `eval "$(anthill-tasks --completions bash)"`. macOS'un Terminal uygulaması bash için `~/.bash_profile` dosyasını okur, satırı orada kullanabilirsiniz. macOS ile gelen bash 3.2 yeterlidir.
- **fish:** `anthill-tasks --completions fish > ~/.config/fish/completions/anthill-tasks.fish`

### Çıkış kodları

| Kod | Anlamı |
| --- | --- |
| 0 | Her şey güncel veya `--dry-run` engel görmedi |
| 1 | Bir görev başarısız oldu veya `--dry-run` başarısız olacağını gördü |
| 2 | Hatalı kullanım, bozuk görev dosyası veya kayıt dosyası hatası |
| 129, 130, 131, 143 | SIGHUP, SIGINT (Ctrl+C), SIGQUIT veya SIGTERM ile durduruldu |
| 130, 149 (Windows) | Ctrl+C veya Ctrl+Break ile durduruldu |

## Nasıl çalışır

1. Dosya okunur ve doğrulanır. Bilinmeyen alan, bilinmeyen bağımlılık, döngü ve iki görevin çakışan çıktıları hatadır.
2. Sırası gelen görevin komutlarının, girdi dosyalarının, `env` ve `vars` değerlerinin ve bağımlılıklarının SHA-256 özeti alınır, son başarılı çalışmanın kaydıyla karşılaştırılır. Dosyanın tarihi değişse de içeriği aynıysa görev atlanır.
3. Fark varsa veya bir çıktı eksikse görevin eski kaydı **önce silinir**, sonra komutlar çalışır. Yeni kayıt ancak bütün komutlar başarılı olup çıktılar oluşunca yazılır. Bu yüzden başarısız olan, süresi dolan veya yarıda kesilen görev güncel sayılmaz.
4. Bir görev başarısız olunca, `--keep-going` verilmediyse, yenisi başlatılmaz. O sırada çalışanlar bitirilir ve başarılı olanlar kaydedilir.

Kayıtlar görev dosyasının yanındaki `.anthill-tasks/state.toml` içindedir. Dizinin içine `*` yazan bir `.gitignore` konur, bu yüzden git ve `.gitignore` kurallarına uyan dosya izleyiciler onu görmez. Kendi yazdığınız bir `.gitignore` varsa değiştirilmez. Dizini silerseniz her görev bir kez yeniden çalışır.

Görevlerin çıktıları (`dist/`, `build/` gibi) bu kapsamda değildir, onları projenizin `.gitignore` dosyasına sizin eklemeniz gerekir. Eklemezseniz programı bir dosya izleyiciyle çalıştırdığınızda her çıktı yeni bir çalıştırma başlatabilir.

**Bağımlılıklar.** Bir bağımlılığın girdisi veya komutu değişirse ona bağlı görevler de çalışır. Bağımlılık yalnızca silinen çıktısını yeniden üretir ve sonuç aynı çıkarsa bağlı görevler atlanır. Sonuç önceden bilinemediği için `--dry-run` bu durumda `maybe` yazar. Girdisi bulunamayan görev `error`, ona bağlı olduğu için sırası gelmeyecek görev `block` satırıyla gösterilir.

**Hash önbelleği.** Büyük projelerde her dosyayı yeniden okumamak için hash değerleri `.anthill-tasks/hashes` dosyasında saklanır. Saklanan değer yalnızca dosyanın boyutu, değişme zamanları (mtime ve ctime) ve inode numarası aynıysa kullanılır. Son 3 saniye içinde değişmiş dosyalar önbelleğe alınmaz, bu yüzden aynı saniyede art arda yapılan değişiklikler kaçmaz. Güncel bir projede ölçülen süreler (Linux, dosyalar bellekte, 7 çalıştırmanın ortancası):

| Girdi | Önbelleksiz | Önbellekle |
| --- | --- | --- |
| 500 MB tek dosya | 0,345 sn | 0,002 sn |
| 4 KB'lık 20.000 dosya | 0,219 sn | 0,094 sn |

**Ortam değişkenleri.** `env` içindeki değerler ekrana yazılmaz, kayda yalnızca SHA-256 özetleri girer ve kayıt dosyasını yalnızca sahibi okuyabilir. Tanımsız değişken ile boş değişken farklı sayılır. Görevin kendi komutu değeri yazdırırsa program bunu gizlemez.

**Eksik `deps` uyarısı.** Bir görev başka bir görevin çıktısını okuyor ama onu doğrudan ya da dolaylı olarak `deps` içinde saymıyorsa uyarı yazılır. Uyarı çalışmayı durdurmaz.

**Süreçler.** Her komut kendi süreç grubunda çalışır. Süre dolunca veya Ctrl+C gelince gruba SIGTERM, 2 saniye sonra hâlâ yaşayan varsa SIGKILL gönderilir. Komut normal bittiğinde arkada bıraktığı süreçler de kapatılır, yani görevle kalıcı bir sunucu başlatılamaz. Windows'ta süreç grubunun yerini iş nesnesi (job object) alır: SIGTERM yerine gruba Ctrl+Break gider, 2 saniye sonra kalan bütün süreçler sonlandırılır. Etkileşimli görev beklenmeden sonlandırılır.

**Çıktı.** Bir görevin yazdığı her şey, hata çıktısı (stderr) dahil, yazıldığı sırayla ve başında görevin adıyla **stdout**'a gider. stderr'e yalnızca programın kendi hata ve uyarıları yazılır. İki akış ayrı tutulsaydı satırların sırası korunamazdı.

**Etkileşimli görevler.** `interactive = true` olan görev, öteki hazır görevler bitince tek başına çalışır ve klavyeyi, renkleri, ekranı doğrudan kullanır. Çıktısının başına görev adı yazılmaz. Ctrl+C yalnızca göreve gider ve görev başarısız sayılır. Ctrl+Z görevi durdurmaz.

**Değiştirilen çıktılar.** `verify_outputs = true` her kontrolde çıktıların özetini de hesaplar. Bu sürümden önce yazılmış kayıtlarda çıktı özeti olmayabilir, o durumda görev bir kez yeniden çalışır.

## Sınırlar

- macOS'ta yalnızca macOS 27.3, Apple M4 üzerinde denendi: testlerin tamamı, bu belgedeki örnek proje, `--init` ve `--watch`, Ctrl+C, SIGTERM ve kapanan terminalden sonra süreç kalmadığı, `vi` açan etkileşimli görev, canlı ilerleme, zsh ile bash 3.2 ve 5.3 tamamlaması. Fish tamamlaması ve daha eski macOS sürümleri **denenmedi**. Intel sürümü Rosetta ile denendi, gerçek bir Intel Mac'te denenmedi.
- Windows'ta testler GitHub'ın Windows Server 2022 makinesinde koşar, elle kullanılmadı. Gerçek bir konsol penceresindeki canlı ilerleme, klavyeden okuyan etkileşimli görev ve pencerenin kapatılması orada **denenmedi**.
- Windows'ta bağ (link) içeren çıktılar önbelleğe alınmaz, görev uyarı verir ve olağan biçimde çalışır. Çalıştırılabilir dosya izni olmadığı için yalnızca salt okunur işareti saklanır. PowerShell için tamamlama betiği yoktur.
- Windows'ta `.anthill-tasks` dizini proje dizininin izinlerini alır. Proje kullanıcı klasörünüzün dışındaysa kayıtları bilgisayarın başka kullanıcıları okuyabilir.
- Windows'ta UTF-8 olmayan görev çıktısındaki Türkçe harfler gibi karakterler `�` olarak görünür. Böyle komutların başına `chcp 65001 >nul &&` ekleyebilirsiniz.
- macOS ve Windows diskleri genellikle büyük ve küçük harfi ayırmaz, program ise yolları yazıldığı gibi karşılaştırır. `build/a` ile `Build/A` aynı dosya olsa da çakışan çıktı veya eksik `deps` olarak fark edilmez. Desenler de harf büyüklüğünü ayırır. Yolları her yerde aynı biçimde yazmanız gerekir.
- `ü` gibi harfler dosya adında tek ya da iki karakterle (NFC veya NFD) saklanabilir. macOS düz yolda ikisini aynı sayar, desenlerde ise yalnızca yazılan biçim eşleşir ve öteki dosya sessizce izlenmez. Böyle dosyaların bulunduğu dizini desen yerine düz yol olarak yazabilirsiniz.
- `env` içinde yazılmayan ortam değişkenleri, derleyici sürümü ve `inputs` içinde yazılmayan dosyalar izlenmez. Bunlar değişince görev yeniden çalışmaz.
- `verify_outputs` yazılmadıkça çıktının yalnızca varlığına bakılır. Elle değiştirilen çıktıyı üreten görev yeniden çalışmaz, ona bağlı görevler çalışır.
- Çıktı önbelleği yalnızca bu bilgisayarda çalışır, uzak önbellek yoktur. `inputs`, `env` ve `vars` içinde yazılmayan bir etken değiştiyse eski çıktı geri gelebilir. Boş dizinler saklanmaz.
- `vars` yalnızca komutlarda kullanılır, `inputs` ve `outputs` yollarında kullanılamaz. Değerleri gizli değildir. Gizli değerler için `env` kullanabilirsiniz.
- Dahil edilen dosya proje dizininin dışında olamaz ve en çok 100 dosya okunur. Dahil edilen dosyadaki `[output_cache]` dikkate alınmaz.
- `--watch` işletim sisteminin bildirimlerini kullanmaz, dosyalara 0,2 ile 5 saniye arasında, projenin büyüklüğüne göre değişen aralıklarla bakar. Açık kaldığı sürece aynı dizinde ikinci bir çalıştırma yapılamaz. `env` değişkenleri izlenmez.
- `retries` denemeleri arasında bekleme yoktur ve yarım kalan çıktı temizlenmez.
- Canlı ilerleme açıkken görev çıktısındaki renkler ve imleç hareketleri kaldırılır. Terminal imleç konumunu bildirmiyorsa ilerleme gösterilmez.
- En uzun zincir yalnızca o çalıştırmada gerçekten çalışan görevlerden hesaplanır.
- Girdisi olmayan bir görev de bir kez başarılı olunca atlanır. Her seferinde çalışması gerekiyorsa `always = true` yazabilirsiniz.
- Bir görev başka bir görevin çıktısını okuyorsa onu `deps` içine de yazmanız gerekir. Eksik bağımlılık uyarısı yalnızca `inputs` ve `outputs` içinde yazılanlara bakar, komutların gerçekte hangi dosyaları okuduğunu bilmez.
- Kendi girdisini değiştiren görev bir sonraki sefer bir kez daha çalışır.
- Girdi veya çıktı olarak yazılan bir dizindeki `.DS_Store` dosyaları yok sayılır, çünkü Finder bunları dizin açılınca kendisi oluşturur.
- Desenler gizli dosyaları (`.env` gibi) eşlemez. Bunları adıyla yazabilirsiniz. Hiçbir dosyayla eşleşmeyen desen hata sayılmaz, bulunmayan düz yol sayılır.
- Dizine giden sembolik bağların içi değil, yalnızca hedef yolu izlenir. Adı UTF-8 olmayan dosyalar desteklenmez.
- Çok büyük bir dosya okunurken Ctrl+C, okuma bitince etkili olur.
- Hash önbelleği dosya sisteminin zamanlarına güvenir. Saati geri kalan bir ağ diskinde veya sistem saati geri alındığında bir değişiklik kaçabilir. Böyle bir ortamda `--no-cache` kullanabilirsiniz.
- Kısa ve tahmin edilebilir bir `env` değeri, kayıttaki özetinden deneme yoluyla bulunabilir.
- Programın kendisi SIGKILL ile öldürülürse çalışan komutlar kapatılamaz (Windows'ta kapatılır). `setsid` ile gruptan ayrılan süreçler de kapatılamaz.
- `nohup` altında bile SIGHUP çalışmayı durdurur.
- `interactive` olmayan komutların girdisi kapalıdır ve çıktısı terminale değil boruya gider. Soru soran komutlar çalışmaz, bazı araçlar renk kullanmaz.
- Görevlerin stdout ve stderr çıktısı birbirinden ayrılamaz. Ayırmanız gerekirse komutun içinde `2> hata.log` gibi bir yönlendirme kullanabilirsiniz.
- Aynı dizinde aynı anda tek çalıştırma olabilir, ikincisi hata verir.
- Görev dosyası en çok 1 MiB ve 1000 görev olabilir.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki açık kaynak yazılımların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. Güvenlik sorunlarını [SECURITY.md](SECURITY.md) içinde anlatıldığı gibi bildirebilirsiniz. Sürümler [CHANGELOG.md](CHANGELOG.md) dosyasında yazılıdır.
