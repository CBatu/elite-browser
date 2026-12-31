# Elite Browser

Windows için Rust ve WebView2 kullanan küçük bir tarayıcı denemesi.

## Çalıştırma

Bilgisayarda Microsoft Edge WebView2 Runtime kurulu olmalı.

```powershell
cargo run
```

Dağıtım derlemesi için:

```powershell
cargo build --release
```

Kurulum dosyasını üretmek için:

```powershell
cargo setup
```

Inno Setup Compiler bulunmuyorsa komut, resmi Inno Setup 7.1.1 paketini indirir, yayıncının SHA-256 değeriyle doğrular ve derleyiciyi `tools\inno-setup` altına açar. Kurulum dosyası `dist\EliteBrowserSetup.exe` konumunda oluşur. Uygulamayı kullanıcı profiline kurar ve Başlat menüsü kısayolu ekler; masaüstü kısayolu isteğe bağlıdır. Uygulama Microsoft Edge WebView2 Runtime gerektirir.

## Özellikler

- Google başlangıç sayfası
- Birden fazla sekme, sekme değiştirme ve kapatma
- Adres çubuğundan site açma veya Google'da arama
- Geri, ileri ve yenileme düğmeleri
- İndirme yöneticisi: ilerleme, iptal, tamamlanan indirmeyi klasörde gösterme ve bitenleri listeden temizleme (`Ctrl+J`)
- Pencere boyutu değişince sayfa alanının uyarlanması
- `target="_blank"` bağlantılarının yeni sekmede açılması
- Sekme adında sayfa başlığının gösterilmesi
- Sekme başlığından sekme kapatma
- Kilitli arka sekmelerin görünmez tutulması; kilidi açılan sekmelerin arka planda çalışmaya devam etmesi
- Kilitli sekmelerin 30 saniye arka planda kaldıktan sonra WebView2 tarafından askıya alınmayı denemesi
- Kullanılmayan yeni sekme hazırlığının 30 saniye sonra bırakılması
- Etkileşimsiz, medya/iframe içermeyen uygun arka sayfaların iki dakika sonra WebView'den çıkarılması
- Üst sekme düzeninde kullanılmayan yan sekme paneli WebView'inin oluşturulmaması
- Video tam ekrandayken kaynak ölçümünün seyrekleştirilmesi; normal ölçüm aralığının 30 saniye olması
- Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+R, Ctrl+Tab, Ctrl+1–9 ve Alt+sol/sağ kısayolları

## Kaynak dosyaları

Proje dosyaları görevlerine göre ayrılmıştır:

- `src/main.rs`: uygulama başlangıcı ve modül bağlantıları
- `src/core/app/`: uygulama döngüsü, sekme yaşam döngüsü, arayüz ve indirme görünümü
- `src/core/browser/`: WebView2 sayfaları, araç çubuğu, paneller, yerleşim, indirme ve bellek yönetimi
- `src/core/`: geçmiş, kaynak ölçümü, durum, kısayollar ve pencere çerçevesi
- `src/ui/`: HTML, CSS ve JavaScript arayüz dosyaları
- `assets/`: uygulamanın görsel varlıkları
- `archive/legacy-installer/`: eski kurulum dosyasının arşivi
- `installer/`: Inno Setup betiği ve `cargo setup` yardımcısı
- `scripts/`: performans ölçüm araçları ve test sayfası
- `reports/performance/`: ölçüm çıktıları ve notları
- `dist/`: üretilen kurulum dosyası
