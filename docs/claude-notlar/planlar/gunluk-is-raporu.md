# Günlük İş Raporu (09.12.2026)

Kullanıcı isteği: "Bu programda günlük yaptığım çalışmaları, gönderdiğim talepleri; sonuçlarını (ret ya da kabul
olarak, talep içeriği ve sonuç metni içeriği ile), iş listesinde ertelediğim, olumlu ya da olumsuz tamamladığım
(gerekçesi ile birlikte) işleri Günlük iş raporu olarak pdf hazırlayacak bir modül … patronum cokluuyap.com üzerinden
menü olarak da görebilsin. Dosyaları UYAP'tan ve bizim dosya penceremizi açabileceği şekilde."

## Kullanıcı kararları

| Konu | Karar |
| --- | --- |
| Eksik metinler | Rapor hazırlanırken indirilir: önce istek sayısı gösterilir, onaydan sonra başlar. İndirilen belge bir daha istenmez. |
| Kim neyi görür | Yönetici herkesi, üye yalnız kendini görür (sunucu zorlar). |
| Dosya açma | Ekranda "Dosya penceresi" ve "UYAP'ta aç" düğmeleri; PDF'te dosya numarası bağlantıdır ve indirildiği adrese döner. |
| Arşiv | İstenince + gün sonu arşivi (varsayılan 18:30). Program o saatte kapalıysa açılınca eksik günler tamamlanır (7 gün geriye). |

## Parçalar

- **Veri:** `src/gunluk_rapor.rs`.
  - `rapor()` Taleplerim satırlarından (`icra_haciz_liste::satirlari_oku_rapor`, `TalepBag`) aralıkta gönderilen ve sonuçlanan talepleri alır.
  - Talep metni sırayla şuradan gelir: gönderim kaydının `evrak_metni`, yoksa talep belgesinin `talepAciklama`'sı, yoksa konu.
  - Sonuç metni tensip belgesinin `kararAciklama`'sından gelir.
  - İş Listesi'nden durum olayları (tamamlandı / onaya / iptal, not ile) ve ertelemeler eklenir.
  - Gizli iş yalnız sahibine görünür.
  - Şemalar: 0048 `haciz_talebi_gonderim.evrak_metni`, 0049 `gunluk_rapor_arsiv`.
- **Uçlar:** `src/icra_api.rs`.
  - `GET gunluk_rapor?bas&son&personel`
  - `GET gunluk_rapor_arsiv[?gun&personel]`
  - `POST gunluk_rapor_ayar {arsiv_saati}`: yalnız yönetici.
  - `GET gunluk_rapor_pdf?…&kok=<location.origin>`: ikili yanıt; `gun` verilirse arşivden.
- **PDF:** `pdf_modeli()` raporu `dosya_pdf` modeline çevirir.
  - Hücre `{"m","l"}` bağlantılı olur, tabloya `"o"` (oranlar) ve `"boyut"` verilebilir.
  - `udf_pdf` `link` niteliğini PDF'te `/Link /URI` notuna çevirir.
  - Bağlantının biçimi `<kok>/#cu-dosya=<id>`. Kök yalnız http(s) adresi olabilir; yol ve sorgu taşımaz.
- **Ekran:** `uyap_core/enjekte/rapor.js`; yükleme listesi `_EK_BETIK_DOSYALARI`.
  - Sol menüde İş Listesi'nin altında yer alır; görev çubuğunda kaynağı 'rapor'.
  - Bugün / Dün / Bu hafta seçilebilir; aralık en çok 31 gün.
  - Yönetici kişi seçer.
  - Gün sonu arşivi seçilebilir; arşiv saatini yönetici değiştirir.
  - Her tabloda sütun başlığı süzgeci ve etiketleri var.
  - `#cu-dosya=<id>` sessionStorage'a alınır; dosya penceresi hazır olunca açılır.
- **cokluuyap.com'dan bağlantı:** UYAP orada `webapp/index.html`'in içindeki iframe'de (`/giris`) açılır; adresteki
  işaret iframe'e geçmez. Bu yüzden `index.html` açılışta `#cu-dosya=<id>`'yi `sessionStorage.cuRaporDosya`'ya yazar
  (aynı origin'deki iframe de görür) ve adresten siler.
  - Tanıtım ekranı atlanır, giriş formu "bağlantıdaki dosyanın penceresi gelir" notuyla açılır.
  - Tünel hazır olunca UYAP zaten kendiliğinden açılır (`render` → `openApp`).
  - `rapor.js` bağlantıyı 5 dakika boyunca bekler; sol menü ve `__cuDosyaPenceresi` hazır olunca açar.
  - Yayın: `webapp` değişikliği `vendor_deploy` deposuna kopyalanıp gönderilir (exe ile gelmez).
- **Açık sekmede açma:** bağlantı önce bu tarayıcıda açık, giriş yapılmış bir Çoklu UYAP sekmesine sorulur.
  - Kanal: `BroadcastChannel "cokluuyap-dosya-ac"`. İstek `{tur:'rapor-dosya', dosya, id, kaynak}`, yanıt `{tur:'alindi', id}`.
  - Soran: cokluuyap.com'da `index.html`; `127.0.0.1`'de `rapor.js`'in kendisi. Dinleyen: `rapor.js`.
  - Birden çok sekme açıksa yalnız biri açar (`localStorage.cuDosyaAcKilit`, son yazan kazanır).
  - Yanıt 1,2 sn'de gelmezse bugünkü yol izlenir: giriş, sonra dosya.
  - Açılan sekmenin başlığı 15 sn "📂 Dosya açıldı" olur. Tarayıcı sekmeyi öne getirmez; kullanıcı kendisi geçer.
  - Yeni sekmede "Bu sekmeyi kapat" ve "Bu sekmede giriş yap" düğmeleri çıkar.
  - İş Takip'in eski `{tur:'ac', dosya:<UYAP kartı>}` isteğini de aynı dinleyici karşılar; eskiden dinleyen yoktu.
- **Eksik metin indirme:** her belge için `icra_guncelle /dosya {belge:{evrak_no}}` işi sırayla çalışır.
  - Tahmin: dosya × 3 + belge sayısı kadar istek, istek başına 3,5 sn.
  - Durdurulabilir.
- **Arşiv döngüsü:** `gunluk_rapor::arsiv_baslat()` dakikada bir çalışır ve UYAP'a istek atmaz.
  - Ofis paylaşımı başlayınca başlar (`office_agent.rs`, `is_isaret::baslat` yanında).
  - İşsiz gün de yazılır, ama arşiv listesinde görünmez.

## Sınama

- Birim sınamaları: `gunluk_rapor::tests` (kapsam, yetki, PDF bağlantısı ve kök).
- Uçtan uca: `veritabani::tests::uctan_uca` → `gunluk_rapor::veritabani_senaryosu`, gerçek PostgreSQL ile.
- Önizleme: sahte veriyle başsız Edge, 1366×768, açık ve koyu tema, süzgeç kutusu ve onay kutusu.
  - Python yokken bu yol kullanılır: deneme sayfası scratchpad'de durur, depoya girmez.

## Açık kalanlar

- Haciz gönderenleri (maaş, banka, varlık, alacak) `evrak_metni` yazmıyor. Bu talepler için metin belgeden gelir.
- "Evrak okunamadı" hatasının asıl nedeni doğrulanmadı. Yeniden olursa `tani/talep_*.udf` dosyasına bakılır.

## 12.12.2026 eklenenler

Kullanıcı isteği: "o gün açılan takipler (o kullanıcının oturumu ile açılmış olanlar), yapılan telefon görüşmeleri, onaya
sunulan hususlar ve yapılan işler eklensin … pdf çıkarken de nelerin görünüp görünmeyeceği raporu oluşturan kullanıcı
tarafından seçilebilsin." Ek: "dosya tarafları da raporda görüntülensin"; PDF bağlantısı 127.0.0.1 değil cokluuyap.com.

| Konu | Karar |
| --- | --- |
| Yapılan işler | İş Listesi'nde tamamlananlar (ayrı tablo) + programdaki UYAP işleri + elle iş kaydı |
| Görüşmeler | Bütün şekiller; görüşmeyi yapan büro kullanıcısının, yoksa notu yazanın raporunda |
| Onaya sunulanlar | İşler + belgeler + onay isteyen ertelemeler; sonuç ve onaylayan |
| Açılan takipler | Daire, esas no, taraflar, ödenen harç; harç ödendiği anda, ek istek yok; geçmiş günler boş |

- Şema 0050: `takip_acilis` (yeni_takip::yakala yazar, isteğin hesabı; uyap_proxy + office_agent), `guncelleme_kaydi`
  `hesap / dosya_id / dosya_sayisi` (icra_guncelle: `baslat(.., yapan)`, kuyruk `yapan`, `kayit_ac_kim`),
  `gunluk_is_kaydi` (uçlar `POST gunluk_is_kaydi`, `POST gunluk_is_kaydi_sil`; yalnız kendi kaydı, en çok 7 gün geriye).
- Onay sonucu: `onayda` olayından sonraki ilk durum olayı (tamamlandi → Onaylandı, acik/devam → Geri gönderildi, kendisi
  verdiyse Geri çekildi). Onaylayanın raporunda iş "Onaylayarak tamamladı". Erteleme: `bekliyor` ya da karar veren ≠
  isteyen → Onaya sunulanlar; doğrudan erteleme "Ertelenen işler"de.
- Açılan takip dosyaya daire + esas noyla bağlanır; `daire_anahtari` i/ı/İ/I farkını yok sayar (UYAP iletisi "Izmir … Icra").
- PDF: `gunluk_rapor_pdf?…&bolumler=ozet,takip,talep,talep_metin,gorusme,onay,tamam,uyap,elle,ertele,iptal`; seçim
  `localStorage.cuRaporPdfBolumleri`. Bağlantı kökü sabit `BAGLANTI_KOKU = https://www.cokluuyap.com` (istemcinin `kok`
  parametresi artık kullanılmıyor). Eski arşivlerde onaya gönderilenler `isler`de (durum onayda): PDF ve ekran onları
  "Onaya sunulanlar"da gösterir.
- Ekran: bölümler katlanır (bütün kişilerde), "İş kaydı ekle" formu sayfanın içinde (büro dosya araması `dosya_ara`),
  "PDF indir…" seçim kutusu. Önizleme: başsız Edge, sahte veri, 1366×768, açık / koyu. Tuzak: başsız `--screenshot`
  pencereyi yeniden boyutlandırır, `resize` açık kutuları kapatır; önizlemede resize dinleyicisi kapatılır.

## 12.12.2026 akşam: sorular ve PDF düzenleme ekranı

- **Soru sorarak onaya sun** (ayrıntı: hafıza `onaya-sun-sorular.md`). Raporda tür "Soru"; Not sütununda "1. soru /
  Yanıt: … (kim, ne zaman)" ya da "(bekliyor)"; PDF'te "Onaya sunulan" hücresi `#cu-is=<id>` bağlantısı ("Yanıtla / incele").
- **PDF öncesi düzenleme ekranı** ("PDF indir…"): raporun kopyası; bölüm kutuları (seçim `cuRaporPdfBolumleri`'nde
  kalır), satır başına Çıkar / Geri al, metin alanları yerinde düzeltilir, "Değişiklikleri geri al", "Vazgeç".
  `POST gunluk_rapor_pdf {rapor, bolumler, duzen}`; sunucu üye için `suz`, sonra `ozet_yeniden` (özet sayıları çıkarılan
  satırlardan düşer), PDF sonunda "Bu rapor hazırlayan tarafından düzenlendi: N satır çıkarıldı, M metin değiştirildi."
  Veritabanı ve arşiv değişmez. Sorular düzenleme ekranında değiştirilmez, olduğu gibi PDF'e girer.
