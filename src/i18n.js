const translations = {
  tr: {
    settings:'Ayarlar', close:'Kapat', home:'Ana sayfa', newTab:'Yeni Sekme', addSite:'Site ekle',
    addShortcut:'Yeni sekmede kısayol ekleme kartını göster.', history:'Tüm tarama verilerini sil',
    historyInfo:'Çerezler, site oturumları, önbellek, site verileri ve tarama/indirme geçmişi silinir. Açık sekmeler yenilenir; uygulama ayarları, kısayollar ve indirilen dosyalar korunur.',
    confirm:'Tümünü sil', cancel:'Vazgeç', clearing:'Temizleniyor…', cleared:'Tüm tarama verileri temizlendi.',
    clearFailed:'Tarama verileri temizlenemedi.', openNew:'Yeni sekme aç', language:'Dil',
    languageInfo:'Tarayıcı arayüzünün dilini seç.', back:'Geri', forward:'İleri', reload:'Yenile',
    address:'Adres veya arama', addressHint:'Adres yaz veya Google’da ara', search:'Ara',
    searchHint:'Web’de ara veya adres yaz…', newShortcut:'Kısayol ekle', siteAddress:'Site adresi',
    optionalName:'Ad (isteğe bağlı)', siteName:'Site adı', add:'Ekle', invalidUrl:'Geçerli bir site adresi yazın.',
    remove:'Kısayolu kaldır', newTabAction:'Yeni sekme', closeTab:'Sekmeyi kapat',
    keepAwake:'Arka planda çalıştır', sleep:'Uykuya al', sleeping:'Boşta uyur',
    minimize:'Simge durumuna küçült', maximize:'Ekranı kapla', closeWindow:'Tarayıcıyı kapat',
    tabLayout:'Sekme düzeni', tabLayoutInfo:'Çok sekme açıldığında üst çubuğun davranışını seç.',
    fit:'Sığdır', scroll:'Kaydır'
  },
  en: {
    settings:'Settings', close:'Close', home:'Home', newTab:'New Tab', addSite:'Add site',
    addShortcut:'Show the add-shortcut card on new tabs.', history:'Clear all browsing data',
    historyInfo:'Cookies, site sign-ins, cache, site data, and browsing/download history are deleted. Open tabs reload; app settings, shortcuts, and downloaded files stay.',
    confirm:'Clear everything', cancel:'Cancel', clearing:'Clearing…', cleared:'All browsing data cleared.',
    clearFailed:'Browsing data could not be cleared.', openNew:'Open new tab', language:'Language',
    languageInfo:'Choose the browser interface language.', back:'Back', forward:'Forward', reload:'Reload',
    address:'Address or search', addressHint:'Enter an address or search Google', search:'Search',
    searchHint:'Search the web or enter an address…', newShortcut:'Add shortcut', siteAddress:'Site address',
    optionalName:'Name (optional)', siteName:'Site name', add:'Add', invalidUrl:'Enter a valid site address.',
    remove:'Remove shortcut', newTabAction:'New tab', closeTab:'Close tab',
    keepAwake:'Run in background', sleep:'Put to sleep', sleeping:'Sleeps when inactive',
    minimize:'Minimize', maximize:'Maximize', closeWindow:'Close browser',
    tabLayout:'Tab layout', tabLayoutInfo:'Choose how the tab bar behaves with many tabs.',
    fit:'Fit', scroll:'Scroll'
  },
  de: {
    settings:'Einstellungen', close:'Schließen', home:'Startseite', newTab:'Neuer Tab', addSite:'Website hinzufügen',
    addShortcut:'Karte zum Hinzufügen von Verknüpfungen in neuen Tabs anzeigen.', history:'Alle Browserdaten löschen',
    historyInfo:'Cookies, Website-Anmeldungen, Cache, Websitedaten sowie Browser- und Downloadverlauf werden gelöscht. Offene Tabs werden neu geladen; Einstellungen, Verknüpfungen und heruntergeladene Dateien bleiben erhalten.',
    confirm:'Alles löschen', cancel:'Abbrechen', clearing:'Wird gelöscht…', cleared:'Alle Browserdaten gelöscht.',
    clearFailed:'Browserdaten konnten nicht gelöscht werden.', openNew:'Neuen Tab öffnen', language:'Sprache',
    languageInfo:'Sprache der Browseroberfläche auswählen.', back:'Zurück', forward:'Vorwärts', reload:'Neu laden',
    address:'Adresse oder Suche', addressHint:'Adresse oder Google-Suche eingeben', search:'Suchen',
    searchHint:'Im Web suchen oder Adresse eingeben…', newShortcut:'Verknüpfung hinzufügen', siteAddress:'Website-Adresse',
    optionalName:'Name (optional)', siteName:'Website-Name', add:'Hinzufügen', invalidUrl:'Gültige Website-Adresse eingeben.',
    remove:'Verknüpfung entfernen', newTabAction:'Neuer Tab', closeTab:'Tab schließen',
    keepAwake:'Im Hintergrund ausführen', sleep:'In Ruhemodus versetzen', sleeping:'Ruht bei Inaktivität',
    minimize:'Minimieren', maximize:'Maximieren', closeWindow:'Browser schließen',
    tabLayout:'Tab-Anordnung', tabLayoutInfo:'Verhalten der Tableiste bei vielen Tabs auswählen.',
    fit:'Einpassen', scroll:'Scrollen'
  },
  es: {
    settings:'Ajustes', close:'Cerrar', home:'Inicio', newTab:'Nueva pestaña', addSite:'Añadir sitio',
    addShortcut:'Mostrar la tarjeta para añadir accesos directos en pestañas nuevas.', history:'Borrar todos los datos de navegación',
    historyInfo:'Se eliminan cookies, sesiones, caché, datos de sitios e historial de navegación y descargas. Las pestañas abiertas se recargan; se conservan los ajustes, accesos directos y archivos descargados.',
    confirm:'Borrar todo', cancel:'Cancelar', clearing:'Borrando…', cleared:'Se borraron todos los datos de navegación.',
    clearFailed:'No se pudieron borrar los datos de navegación.', openNew:'Abrir nueva pestaña', language:'Idioma',
    languageInfo:'Elige el idioma de la interfaz.', back:'Atrás', forward:'Adelante', reload:'Recargar',
    address:'Dirección o búsqueda', addressHint:'Escribe una dirección o busca en Google', search:'Buscar',
    searchHint:'Busca en la web o escribe una dirección…', newShortcut:'Añadir acceso directo', siteAddress:'Dirección del sitio',
    optionalName:'Nombre (opcional)', siteName:'Nombre del sitio', add:'Añadir', invalidUrl:'Escribe una dirección válida.',
    remove:'Quitar acceso directo', newTabAction:'Nueva pestaña', closeTab:'Cerrar pestaña',
    keepAwake:'Ejecutar en segundo plano', sleep:'Suspender', sleeping:'Se suspende al estar inactiva',
    minimize:'Minimizar', maximize:'Maximizar', closeWindow:'Cerrar navegador',
    tabLayout:'Distribución de pestañas', tabLayoutInfo:'Elige cómo se comporta la barra con muchas pestañas.',
    fit:'Ajustar', scroll:'Desplazar'
  }
};
Object.assign(translations.tr, { fitInfo:'Sekmeler alana sığar.', scrollInfo:'Sabit genişlikte gezin.' });
Object.assign(translations.en, { fitInfo:'Fit tabs to the available space.', scrollInfo:'Keep tabs at a fixed width.' });
Object.assign(translations.de, { fitInfo:'Tabs an den Platz anpassen.', scrollInfo:'Feste Tab-Breite beibehalten.' });
Object.assign(translations.es, { fitInfo:'Ajustar al espacio disponible.', scrollInfo:'Mantener un ancho fijo.' });
let currentLanguage = '__LANG__';
function t(key) { return translations[currentLanguage]?.[key] || translations.tr[key] || key; }
window.setLanguage = language => {
  if (!translations[language]) return;
  currentLanguage = language;
  document.documentElement.lang = language;
  const titleKey = document.documentElement.dataset.i18nDocument;
  if (titleKey) document.title = t(titleKey);
  document.querySelectorAll('[data-i18n]').forEach(el => { el.textContent = t(el.dataset.i18n); });
  document.querySelectorAll('[data-i18n-title]').forEach(el => { el.title = t(el.dataset.i18nTitle); });
  document.querySelectorAll('[data-i18n-placeholder]').forEach(el => { el.placeholder = t(el.dataset.i18nPlaceholder); });
  document.querySelectorAll('[data-i18n-label]').forEach(el => { el.setAttribute('aria-label', t(el.dataset.i18nLabel)); });
  window.onLanguageChanged?.();
};
window.setLanguage(currentLanguage);
