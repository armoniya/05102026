# Dava dosya penceresi, duruşmalar, İş Listesi şablonları, Armonia Yazı gönderimi — plan (15.12.2026, onay bekliyor)

Dayanak: `docs/15.12.2026 hukuk dosyası keşfi.md` (UYAP sayfa kodu + tek asliye hukuk dosyasında 12 okuma isteği) ve
`dava-takip.md` (D1–D4 yazıldı: şema 0053, `dava_veri.rs`, `dava_api.rs`, `enjekte/dava.js`, "Önerilen işler").

Kullanıcı kararları (15.12.2026):
- Duruşmalar **günde bir kez**, **önümüzdeki 60 gün** (30 günlük 2 istek). Girişte yakalama yok (sonra düşünülebilir).
- Duruşma ↔ dosya eşlemesi **birim (birimId) + dosya numarası**; taraf adlarıyla eşleme yapılmaz.

Öncelik: UYAP'ı yormamak, sonra sadelik. Pencere açmak, süzmek, sıralamak veritabanından; UYAP'a yalnız günlük iş ve
açık düğmeyle.

## Aşama 1 — Duruşmalar UYAP'tan (günde bir, 2 istek)

- **Şema 0057:** `uyap_durusma` (UYAP'ın gördüğü duruşma; `kayit_id` birincil anahtar, birim_id, mahkeme, dosya_no,
  dosya_tur_kod, birim_turu2, tarih_saat, islem_turu, islem_sonucu (+ açıklama), taraflar jsonb (yalnız gösterim),
  e-duruşma alanları, dosya_id [eşleşirse], ilk / son görülme). `durusma` tablosuna `uyap_kayit_id` (tekil) eklenir.
  `birim.turu2` doğru mahkeme türü koduyla güncellenir (yanıttaki `birimTuru2`; kart açarken boş arama / 9 liste
  isteği biter).
- **Sorarak alma** (kullanıcı kararı 15.12.2026; kendiliğinden arka plan işi YOK): UYAP oturumu açılınca sayfada
  "Duruşma listesini UYAP'tan alayım mı? (2 istek)" kutusu. Öğleden önce bir kez, öğleden sonra bir kez sorulur; o
  yarım günde liste alınmışsa (büroda herhangi biri almışsa) sorulmaz; "Şimdi değil" denirse o yarım günde o
  tarayıcıda yeniden sorulmaz. Alınan aralık: bugün → +29, +30 → +59 (2 istek, 3–4 sn arayla). Son alım veritabanında.
  Dava sayfasında "Duruşmalar: bugün 09:12'de alındı · Şimdi UYAP'tan al (2 istek)".
  (İleride duruşma gününde duruşma sonrası işler ayrıca açılacak; bu yüzden her açılışta sormaya gerek yok.)
- **Eşleme:** `birimId` + dosya numarasının yıl / sırası (yenilenmiş dosyada "2026/5683 - ( 2022/11833 )" iki numara
  da denenir). Eşleşen duruşma `durusma`ya (kaynak `uyap`) yazılır / güncellenir → mevcut D2 önerileri (hazırlık,
  duruşma, sonuç yazma) kendiliğinden; tarih değişince öneriler kayar.
- **Listede artık görünmeyen** gelecek tarihli duruşma silinmez: "UYAP listesinde görünmüyor (ertelenmiş / düşmüş
  olabilir)" işaretiyle kalır.
- **Büroda olmayan dosyanın duruşması:** Duruşmalar sekmesinde ayrı grupta görünür, yanında "Büroya ekle".
- Ceza duruşmaları da aynı listede: hukuk ve ceza birlikte işlenir.

### Aşama 1 durumu (15.12.2026, kod yazıldı; exe'ye girmedi, commit yok)
- `src/sema/0057_uyap_durusma.sql` (uyap_durusma, uyap_durusma_alim; durusma.uyap_kayit_id / uyap_sonuc / uyap_gorunmuyor).
- `src/dava_durusma.rs`: iş (`/__uyap_agent__/dava_durusma`, avukat oturumu başına 2 istek), eşleme birimId + yıl/sıra
  (iki yönde, yenilenen numara dahil; aynı numarada önce dosya türü, sonra açık dosya), durusma yazımı (UYAP kimliğiyle
  günceller; kullanıcı durumu değiştirdiyse tarih/durum korunur; aynı gün elle girilmiş kayda bağlanır), öneriler
  `durusma_onerileri`, görünmeyen işareti, birim.turu2 düzeltmesi, `buroda_olmayan` listesi, `buroya_ekle` (UYAP'a
  istek yok; `dava_liste::kaydet` ile elle kayıt birleşir).
- `dava.js`: sağ altta soru kartı (yarım gün anahtarı localStorage `cuDurusmaSoru`; büroda o yarım günde alındıysa
  sorulmaz; UYAP açıldıktan 4 sn sonra), Duruşmalar sekmesinde şerit + "UYAP listesinde yok" çipi + "Büroda dosyası
  olmayan duruşmalar" tablosu (UYAP'ta aç / Büroya ekle…).
- `uyap_proxy.rs` tazeKart: `birimTuru2` biliniyorsa önce o denenir.
- Eksik: büro veritabanındaki kartlar (`icra_api::uyap_karti`) henüz birimTuru2 taşımıyor; Ceza / idari türlerinde
  duruşma yanıtı canlıda denenmedi (yalnız hukuk görüldü).

## Aşama 2 — Dava dosya penceresi (kendi penceremiz)

- **"Dosyayı UYAP'tan al" (dava):** ayrıntı + taraflar + safahat + evrak listesi = **4 istek** (UYAP dosya kimliği
  yoksa +1 arama). Yazılan: `hukuk_dava_detay` (+ açılış türü adı, ilgili / birleşen dosyalar, keşif ve ön inceleme
  tarihleri; şema 0057'de), taraflar, `dosya_safahat`, `evrak`. Ayrıntıdaki sıradaki duruşma tarihi de `durusma`ya.
- **Pencere** (`dava.js`, icra penceresiyle aynı üç sekme ve tasarım; ortak parçalar: notlar, telefonlar, işler,
  belge penceresi, Yazı):
  - **Nedir:** mahkeme, esas no, dava türü, açılış türü, durum, sıradaki duruşma (tarih, saat), ilgili / birleşen
    dosyalar, taraflar ve vekilleri (rol adlarıyla), sorumlu.
  - **Ne oldu** (açılır bölümler): Duruşmalar ve zabıtlar · Dilekçeler (gelen / giden) · Bilirkişi · Tebligatlar ve
    muhtıralar · Harç, masraf, reddiyat · Safahat (harç hesaplama satırları varsayılan gizli) · Belgeler (tüm evrak;
    önceki / tevzi dosyalarınınki ayrı grupta). Evrak türleri evrak listesindeki `tur` adından gruplanır.
  - **Ne yapılacak:** açık süreler, önerilen ve açık işler, "Dilekçe yaz", elle duruşma / süre / iş.
- Ana sayfa araması ve Dava sayfası, büroda kayıtlı dava dosyasını UYAP kartı yerine bu pencerede açar (UYAP'ın
  kartı başlıktaki düğmeyle açılabilir kalır).

### Aşama 2 durumu (15.12.2026, kod yazıldı; testler geçti; exe'ye girmedi, commit yok)

- Sunucu: `icra_guncelle` tek dosya işi dava dosyasını mahkeme türü koduyla arar (`dava_veri::mahkeme_turu_kodu`; tür
  bilinmiyorsa açık hata). Dava dosyasında borçlu listesi ve tebligat evrakı atlanır.
- `icra_kayit::dosya_ayrinti_kaydet`: hukukta bütün `hukuk_dava_detay` sütunları; cezada yanıt `ceza_dava_detay.ayrinti`.
  Sıradaki duruşma Duruşmalar'a bir kez yazılır (kaynak `uyap`; o gün kayıt varsa dokunulmaz).
- `dava_api` "dosya": `detay` (UYAP ayrıntısı; elle dosyada `alinma` boş). Duruşma satırında `uyap_sonuc` ve
  `uyap_gorunmuyor`. `icra_api` künyesinde `yargi_kod`; dava dosyasında kart `birimTuru2` mahkeme türü kodu.
  Evrak listesinde `tip` (GLN / GDN).
- icra.js dava kipi (`davaMi`, `dvNedir`, `dvOldu`, `dvYapilacak`): başlıkta "Dosyayı UYAP'tan al (5 istek)". Ne oldu:
  duruşmalar ve zabıtlar, dilekçeler (gelen / giden), bilirkişi, tebligatlar ve muhtıralar, harç / masraf / reddiyat,
  kararlar, safahat (harç hesaplama satırları gizli, seçilince görünür), belgeler, iletişim notları. Ne yapılacak: açık
  süreler, yaklaşan duruşmalar, bu dosyanın önerileri (onayla / reddet), iş listesi.
- dava.js: formlar bağlamlı; `window.__cuDavaFormu(dosya, tur, kayit, bitince)` pencereden açar; liste satırı pencereyi
  açar, kapanınca Dava Takip'e döner (`__cuDosyaPenceresi(id, geri)`). Ana sayfa araması büroda kayıtlı her dosyayı
  pencerede açar; İş Listesi'ndeki dava önerisinde "Dosya penceresi".
- Belgeler grupları (16.12.2026, şema 0058 `evrak.dosya_grubu`): UYAP evrak listesi grupludur (`"<no>(<tür>)"`);
  `icra_tebligat::evraklari_duzle` grup adını `_grup` olarak evraka yazar, `evrak_listesi_kaydet` saklar (gelmezse
  kayıtlıyı korur). `evrak_belge::dosya_evraklari` yalnız dava dosyasında `diger_dosya` verir (kendi grubu: numarası
  dosya numarası olan, tevzi olmayan; yoksa en kalabalık). Pencere: türe göre bölümler yalnız kendi evrakından;
  Belgeler'de "Önceki dosya: …" / "Tevzi dosyası: …" ayrı tablo. İcra penceresi değişmez (talimat grubu dahil tek liste).
  Keşif örneğinde gruplar arasında birim evrak no çakışması yok (325 evrak, 325 ayrı no); çakışırsa `uq_dosya_evrak`
  yüzünden biri ötekinin üstüne yazılır — görülürse anahtar `evrakId`'ye taşınmalı.
- Önizleme (exe'siz): `cargo test --lib icra_api::onizleme::dava_penceresi -- --ignored --nocapture` uydurma veriyle
  geçici veritabanı kurar, sayfayı `araclar/dava_onizleme.html` ile 8899'da sunar; Chrome `--headless --screenshot`.
  1366×768 açık / koyu görüldü. Pencereyi açmak UYAP işi başlatmaz (yalnız durum GET'i). İletişim notları ucu
  önizlemede yok (hesaplı dağıtıcı). `arayuz_denetim.py` kuralları Node ile çalıştırıldı: 0 bulgu.
- Kalan: canlı salt okuma denemesi (bir hukuk + bir icra dosyası; dilekçe yok), yeni exe. Exe değişiminden önce DB
  yedeği (şema 0058 açılışta uygulanır).

## Aşama 3 — İş Listesi şablonları (öneri olarak düşer, onay ister)

Kaynak: evrak listesi alındığında **yeni gelen evrak** (öncekiyle fark) ve duruşma listesi. Hepsi `is_oneri`.

| Olay | Önerilen iş | Süre |
|---|---|---|
| Yeni duruşma / tarih değişti | Duruşma hazırlığı · Duruşma · Duruşma sonucunu yaz | mevcut D2 kuralları |
| Yeni Duruşma / Ön İnceleme / Tensip Zaptı | Zaptı oku, ara kararları işle | 1 iş günü |
| Yeni Bilirkişi Raporu | Bilirkişi raporuna beyan / itiraz | tebliğden 2 hafta (`sure_kurali`) |
| Yeni Muhtıra / tebliğ mazbatası | Tebliğ edilen işi belirle, süreyi başlat | kullanıcı süre türünü seçer |
| Gerekçeli karar tebliği | İstinaf / temyiz son günü | `sure_kurali` |

Tebliğ tarihi önce evrak tarihinden önerilir, kullanıcı onaylarken düzeltir. Zabıt metninden ara kararı ve kesin süreyi
kendiliğinden okumak sonraki adım: önce bir zabıt açılır (keşif, 1 istek), metin biçimi görülünce yazılır.

## Aşama 4 — Armonia Yazı ile dava dosyasına gönderim

- Dava penceresinde "Dilekçe yaz" → editör o dosyaya bağlı açılır (icradaki `__cuYaziYeni` yolu).
- **Şablonlar** UYAP evrak türüne bağlı: Beyan, Bilirkişi Raporuna İtiraz / Karşı Beyan, Mazeret, Süre Uzatım,
  Cevap / Cevaba Cevap / İkinci Cevap, Delil, Tanık Bildirim, İstinaf / Temyiz Başvuru, Süre Tutum. Gönderirken
  tür önceden seçili gelir (`turKodu`); "ilgili evrak" isteyen türlerde (süre tutum sonrası istinaf / temyiz) evrak
  seçilir.
- Gönderimden önce masraflı tür denetimi (`odeme_alinacak_evrak_listesi`, 1 istek; masraflıysa gönderilmez, UYAP'ın
  ödeme ekranına yönlendirilir — icradaki kural). İki adımlı onay, yalnız ofis bilgisayarında (mevcut kural).
- Şablon metinleri kullanıcıdan / büronun örneklerinden gelir; ilk sürümde boş iskelet + dosya künyesi.
- Gönderim canlıda yalnız kullanıcının seçtiği gerçek bir dilekçeyle denenir (kullanıcı 15.12'de "dosyaya dilekçe
  gönderme" dedi; keşif ve testlerde gönderim yok).

## İstek özeti

| İş | UYAP isteği |
|---|---|
| Günlük duruşmalar | 2 / gün |
| Dosyayı UYAP'tan al (dava) | 4 (+1) / dosya, düğmeyle |
| Pencere açmak, süzmek, öneriler | 0 |
| Evrak gönderimi | 1 denetim + gönderim |
| Kalan keşif (zabıt içeriği, masraflı türler) | 2, ilgili aşamanın başında |

## Sıra ve teslim

Aşama 1 → 2 → 3 → 4. Her aşamadan sonra birim / uçtan uca test ve tarayıcı önizlemesi (1366×768, temalar),
`arayuz_denetim.py`, kullanıcıya gösterim. Exe, commit ve yayın ayrı onayla.

## Açık sorular (kullanıcıya)

1. Kod nerede yazılacak? Çalışan exe çok avukatlı kopyadan (`C:\dev\cokluuyap-coklu-avukat`) derlenmiş; ana klasör
   (`05102026-cokluuyap`) geride. İş hangisinde sürsün?
2. Günlük duruşma işi hangi saatte? (Öneri: UYAP oturumu açıldıktan sonraki ilk sakin an, 08:30'dan önce değil.)
3. Dilekçe şablonlarının metni: büronun örnekleri var mı?
