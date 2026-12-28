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
