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
- Pencere boyutu değişince sayfa alanının uyarlanması
- `target="_blank"` bağlantılarının yeni sekmede açılması
- Sekme adında sayfa başlığının gösterilmesi
- Sekme başlığından sekme kapatma
- Kilitli arka sekmelerin görünmez tutulması; kilidi açılan sekmelerin arka planda çalışmaya devam etmesi
- Kilitli sekmelerin 30 saniye arka planda kaldıktan sonra WebView2 tarafından askıya alınmayı denemesi
- Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+R, Ctrl+Tab, Ctrl+1–9 ve Alt+sol/sağ kısayolları

## Kaynak dosyaları

- `src/main.rs`: uygulama başlangıcı
- `src/app.rs`: pencere, sekmeler ve olaylar
- `src/browser.rs`: WebView2 oluşturma, adres çözümleme ve gezinme
- `src/browser_ui.html`: tarayıcı çubuğu arayüzü
