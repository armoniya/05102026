# Dava Takip Süreçleri — plan (13.12.2026, onay bekliyor)

Kullanıcı isteği: "icra takip süreçleri olarak yaptığımız işleri dava takip süreçleri olarak da yürütmemiz gerekecek.
Dava takip süreçleri icradan farklı; orada tebligat kontrol, 121 talebi gibi icraya özgü şeyler yok. Bu yüzden
özelleştirilmiş bir dava sistemi oluşturmamız gerekiyor."

## Kullanıcı kararları (13.12.2026)

- Kapsam: hukuk, idari yargı ve ceza, üçü birden.
- Ayrı bir "Dava Takip Süreçleri" sayfası (İcra sayfasında sekme değil).
- Dava işleri kendiliğinden kullanıcıya düşer ama onay ister; elle eklemek de mümkün.
- Keşif (UYAP ekranları) birazdan; önce keşif gerektirmeyen kısımlar planlanır.

## Bulgular (kod incelemesi)

- Veri modeli zaten çok yargı türlü: `dosya.yargi_turu` (Ceza 0, Hukuk 1, İcra 2, İdari 6…), `hukuk_dava_detay`
  (dava açılış türü, dava türleri, birleşen dosyalar, duruşma tarihi), `idari_yargi_detay` (konu, duruşmalı mı, YD,
  karar); roller arasında Davacı/Davalı/Sanık/Müşteki/Katılan var. `dosya_ayrinti_kaydet` (icra_kayit.rs) hukuk
  ayrıntısını yazabiliyor; idari ve ceza için yazıcı yok. Ceza ayrıntı tablosu yok.
- Akışların ve arayüzün neredeyse tamamı `yargi_turu = 2` sabitli: icra_api, icra_dosyalar, icra_guncelle
  (BIRIM_TURU2/3 sabit), tebligat/kesinleştirme/sorgu/haciz/talepler. `buroya_ekle.js` yalnız icra dairesi kartında.
- Paylaşılabilenler: İş Listesi (gorev; `tur='durusma'` var), onaya sun ve sorular, görüşme notları, telefonlar,
  belgeler/evrak, Tüm Evrakı İndir, safahat ve tahsilat-harç, dosya bağları, günlük raporun iş/görüşme/onay bölümleri,
  PDF altyapısı, resmî tatil tablosu.
- İş önerisi altyapısı var ama yalnız "iş kapanınca sonraki iş" için (`is_veri::sonraki_oneri`, `oneriden_ac`);
  kendiliğinden iş açan `is_otomatik.rs` onaysız açıyor ve icraya özgü. Adli tatil hiçbir yerde yok.
- `gerekceli_karar.rs` hukuk dosyalarını UYAP'tan listeliyor ama veritabanına yazmıyor (`_durum.json`).
- "Yaklaşan Duruşmalarım" UYAP ucu bilinmiyor (eski L8 işi).

## Genel yaklaşım

Ayrı sayfa (`enjekte/dava.js`), ortak altyapı. İcraya özgü modüllere dokunulmaz; ortak parçalardaki `yargi_turu = 2`
sabitleri parametreye dönüşür. UYAP verisi icradaki gibi kullanıcının oturumuyla, hız sınırlı açık isteklerle ve vekil
sunucuda yakalamayla alınır.

## Bölüm 1 — Keşif gerektirmeyen kısımlar (şimdi)

Sıra: D1 → D2 → D3 → D4 → D5 → D6. Her bölümden sonra test, kullanıcıya gösterim; exe ve yayın ayrı onayla.

**D1 — Veritabanı (şema 0053, tek göç):**
- `dosya.sorumlu_id` (kullanıcı; boşsa büroya ekleyen; dosya penceresinden değiştirilir). İcrada da kullanılabilir,
  ama icradaki mevcut sorumlu kuralı değişmez.
- `ceza_dava_detay` (suç/sevk maddeleri, tutukluluk, iddianame tarihi, karar; alanlar keşifte kesinleşir, şimdi esnek
  `ayrinti jsonb` ile).
- `durusma`: dosya, tarih-saat, salon/yer, tür (ön inceleme, tahkikat, sözlü yargılama, karar, keşif, bilirkişi…),
  sonuç notu, ara karar metni, kaynak (`elle` / `uyap`), giren kullanıcı.
- `dava_sure`: dosya, tür (cevap, cevaba cevap, bilirkişiye itiraz, istinaf, temyiz, kesin süre, diğer), başlangıç
  (tebliğ/tefhim) tarihi, hesaplanan son gün, elle düzeltilmiş son gün, kural, durum (açık / yerine getirildi /
  geçti / iptal), bağlı iş, kaynak.
- `sure_kurali`: yargı türü + süre türü → süre (gün/hafta/ay), adli tatil kuralı, açıklama; düzenlenebilir, hazır
  değerlerle dolar (icradaki `kesinlesme_kurali` gibi). Hazır değerler kullanıcıyla kontrol edilir.
- `adli_tatil`: yıl, başlangıç, bitiş (varsayılan 20 Temmuz – 31 Ağustos; düzenlenebilir).
- Öneriler ayrı tabloda (`is_oneri`; gorev.durum genişletilmedi: iş listesi sorguları "açık"ı durumdan sayar). Onaylanınca `gorev_ac` (konu `dava`).
- Dava karar zinciri: `dava_karar` (dosya, karar türü, karar tarihi, tefhim/tebliğ tarihi, kanun yolu, kesinleşme
  tarihi, üst mahkeme esas no).

**D2 — Öneri ve onay (dava işleri kendiliğinden düşer, onay ister):**
- Duruşma ya da süre girilince (elle şimdi, UYAP'tan keşiften sonra) `durum='oneri'` işler oluşur, sorumlusu dosyanın
  sorumlusu. Öneri iş listesinde sayılmaz, son gün uyarısı çalmaz.
- Duruşma için: "Duruşma hazırlığı" (N gün önce, varsayılan 3), "Duruşma" (o gün, saatli), "Duruşma sonucunu yaz"
  (ertesi gün). Süre için: "<süre adı> — son gün" (son günden 2 iş günü önce hatırlatma).
- İş Listesi'nde "Önerilen işler" alt sekmesi ve sayaç; her satırda Onayla / Düzenleyip onayla / Reddet; toplu onay.
  Onaylanınca `acik` olur. Reddedilen bir daha önerilmez (aynı duruşma/süre için).
- Duruşma tarihi değişirse bağlı öneriler/işler güncellenir (açık işin tarihi değişince sorumluya bildirim notu).
- Elle iş ekleme: dosya penceresinden ve Dava sayfasından, dava iş türleri listesiyle.
- Günlük rapor: onaylanan / reddedilen öneriler kişinin raporunda.

**D3 — Süre hesap motoru (`dava_sure.rs`):**
- Son gün = başlangıç + süre; hafta sonu ve resmî tatile denk gelirse sonraki iş günü.
- Adli tatil: yargı türüne göre kural tablosundan (hukukta tatile denk gelen süre tatil bitiminden itibaren uzar;
  idari ve cezada kendi kuralları; tutuklu ceza işleri gibi istisnalar kuralda işaretli). Kurallar kod sabiti değil,
  tablodan; hazır değerler kullanıcıyla birlikte doğrulanır.
- Birim testleri: tatil ve adli tatil sınırları, ay sonu, artık yıl.

**D4 — Dava Takip Süreçleri sayfası (`enjekte/dava.js`, DESIGN.md'ye göre):**
- Sekmeler: Dosya Listesi · Duruşmalar · Süreler · Kararlar ve Kanun Yolu · Diğer (Süre kuralları, Adli tatil,
  Resmî tatiller ortak).
- Dosya Listesi: yargı türü süzgeci (Hukuk / İdari / Ceza), mahkeme, esas no, taraflar (rol adlarıyla), sıradaki
  duruşma, en yakın süre, sorumlu. Sunucu ucu `dava_dosyalar` (icra_dosyalar'ın ortak sorgu parçaları paylaşılır).
- Duruşmalar: tarih sıralı liste + hafta görünümü; elle duruşma ekle / düzenle.
- Süreler: açık süreler son güne göre, kırmızı/amber işaret; elle süre ekle (kural seçilir, son gün hesaplanır).
- Kararlar ve Kanun Yolu: karar → tebliğ → istinaf/temyiz → kesinleşme zinciri; elle giriş şimdilik.
- Ana menüye/anasayfaya "Dava Takip Süreçleri" girişi.

**D5 — Dosya penceresinin dava sürümü:**
- Pencere `yargi_turu`na göre dava şablonunu açar; ortak bölümler (notlar, işler, telefonlar, belgeler, evrak,
  safahat) aynen.
- Nedir: mahkeme, esas no, yargı türü, dava/suç türü, taraflar ve vekilleri (Davacı/Davalı, Sanık/Müşteki/Katılan),
  dava değeri, sıradaki duruşma, birleşen/ilgili dosyalar, sorumlu.
- Ne oldu: duruşmalar ve ara kararlar, safahat, evrak, karar ve kanun yolu.
- Ne yapılacak: açık süreler, önerilen ve açık işler; elle duruşma/süre/iş ekleme.
- Görüşme notunda ödeme sözü alanı davada gizli. Arama ve anasayfa araması dava dosyasını da açar.
- Nedir / Ne oldu PDF'inin dava şablonu (aynı adaçayı tasarım).

**D6 — Günlük rapor:**
- Yeni bölümler: duruşmalar (o gün olan ve girilen), süreler (yaklaşan / yerine getirilen / geçen), kararlar,
  önerilerden onaylanan ve reddedilenler. PDF bölüm seçimine eklenir.

## Bölüm 2 — Keşiften sonra

- UYAP'ta mahkeme kartından "Büroya ekle" (`buroya_ekle.js` süzgeci, `karttan_kunye` yargı türü).
- Güncelleme akışının birim türü/yargı türü parametreli hâli: künye, taraflar, ayrıntı (hukuk/idari/ceza), safahat,
  evrak.
- Duruşmaların UYAP'tan gelmesi ("Yaklaşan Duruşmalarım" ya da dosya ayrıntısındaki duruşma tarihi) → D2 önerileri.
- Karar, gerekçeli karar ve tebliğin evraktan tanınması → `dava_karar` ve süre önerisi; `gerekceli_karar.rs`
  veritabanına bağlanır.
- Sonra: arabuluculuk; kazanılan davadan ilamlı icra takibine bağ.

## İlerleme

- 13.12.2026: D1 bitti ve D2/D3'ün sunucu tarafı yazıldı: şema 0053 (`sema/0053_dava.sql`), `src/dava_veri.rs`
  (duruşma/süre/karar kaydı, öneri üretimi, onay/ret, tarih değişince kayma, süre hesabı, geçen süreler). Testler:
  `dava_veri::tests` (süre hesabı) ve `veritabani::tests::uctan_uca` içinde `dava_veri::veritabani_senaryosu`.
  Sırada: uçlar (`dava_api`), İş Listesi "Önerilen işler" sekmesi, Dava sayfası (D4), dosya penceresi (D5), rapor (D6).
  `gecen_sureler` henüz bir zamanlayıcıya bağlı değil. 13.12 16:25 exe ile şema 0053 canlıda uygulandı (ekran yok).
- 13.12.2026 (ikinci adım): `src/dava_api.rs` uçları (`/__cu__/veri/is/dava_…`, `is_api::dagit` içinden; özetteki
  `oneri` sayısı), elle dava dosyası (`birim_id` `elle-…`; UYAP'tan alma gelince aynı mahkeme + esas no bu kayda
  bağlanmalı), İş Listesi "Önerilen işler" sekmesi (`isler.js`: Onayla / Reddet / toplu onay; tarih, saat ve sorumlu
  onaylarken değişir) ve `enjekte/dava.js` sayfası (Dosya Listesi, Duruşmalar, Süreler, Kararlar ve Kanun Yolu, Süre
  Kuralları + adli tatil; dosya paneli; süzgeçli tablolar). Test: `dava_api::veritabani_senaryosu` (uctan_uca).
  Tarayıcıda denenmedi; exe değişince kullanıcıyla denenecek. Sırada: D5, D6, `gecen_sureler` zamanlayıcısı, keşif.
- 13.12.2026 (üçüncü adım): CBS (yargi_turu 3) ve Arabuluculuk (25) dava yargı türlerine eklendi (sayfadaki yargı
  düğmeleri, elle dosya: CBS'de Müşteki/Şüpheli, arabuluculukta Başvurucu/Diğer Taraf). Kullanıcı ayrıca "icradaki gibi
  dosya listesi çekecek buton" istedi → aşağıdaki "Dava dosya listesi" planı, onay bekliyor.

## Dava dosya listesi (UYAP'tan) — plan, onay bekliyor

Dayanak: `gerekceli_karar.rs` hukukta çalışan akış: `yargiBirimleriSorgula_brd.ajx {yargiTuru}` → mahkeme türleri
(`tablo` kodu), `search_phrase_detayli.ajx {dosyaDurumKod, pageSize, pageNumber, birimTuru2: <tür>, birimTuru3:
<yargiTuru>}` → dosyalar. Ceza (0), CBS (3), İdari (6), Arabuluculuk (25) için aynı istek denenmemiş: ilk çalıştırma
kullanıcıyla birlikte (keşif), yanıt biçimi farklıysa düzeltilir.
- Düğme: Dava sayfası araç çubuğunda "Dosya listesini UYAP'tan al…": yargı türleri ve Açık/Kapalı seçilir, önce tahmini
  istek sayısı gösterilir, onayla başlar; ilerleme / durdur / doğrulama (captcha) icradaki toplu iş panelindeki gibi.
- Yazılan: künye (`icra_veri::dosya_kunyesi_kaydet(rec, Some(yargi))`), isteğe bağlı taraflar
  (`dosya_taraf_bilgileri_brd.ajx`, dosya başına 1 istek). Aynı mahkeme + esas no'lu `elle-` kaydı UYAP kaydına
  bağlanır (duruşma / süre / karar / işler taşınır).
- Hız ve mola `evrak_toplu::_uyap` kapısından (gerekceli_karar ile aynı).

### Dava dosya listesi — yapıldı (13.12.2026, exe'ye girmedi)
- `src/dava_liste.rs` + `jobs.rs` yolu `/__uyap_agent__/dava_liste` (POST'lar `toplu_is_acik` kapısında).
- Akış üç adım, her biri kullanıcı düğmesiyle: (0) seçilen yargı türlerinin mahkeme türleri (yargı başına 1 istek) →
  durum `onay`, tahmin = tür × durum istek; (1) `/<id>/devam` dosya listesi, `dosya_kunyesi_kaydet(..., Some(yargi))`,
  aynı mahkeme (`gunluk_rapor::daire_anahtari`) + yargı + yıl/sıra'lı `elle-` kayıt birleşir (duruşma, süre, karar,
  öneri, görev, belge, not taşınır; detay tablosu yoksa taşınır; elle kayıt silinir); (2) durum `secim`: tarafı
  olmayanlar için `/<id>/taraflar` (dosya başına 1 istek, 25'te bir 45 sn mola).
- Arayüz: `dava.js` başlıkta "Dosya listesini UYAP'tan al…", seçim kutusu, `#cu-dava-is` ilerleme kutusu (durdur,
  turnstile doğrulaması, uyarılar). Bitince liste yenilenir.
- Denenmedi: CBS (3), ceza (0), idari (6), arabuluculuk (25) için `yargiBirimleriSorgula` / `search_phrase_detayli`
  yanıtı. İlk çalıştırma kullanıcıyla keşif; uyarılar kutuda görünür.
