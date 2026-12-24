# anthill-tasks

Değişmeyen işi atlar, kalanı paralel yürütür (küçük make). Görevler bir TOML dosyasında durur. Her görevin girdileri, çıktıları, bağımlılıkları ve komutları vardır.

- Girdileri, komutları ve bağımlılıkları değişmemiş, çıktıları da yerinde olan görev atlanır.
- Birbirine bağlı olmayan görevler aynı anda çalışır.
- Bağımlılık döngüsü hiçbir şey çalışmadan yakalanır.
- `--keep-going` hatadan sonra bağımsız görevleri sürdürür, özet hangi görevin ne kadar sürdüğünü gösterir.
- `--dry-run` her görevin neden çalışacağını ya da atlanacağını açıklar.

## Çalıştırma örneği

Rust 1.89 veya üstü gerekir. Kurmak için `cargo install --path .` komutunu kullanabilirsiniz. [example](example) dizininde denemeye hazır küçük bir proje var:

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

### Seçenekler

| Kullanım | Anlamı |
| --- | --- |
| `anthill-tasks` | Bütün görevler |
| `anthill-tasks site` | Yalnızca `site` ve bağımlı oldukları |
| `-n`, `--dry-run` | Hiçbir şey çalıştırmadan ve yazmadan açıklar |
| `-l`, `--list` | Görevleri açıklamaları ve bağımlılıklarıyla listeler |
| `-k`, `--keep-going` | Hatadan sonra, başarısız göreve bağlı olmayan görevleri sürdürür |
| `--force` | Güncel olsa da çalıştırır. `--force site` yalnızca `site` görevini zorlar, bağımlılıkları olağan kurala göre çalışır. Ad verilmezse bütün görevler zorlanır |
| `--no-cache` | Hash önbelleğini kullanmaz, bütün dosyaları baştan okur |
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
| `commands` | Sırayla `sh -c` ile çalışan komutlar. Biri başarısız olursa sonraki çalışmaz |
| `env` | Değeri değişince görevi yeniden çalıştıran ortam değişkenlerinin adları |
| `always` | `true` ise görev her seferinde çalışır |
| `timeout_secs` | Görevin bütün komutları için toplam süre sınırı (isteğe bağlı) |

Yollar görev dosyasının bulunduğu dizine göredir ve dışına çıkamaz. Komutlar da o dizinde çalışır. Yalnızca `deps` içeren bir görev, başka görevleri gruplamak için kullanılabilir.

### Çıkış kodları

| Kod | Anlamı |
| --- | --- |
| 0 | Her şey güncel veya `--dry-run` engel görmedi |
| 1 | Bir görev başarısız oldu veya `--dry-run` başarısız olacağını gördü |
| 2 | Hatalı kullanım, bozuk görev dosyası veya kayıt dosyası hatası |
| 129, 130, 131, 143 | SIGHUP, SIGINT (Ctrl+C), SIGQUIT veya SIGTERM ile durduruldu |

## Nasıl çalışır

1. Dosya okunur ve doğrulanır. Bilinmeyen alan, bilinmeyen bağımlılık, döngü ve iki görevin çakışan çıktıları hatadır.
2. Sırası gelen görevin komutlarının, girdi dosyalarının, `env` değişkenlerinin ve bağımlılıklarının SHA-256 özeti alınır, son başarılı çalışmanın kaydıyla karşılaştırılır. Dosyanın tarihi değişse de içeriği aynıysa görev atlanır.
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

**Süreçler.** Her komut kendi süreç grubunda çalışır. Süre dolunca veya Ctrl+C gelince gruba SIGTERM, 2 saniye sonra hâlâ yaşayan varsa SIGKILL gönderilir. Komut normal bittiğinde arkada bıraktığı süreçler de kapatılır, yani görevle kalıcı bir sunucu başlatılamaz.

**Çıktı.** Bir görevin yazdığı her şey, hata çıktısı (stderr) dahil, yazıldığı sırayla ve başında görevin adıyla **stdout**'a gider. stderr'e yalnızca programın kendi hata ve uyarıları yazılır. İki akış ayrı tutulsaydı satırların sırası korunamazdı.

## Sınırlar

- macOS'ta **denenmedi**. Kod `aarch64-apple-darwin` hedefi için derleme denetiminden (`cargo clippy`) geçiyor, ancak o sistemde bağlanmadı ve çalıştırılmadı. Windows desteklenmez.
- `env` içinde yazılmayan ortam değişkenleri, derleyici sürümü ve `inputs` içinde yazılmayan dosyalar izlenmez. Bunlar değişince görev yeniden çalışmaz.
- Çıktının yalnızca varlığına bakılır. Elle değiştirilen çıktıyı üreten görev yeniden çalışmaz, ona bağlı görevler çalışır.
- Girdisi olmayan bir görev de bir kez başarılı olunca atlanır. Her seferinde çalışması gerekiyorsa `always = true` yazabilirsiniz.
- Bir görev başka bir görevin çıktısını okuyorsa onu `deps` içine de yazmanız gerekir. Eksik bağımlılık uyarısı yalnızca `inputs` ve `outputs` içinde yazılanlara bakar, komutların gerçekte hangi dosyaları okuduğunu bilmez.
- Kendi girdisini değiştiren görev bir sonraki sefer bir kez daha çalışır.
- Desenler gizli dosyaları (`.env` gibi) eşlemez. Bunları adıyla yazabilirsiniz. Hiçbir dosyayla eşleşmeyen desen hata sayılmaz, bulunmayan düz yol sayılır.
- Dizine giden sembolik bağların içi değil, yalnızca hedef yolu izlenir. Adı UTF-8 olmayan dosyalar desteklenmez.
- Çok büyük bir dosya okunurken Ctrl+C, okuma bitince etkili olur.
- Hash önbelleği dosya sisteminin zamanlarına güvenir. Saati geri kalan bir ağ diskinde veya sistem saati geri alındığında bir değişiklik kaçabilir. Böyle bir ortamda `--no-cache` kullanabilirsiniz.
- Kısa ve tahmin edilebilir bir `env` değeri, kayıttaki özetinden deneme yoluyla bulunabilir.
- Programın kendisi SIGKILL ile öldürülürse çalışan komutlar kapatılamaz. `setsid` ile gruptan ayrılan süreçler de kapatılamaz.
- `nohup` altında bile SIGHUP çalışmayı durdurur.
- Komutların girdisi kapalıdır ve çıktısı terminale değil boruya gider. Soru soran komutlar çalışmaz, bazı araçlar renk kullanmaz.
- Görevlerin stdout ve stderr çıktısı birbirinden ayrılamaz. Ayırmanız gerekirse komutun içinde `2> hata.log` gibi bir yönlendirme kullanabilirsiniz.
- Aynı dizinde aynı anda tek çalıştırma olabilir, ikincisi hata verir.
- Görev dosyası en çok 1 MiB ve 1000 görev olabilir.
