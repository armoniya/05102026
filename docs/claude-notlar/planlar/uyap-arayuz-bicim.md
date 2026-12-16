# UYAP arayüzünü bizim tasarımımıza çevirme — biçim katmanı (13.12.2026)

Kullanıcı isteği: "Menülerin, uyarı kutularını, fontları, butonları, özetle bizim tarafımızdan yazılmamış olan kısımları
(dosya pencereleri hariç) bizim tasarım tarzımıza göre yeniden düzenle."

## Kullanıcı kararları (13.12.2026)

| Konu | Karar |
| --- | --- |
| Temalar | Biçim değişiklikleri (köşe, düğme, yazı ölçeği, menü, simge) **tüm temalarda**. "UYAP" ve "Koyu" yalnız **renk paleti** seçeneği olarak kalır. |
| Simgeler | UYAP simgeleri **kendi simgelerimizle değişir**. |
| Çalışma yeri | Mevcut değişiklikler commit + push edildi; bu iş **yeni dalda**. |
| Yerel kopya | Envanterde sayfaların görünüm kopyası (HTML + CSS) yerelde, depo dışında tutulur; iş bitince silinir (müvekkil bilgisi içerir). |

## Bugünkü durum

- Renk: `armonia-renk.css` (renk_uret.py ile üretilir) + `tema.css` deri kuralları. Yalnız renk.
- Bizim tasarımımız olanlar: üst çubuk, logo, yükleme göstergeleri, SweetAlert2 uyarıları ve bildirimleri
  (`tema.css` "UYARI PENCERELERİ" bölümü), animasyonların kapatılması.
- Yazı tipi: `tema.js` `yaziTipi` Poppins / Roboto → Segoe UI. Ölçek, ağırlık, satır aralığı UYAP'ın.
- Dokunulmamış: köşe, yükseklik, boşluk, gölge, simge, düzen — sol menü, açılır menüler, Bootstrap / DevExtreme
  düğmeleri, form öğeleri, sayfa içi uyarı bantları, Bootstrap pencereleri, dosya penceresi dışındaki dx-popup'lar,
  ipuçları, sayfa başlıkları, sekmeler, kartlar, sayfalama, kaydırma çubukları, simgeler.

## Yaklaşım

- Yeni `uyap_core/enjekte/bicim.css`, `tema.css`'ten sonra (`uyap_proxy.rs:6365` `_STIL_DOSYALARI`). Önce CSS; JS
  yalnız CSS'in yetmediği yerde (simge), `__cuDegisince` ile, tekrar çalışmaya dayanıklı.
- Her kural `.dosya-sorgula-popup` dışında kalır.
- UYAP düğmeleri gizlenmez, yer değiştirmez, örtülmez; işlev ve sıra aynı.
- Biçim değerleri değişken (ölçü belirteci); SweetAlert2 dahil hepsi bunlara bağlanır.

### Ölçüler (öneri, 1. aşamada DESIGN.md'ye kullanıcı onayıyla)

| Ölçü | Değer |
|---|---|
| Yazı | Segoe UI; 12 / 13 / 14 / 16 / 20 px; 400 / 600 |
| Köşe | düğme, girdi 8 px; kart, pencere 12 px; hap, etiket 999 px |
| Düğme | 36 px (sık listede 32); dolu = ana iş, çerçeveli = ikincil, yazı = üçüncül |
| Basılınca | `:active` `scale(.97)` 120 ms |
| Gölge | yalnız açılır öğelerde, tek ve yumuşak; kartta ince kenar |
| Odak | 2 px vurgu rengi halka |
| Simge | 1,5 px çizgi, tek renk, kendi simgelerimiz |

## Aşamalar

| # | İş | Not |
|---|---|---|
| 0 | Envanter: kullanıcının oturumuyla bir kez gezinti (ana sayfa, sol menünün tamamı, Dosya Sorgulama, Evrak Gönder, Harç/Masraf, Tebligat, Duruşma, Takvim, Profil…); bileşen listesi + ekran görüntüleri; sayfa görünüm kopyaları depo dışında | Sonraki aşamalar yerel kopyada denenir, UYAP'a tekrar gidilmez |
| 1 | Ölçüler, `bicim.css` iskeleti, DESIGN.md "Biçim" bölümü önerisi | |
| 2 | Yazı ölçeği, sayfa başlıkları, satır aralığı | |
| 3 | Düğmeler (Bootstrap, DevExtreme, simge düğmeleri) | |
| 4 | Form öğeleri (metin, seçim, tarih + takvim, onay, radyo, zorunlu alan, hata metni) | |
| 5 | Uyarılar ve pencereler (SweetAlert2 ölçülere bağlanır, Bootstrap modal, dx-popup, .alert bantları, bildirim, ipucu) | |
| 6 | Menüler (sol menü, açılır menüler, sağ tık, üst çubuk açılırları) | 1366×768 |
| 7 | Tablolar (dosya penceresi dışı), sekmeler, kartlar, etiketler, sayfalama, kaydırma çubukları | |
| 8 | Simgeler: kendi çizgi simgelerimiz (CSS maskesi) | En büyük parça |
| 9 | Telefon (`mobil.css`) ve tema geçişleri | |
| 10 | Her aşama sonunda: tüm temalarda karşıtlık taraması, 1366×768 ekran görüntüleri, öncesi/sonrası, `arayuz_denetim.py` yeni denetimler | |

## Riskler

- UYAP sabit ölçüleri: büyüyen düğme / boşluk satırı taşırabilir → envanter sayfaları her aşamada yeniden bakılır.
- Dosya penceresi de DevExtreme kullanır: dışlama yanlışsa pencere değişir → denetim listesinde dosya penceresi var.
- UYAP güncellemesi sınıf adlarını değiştirebilir → genel bileşen sınıfları (`.btn`, `.dx-button`, `.form-control`).

## Yapılanlar (gece 13–14.12.2026; dal `uyap-arayuz-bicim`, commit yok)

- **`uyap_core/enjekte/bicim.css`** (yeni): ölçü değişkenleri (köşe 6/8/12/999, düğme 34/28/40, yazı 12–20, gölge,
  odak halkası) ve yazı, düğme, form, takvim, pencere, uyarı bandı, bildirim, ipucu, sol menü, açılır menü, tablo,
  sekme, kart, rozet, sayfalama, kaydırma çubuğu kuralları. Her kural `.dosya-sorgula-popup` dışında; üst çubuğa
  (`.u-navbar`) ve kendi öğelerimize (`cu-` kimlik / sınıf) dokunmaz. Renk düzeltmeleri yalnız deri temalarında.
- **`uyap_core/enjekte/simge.css`** (üretilir): UYAP'ın `fe icon-*` (162 ad) ve Font Awesome (~90 ad) simgeleri
  Phosphor Icons regular (MIT) karşılıklarıyla CSS maskesiyle değişir; 181 simge, 239 kural. Türk lirası simgesi
  Phosphor'da yok, kendimiz çizdik. Eşlemesi olmayan simge UYAP'ınkiyle kalır.
- **`araclar/simge_uret.mjs`** (yeni): eşleme tablosu + üretici. `node araclar/simge_uret.mjs <phosphor/assets/regular> uyap_core/enjekte/simge.css`.
- **`src/uyap_proxy.rs`**: `_STIL_DOSYALARI`'na `bicim.css`, `simge.css` (tema.css'ten sonra, mobil.css'ten önce).
  Yeni exe derlenmeden canlıya girmez (stil listesi Rust'ta).
- **`araclar/arayuz_denetim.py`**: `simge.css` üretilen dosya olarak atlanır.
- **Çevrimdışı deneme:** Bootstrap 5, DevExtreme 26.1.3 (UYAP betiğindeki sürüm), SweetAlert2 11 ile galeri
  sayfası; 9 temada 1366×768 ekran görüntüsü ve karşıtlık taraması (eşik 3): bulgular düzeltildi, Koyu'daki iki
  3,00 değeri galerinin açık DevExtreme stilinden. Galeri betikleri depo dışında (scratchpad/galeri).
- **Yapılamayanlar:** canlı envanter (toplu sorgu sürüyordu, UYAP'a gidilmedi); `arayuz_denetim.py` çalıştırılamadı
  (bu bilgisayarda Python yok); telefon görünümü (`mobil.css` ile etkileşim) canlıda denenecek.

### Sabah yapılacak canlı denetim listesi

1. Yeni exe ile ana sayfa, sol menünün tamamı (sunucudan gelen menü simge adları eşlemede var mı?), Dosya
   Sorgulama, Evrak Gönder, Harç/Masraf, Tebligat, Duruşma, Takvim, Profil; her sayfa 1366×768.
2. Dosya penceresinin DEĞİŞMEDİĞİ (biçim katmanı dışında kalmalı; yalnız simgeler değişir).
3. Satır taşması: büyüyen düğme / girdi yüksekliği (34 px) UYAP formlarında satırı bozuyor mu?
4. Dokuz temada karşıtlık taraması (DESIGN.md kuralı) ve Koyu kipte UYAP'ın kendi koyu stiliyle birlikte görünüm.
5. Eşlemesi olmayan simge kalmış mı: konsolda `document.querySelectorAll('.fe[class*=icon-]')` ile adları topla.

### DESIGN.md için öneri ("Biçim" bölümü; kullanıcı onayı bekliyor)

- **UYAP'ın öğeleri bütün temalarda bizim biçimimizdedir (köşe 8 px düğme/girdi, 12 px kart/pencere, hap rozet;
  düğme 34 px; dolu = ana iş, çerçeveli = ikincil, yazı = üçüncül; gölge yalnız açılır öğede; simgeler kendi setimiz).
  Değerler `bicim.css` değişkenlerinden alınır; yeni kural sabit sayı yazmaz. "UYAP" ve "Koyu" temaları yalnız renk
  paletidir.** <!-- 13.12.2026: "Uyap ve koyu temalar için de geçerli olsun"; "simgeleri de değiştir" -->
