---
name: taraf-telefon
description: "Taraf telefonları (şema 0051, taraf_telefon.rs): kişiye bağlı çok numara, ulaşılamıyor işareti, görüşme notundaki numara kendiliğinden eklenir; 12.12 kaynakta, exe'de değil"
metadata:
  type: project
---

12.12.2026 kullanıcı: "Görüşme kaydına görüşme yapılan telefon numarasını da ekleyelim. Hatta veritabanında borçlu
verileri içinde borçlunun telefon numarası da olmalı."

Kullanıcı kararları (soru penceresi):
- bir kişinin birden çok numarası olur, her birinin açıklaması da;
- bütün taraflara eklenebilir;
- görüşme notundaki numara görüşülen tarafa kendiliğinden eklenir;
- yanlış numara silinmez, "Ulaşılamıyor" diye işaretlenir ve işaret geri alınabilir.

- Tablo `taraf_telefon`:
  - `taraf_id` (kişiye bağlı, kişinin bütün dosyalarında görünür), numara, açıklama;
  - kaynak elle / gorusme, ekleyen_ad, ulasilamiyor ve işaretleyen;
  - UNIQUE (taraf_id, numara).
- `iletisim_notu.telefon` alanı eklendi.
- Numara yalnız rakamla saklanır: TR numarası `0XXXXXXXXXX`, yabancı numara `+…`. Ekranda "0532 123 45 67" biçiminde
  görünür (`numara_coz` / `numara_metni`).
- Uçlar:
  - `POST taraf_telefon {bag, numara, aciklama}`;
  - `POST taraf_telefon_durum {id, ulasilamiyor}`;
  - `iletisim_notu` için yeni alanlar `telefon` ve `taraf_bag` (dosya tarafı kimliği, herhangi bir rol; borçlu iş bağı
    olan `taraf_id` ayrı kalır). Yanıtta `telefon_eklendi` döner.
- Okuma: dosya ayrıntısında `taraflar[].telefonlar`.
- Ekran:
  - dosya penceresi → Nedir → Dosya tarafları: "Telefon" sütunu (Ad'dan sonra), "Numara ekle" formu, "Ulaşılamıyor" /
    "Geri al" düğmesi;
  - not formunda "Telefon" alanı; öneri listesi görüşülen tarafın numaralarıdır.
- Günlük raporda (ekran ve PDF) görüşmenin altında numara görünür.

**Why:** borçluyu arayan personelin numarayı her seferinde aramaması; yanlış numaranın geçmişi kaybolmasın.

**How to apply:** UYAP taraf verisinde telefon yok; numara yalnız elle ya da görüşmeden gelir. Birim (277) ve uçtan uca
sınamalar geçti. Ekran başsız tarayıcıda görülmedi (icra.js önizlemesi Python istiyor), canlı denenmedi. İlgili:
[[gunluk-rapor-bolumleri]], [[exe-degisim-adimlari]].
