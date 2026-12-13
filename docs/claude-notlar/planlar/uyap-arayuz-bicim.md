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
