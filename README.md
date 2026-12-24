# anthill-tasks

Değişmeyen işi atlar, kalanı paralel yürütür (küçük make). Görevler bir TOML dosyasında durur. Her görevin girdileri, çıktıları, bağımlılıkları ve komutları vardır.

- Girdileri, komutları ve bağımlılıkları değişmemiş, çıktıları da yerinde olan görev atlanır.
- Birbirine bağlı olmayan görevler aynı anda çalışır.
- Bağımlılık döngüsü hiçbir şey çalışmadan yakalanır.
- `--dry-run` her görevin neden çalışacağını ya da atlanacağını açıklar.

## Çalıştırma örneği

Rust 1.89 veya üstü gerekir. Kurmak için `cargo install --path .` komutunu kullanabilirsiniz. [example](example) dizininde denemeye hazır küçük bir proje var:

```toml
[tasks.header]
inputs = ["title.txt"]
outputs = ["build/header.html"]
commands = ["mkdir -p build", "sed 's|.*|<h1>&</h1>|' title.txt > build/header.html"]

[tasks.body]
inputs = ["pages/**/*.txt"]
outputs = ["build/body.html"]
commands = ["mkdir -p build", "cat pages/*.txt | sed 's|.*|<p>&</p>|' > build/body.html"]
timeout_secs = 30

[tasks.site]
inputs = ["build/header.html", "build/body.html"]
outputs = ["build/index.html"]
deps = ["header", "body"]
commands = ["cat build/header.html build/body.html > build/index.html", "wc -l build/index.html"]
```

```console
$ cd example
$ anthill-tasks
run   header: no successful run recorded
run   body: no successful run recorded
done  body
done  header
run   site: no successful run recorded
[site] 3 build/index.html
done  site
3 ran, 0 skipped

$ echo "Üçüncü sayfa" > pages/3.txt
$ anthill-tasks --dry-run
run    body    input added: pages/3.txt
skip   header  up to date
run    site    dependency changed: body
```

### Seçenekler

| Kullanım | Anlamı |
| --- | --- |
| `anthill-tasks` | Bütün görevler |
| `anthill-tasks site` | Yalnızca `site` ve bağımlı oldukları |
| `-n`, `--dry-run` | Hiçbir şey çalıştırmadan ve yazmadan açıklar |
| `-j N`, `--jobs N` | Aynı anda en çok N görev (varsayılan: işlemci sayısı) |
| `-f YOL`, `--file YOL` | Görev dosyası (varsayılan: `tasks.toml`) |

### Görev alanları

| Alan | Anlamı |
| --- | --- |
| `inputs` | Dosya, dizin veya `*`, `?`, `[...]`, `**` içeren desenler |
| `outputs` | Görevin oluşturduğu dosya veya dizinler (desen değil, düz yol) |
| `deps` | Önce bitmesi gereken görevler |
| `commands` | Sırayla `sh -c` ile çalışan komutlar. Biri başarısız olursa sonraki çalışmaz |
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
2. Sırası gelen görevin komutlarının, girdi dosyalarının ve bağımlılıklarının SHA-256 özeti alınır, son başarılı çalışmanın kaydıyla karşılaştırılır. Dosya tarihine bakılmaz.
3. Fark varsa veya bir çıktı eksikse görevin eski kaydı **önce silinir**, sonra komutlar çalışır. Yeni kayıt ancak bütün komutlar başarılı olup çıktılar oluşunca yazılır. Bu yüzden başarısız olan, süresi dolan veya yarıda kesilen görev güncel sayılmaz.
4. Bir görev başarısız olunca yenisi başlatılmaz. O sırada çalışanlar bitirilir ve başarılı olanlar kaydedilir.

Kayıtlar görev dosyasının yanındaki `.anthill-tasks/state.toml` içindedir. Dizinin içine `*` yazan bir `.gitignore` konur, bu yüzden git ve `.gitignore` kurallarına uyan dosya izleyiciler onu görmez. Kendi yazdığınız bir `.gitignore` varsa değiştirilmez. Dizini silerseniz her görev bir kez yeniden çalışır.

Görevlerin çıktıları (`dist/`, `build/` gibi) bu kapsamda değildir, onları projenizin `.gitignore` dosyasına sizin eklemeniz gerekir. Eklemezseniz programı bir dosya izleyiciyle çalıştırdığınızda her çıktı yeni bir çalıştırma başlatabilir.

**Bağımlılıklar.** Bir bağımlılığın girdisi veya komutu değişirse ona bağlı görevler de çalışır. Bağımlılık yalnızca silinen çıktısını yeniden üretir ve sonuç aynı çıkarsa bağlı görevler atlanır. Sonuç önceden bilinemediği için `--dry-run` bu durumda `maybe` yazar. Girdisi bulunamayan görev `error`, ona bağlı olduğu için sırası gelmeyecek görev `block` satırıyla gösterilir.

**Süreçler.** Her komut kendi süreç grubunda çalışır. Süre dolunca veya Ctrl+C gelince gruba SIGTERM, 2 saniye sonra hâlâ yaşayan varsa SIGKILL gönderilir. Komut normal bittiğinde arkada bıraktığı süreçler de kapatılır, yani görevle kalıcı bir sunucu başlatılamaz.

**Çıktı.** Bir görevin yazdığı her şey, hata çıktısı (stderr) dahil, yazıldığı sırayla ve başında görevin adıyla **stdout**'a gider. stderr'e yalnızca programın kendi hata ve uyarıları yazılır. İki akış ayrı tutulsaydı satırların sırası korunamazdı.

## Sınırlar

- macOS'ta **denenmedi**. Kod `aarch64-apple-darwin` hedefi için derleme denetiminden (`cargo clippy`) geçiyor, ancak o sistemde bağlanmadı ve çalıştırılmadı. Windows desteklenmez.
- Ortam değişkenleri, derleyici sürümü ve `inputs` içinde yazılmayan dosyalar izlenmez. Bunlar değişince görev yeniden çalışmaz.
- Çıktının yalnızca varlığına bakılır. Elle değiştirilen çıktıyı üreten görev yeniden çalışmaz, ona bağlı görevler çalışır.
- Girdisi olmayan bir görev de bir kez başarılı olunca atlanır. Her seferinde çalıştırma seçeneği yoktur.
- Bir görev başka bir görevin çıktısını okuyorsa onu `deps` içine de yazmanız gerekir. Eksik bağımlılık fark edilmez.
- Kendi girdisini değiştiren görev bir sonraki sefer bir kez daha çalışır.
- Desenler gizli dosyaları (`.env` gibi) eşlemez. Bunları adıyla yazabilirsiniz. Hiçbir dosyayla eşleşmeyen desen hata sayılmaz, bulunmayan düz yol sayılır.
- Dizine giden sembolik bağların içi değil, yalnızca hedef yolu izlenir. Adı UTF-8 olmayan dosyalar desteklenmez.
- Her çalıştırmada bütün girdiler baştan okunur. Çok büyük dosyalarda bu zaman alır ve Ctrl+C okuma bitince etkili olur.
- Programın kendisi SIGKILL ile öldürülürse çalışan komutlar kapatılamaz. `setsid` ile gruptan ayrılan süreçler de kapatılamaz.
- `nohup` altında bile SIGHUP çalışmayı durdurur.
- Komutların girdisi kapalıdır ve çıktısı terminale değil boruya gider. Soru soran komutlar çalışmaz, bazı araçlar renk kullanmaz.
- Görevlerin stdout ve stderr çıktısı birbirinden ayrılamaz. Ayırmanız gerekirse komutun içinde `2> hata.log` gibi bir yönlendirme kullanabilirsiniz.
- Aynı dizinde aynı anda tek çalıştırma olabilir, ikincisi hata verir.
- Görev dosyası en çok 1 MiB ve 1000 görev olabilir.
