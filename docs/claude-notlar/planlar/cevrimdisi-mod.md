# Çevrimdışı mod (14.12.2026; kullanıcı onayladı)

İstek: "uyap bağlantısı olmadığında çevrimdışı modda (veritabanında olan verileri, dosyaları, indirilmiş belgeleri, icra
takip süreçleri işlerini, rapor kısmını, iş listesini görüntüleyen) bir şekilde açılmasını istiyorum."

## Kararlar (kullanıcı: "önerdiğin şekilde onaylıyorum")
1. İnternet yokken giriş: son başarılı cokluuyap.com girişi bilgisayarda güvenli biçimde (DPAPI + şifre özeti) hatırlanır;
   internet yokken aynı kullanıcı adı ve şifreyle çevrimdışı açılır.
2. Uzak erişim: ilk aşamada yalnız bu bilgisayar (127.0.0.1). Uzak / LAN ikinci aşamada.
3. Yazma: UYAP'a gitmeyen işler (iş listesi, iletişim notu, telefon) çevrimdışıyken de yapılır.

## Plan
1. Giriş ekranında "Çevrimdışı aç": PIN ve UYAP girişi olmadan veritabanı + 127.0.0.1:8800 (UYAP'a istek yok).
2. Kendi kabuk sayfamız `/__cu__/cevrimdisi`: enjekte betikleri UYAP sayfası olmadan taşır (menü, görev çubuğu, arama);
   İcra Takip Süreçleri + dosya penceresi, İş Listesi, Günlük rapor, belgeler.
3. UYAP'a giden düğmeler soluk + "Çevrimdışı: UYAP bağlantısı yok"; üstte sabit "Çevrimdışı mod" şeridi.
4. Çevrimdışıyken PIN girilirse normal moda geçilir.
5. Kopya klasörde yapılır; UYAP kesikken ve normal modda denenir; exe / commit ayrı onayla.

## Bulgular (açılış)
- Veritabanı yalnız `start_sharing` (uyap_app.rs) içinde başlar; 8800 `run_office` → `build_server(... "auto")`
  ilk `ensure_alive` (UYAP girişi) bitene kadar bind etmez (uyap_proxy.rs ServerHandle::run).
- Arayüz yalnız UYAP HTML'ine `_rewrite_body` ile gömülür; kendi HTML yolumuz yok. `/__cu__/veri/*` (icra_api) ve
  is_api yalnız veritabanı ister.
- Evrak PDF veritabanında (`evrak_pdf`), büro belgeleri diskte (`belge_disk`), ikisi de UYAP istemez.
