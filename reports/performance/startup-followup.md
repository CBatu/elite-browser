# Açılış belleği takip ölçümü

Beş yerel sekme ile eski ve yeni release sürümleri karşılaştırıldı. Değerler süreç ağacının toplam çalışma kümesi ve özel belleğidir. Çalışma kümesi toplamı paylaşılan sayfaları tekrar içerebilir.

| Durum | Önce WS / özel MB | Sonra WS / özel MB |
|---|---:|---:|
| Beş arka planda çalışan sekme, 1–4 sn | 702 / 324 | 445 / 200 |
| Beş arka planda çalışan sekme, 19–23 sn | 695 / 310 | 647 / 279 |
| Beş uyuyabilen sekme, 1–4 sn | 472 / 223 | 436 / 191 |
| Beş uyuyabilen sekme, 19–23 sn | 472 / 216 | 450 / 199 |

Geri yüklenen sekmelerin bilgileri hemen okunuyor. Seçili sekme öncelikli oluşturuluyor. Arka planda çalışması işaretlenen diğer sekmeler 5 saniye sonra başlayarak üçer saniye arayla oluşturuluyor. Arka planda çalışan sayfalar askıya alınmıyor, görünmeyen yüzeyleri gizleniyor ve düşük bellek hedefi kullanılıyor. Seçildiğinde normal bellek hedefi geri yükleniyor.

Yerel heartbeat testinde beş sayfanın tamamı istek göndermeye devam etti. Tarayıcı ve siteler arka plan zamanlayıcılarını yine yavaşlatabilir.

Gerçek YouTube videosu ve bildirilen 900 MB ölçümü bu ortamda doğrulanamadı. Aktif video, WebView2 ve GPU süreçlerinin maliyeti devam eder. Bu değişiklik 900 MB'ın belirli bir seviyeye ineceğini garanti etmez.

Ham veriler `startup-before-*-22.json` ve `startup-after-*-22.json` dosyalarındadır. `cargo check`, iki birim testi ve release derlemesi başarılıdır.
