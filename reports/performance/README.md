# Elite Browser performans raporu

## Sonuç

Yerel testte 30 sekme ve beş dakikalık arka plan beklemesi sonrasında toplam özel bellek yaklaşık 954 MB'dan 300 MB'a düştü. Çalışma kümesi toplamı yaklaşık 2.344 MB'dan 617 MB'a düştü. Bu sonuç yalnızca etkileşim görmemiş, medya içermeyen yerel sayfalar için geçerlidir. Boş tarayıcı ve tek yerel sekmede 100–200 MB toplam çalışma kümesi hedefine ulaşılamadı.

Bu sonuçlar mevcut iki dakikalık bırakma süresi ve geçici yeni sekme hazırlığı eklenmeden önceki ölçümlerdir. Yeni davranış için henüz karşılaştırmalı ölçüm alınmadı; aşağıdaki sayılar eski sürümün kaydıdır.

## Ölçümler

Windows üzerinde release derlemeleri ve WebView2 ile ölçüldü. Aşağıdaki değerler süreç ağacının çalışma kümesi / özel bellek toplamıdır, MB cinsindendir. Her PID bir kez sayıldı. Çalışma kümelerinin toplamı paylaşılan fiziksel sayfaları tekrar içerebilir. Özel bellek ise özel commit miktarıdır ve fiziksel RAM ile aynı değildir.

| Senaryo | Önce WS / özel | Sonra WS / özel |
|---|---:|---:|
| Boş, 8–13 sn | 522 / 227 | 508 / 217 |
| Tek yerel sayfa, 9–18 sn | 507 / 210 | 510 / 211 |
| 10 yerel sekme, 13–19 sn | 1.628 / 653 | 1.642 / 656 |
| 30 yerel sekme, 23–30 sn | 2.228 / 888 | 2.247 / 899 |
| 30 sekme, ilk 30 sn arka plan, 35–48 sn | 2.261 / 895 | 2.277 / 904 |
| Hızlı geçişler sonrası, 65–80 sn | 2.305 / 927 | 2.325 / 940 |
| Beş dakika arka plan sonrası, 362–380 sn | 2.344 / 954 | 617 / 300 |

Pencere başlangıcından itibaren belirtilen aralıklar örnekleme pencereleridir. İlk 10 ve 30 sekme satırlarının her biri tek örneğe dayanır. Son satır dört örneğin ortalamasıdır. Test sayfaları yerel HTTP üzerinden sunuldu ve her iki sürümde 30 sayfanın yüklenmesi kaydedildi. İlk iki küçük fark ölçüm gürültüsü içinde olabilir.

Beş dakika sonunda Rust sürecinin kendi özel belleği 6,6 MB'dan 6,3 MB'a değişti. Süreç sayısı 37'den 9'a indi. Aktif bir video veya etkileşimli sayfa bu testte bulunmadığından bu rakamlar YouTube tüketimini temsil etmez.

90 hızlı geçişte olay kuyruğuna kadar ölçülen medyan / p95 süre önce 7,19 / 9,14 ms, sonra 6,49 / 8,37 ms idi. Bu süre ekrana çizimin tamamlanmasını ölçmez. Kaynak bırakıldıktan sonraki yeniden oluşturma daha yavaştır. Beş saniyelik test eşiğiyle yapılan ayrı doğrulamada geri/ileri geçmiş kontrolü geçti.

CPU örnekleri boşta çoğunlukla %0, yükleme sırasında yaklaşık %1 gösterdi. Örnekleme çözünürlüğü ve tek koşu kesin bir CPU kazanımı çıkarmaya yetmez. GPU performans sayacı bu ortamda c0000bb8 hatası verdi. Enerji tüketimi ölçülmedi.

Pencerenin görünür olmasına kadar beş koşunun medyanı eski sürümde 84 ms, yeni sürümde 83 ms idi. Bu ölçüm sayfanın yüklenmesini veya ilk video karesini kapsamaz.

## Darboğazlar ve değişiklikler

- Pasif WebView'ler gizleniyor ve WebView2 askıya alma ile düşük bellek hedefi kullanılıyor. Askıya alma en iyi çaba esaslıdır.
- İki dakika pasif kalan, etkileşim görmemiş ve medya, iframe veya düzenlenebilir içerik içermeyen uygun sayfaların WebView'leri bırakılıyor. URL, başlık ve uygulama içi geçmiş tutuluyor. Yeniden açılışta gezinme uygulama geçmişinden yapılıyor.
- Kullanıcının arka planda çalıştırdığı sekmeler bırakılmıyor. Etkileşim, medya veya dinamik korunan içerik görüldüğünde sayfa bırakılmaya uygun sayılmıyor. Boş iç sekmeler de kullanıcı etkileşimi yoksa yeniden oluşturulabiliyor.
- WebView yeniden oluşturulunca sayfanın geçici JavaScript durumu, otomatik doldurulmuş alanları veya kaydırma konumu geri gelmeyebilir. Bu nedenle etkileşimli sayfalar korunuyor. Tarayıcının yerel geçmişi yerine uygulama içi URL geçmişi kullanılıyor.
- JS heap ölçüm sıklığı azaltıldı, değişmeyen kaynak ve bellek değerlerinin UI'a yeniden gönderilmesi engellendi. Oturum yalnızca değişebileceği olaylarda karşılaştırılıyor.
- Yeni sekme arka planının base64 dönüşümü önbelleğe alındı. Eski tarayıcılarda URL değişimi için sürekli zamanlayıcı yerine history olayları kullanılıyor.
- Çalışma kümesi, özel commit ve Rust sürecinin özel belleği kaynak paneline eklendi. Süreç kimlikleri tekilleştiriliyor. GPU sayaçları yalnızca ayrıntılar açıkken toplanıyor.
- Üst sekme düzeninde yan sekme paneli WebView'i oluşturulmuyor; dikey/yüzen düzene geçince açılıyor ve üst düzene dönünce bırakılıyor.
- Hızlı sekme açılışı için hazırlanan boş WebView kullanılmazsa 30 saniye sonra bırakılıyor.
- Kaynak izleme olağan kullanımda 30 saniyede, ayrıntı paneli açıkken 10 saniyede örnek alıyor; tam ekran modunda süreç sorguları 60 saniyeye düşürülüyor ve bellek JavaScript sorgusu yapılmıyor.

## Derleme ve doğrulama

`cargo fmt`, `cargo check --offline`, `cargo test --offline --all-features` ve `cargo build --release --offline` başarılı. İki birim testi geçti. Ayrı benchmark çalışması 30 sayfa yükledi, 90 geçiş yaptı, ayarlar panelini açıp kapadı ve bir sekmeyi kapattı. Hızlandırılmış testte sekme bırakma, yeniden oluşturma ve uygulama geçmişinden geri/ileri kontrolü geçti.

Varsayılan release ile thin LTO ve tek codegen unit karşılaştırıldı. Ayrı temiz hedef dizinlerinde derleme süreleri sırasıyla 26,94 ve 32,02 saniye, exe boyutları 1.308.160 ve 1.262.080 bayt oldu. Pencere görünürlüğü medyanı 83 ve 90 ms idi. Tek koşu çalışma zamanı kazancı göstermediği için varsayılan release profili korundu.

Gerçek YouTube videosu, ses, donanım video çözme, tam ekran kontrolleri ve GPU kullanımı görsel olarak doğrulanamadı. WebView2 ve aktif web içeriğinin temel maliyeti devam eder. 100–200 MB hedefi için işlevler veya süreçler ölçüm dışında bırakılmadı.

## Tekrar çalıştırma

`scripts/measure-browser.ps1` süreç ağacını örnekler. Yerel sekme senaryosu için önce `cargo build --release --features benchmark --offline`, ardından `.\scripts\measure-browser.ps1 -Executable target\release\elite.exe -Seconds 375 -IntervalSeconds 5 -Benchmark -Output target\run.json` çalıştırılabilir. Test modu yalnızca benchmark özelliği ve ortam işareti ile etkinleşir. Normal derlemeyi geri almak için `cargo build --release --offline` çalıştırın.

`tabs-before.json` ve `tabs-after.json` ham örnekleri, `marks-*.txt` olay ölçümlerini içerir. Önceki sürüm Git HEAD kaynağından, aynı yerel test sürücüsü eklenerek derlendi.
