---
name: xml-duzenleyici
description: Bağımsız XML düzenleyici ruyap/araclar/xml_duzenle.html (10.12.2026); ruyap'a henüz bağlı değil, entegrasyon sonra
metadata:
  type: project
---

XML düzenleyici tek HTML sayfası olarak yazıldı: `Uyap Haricen Giriş/ruyap/araclar/xml_duzenle.html` (10.12.2026).
Kullanıcı kararı: teknoloji tek HTML (egui değil), hedef XML'ler: genel, UDF content.xml, UYAP toplu takip, kurum cevabı.
Ana koda **entegre edilmedi**; kullanıcı "sonra entegre ederiz" dedi (aday yer: web arayüzü ya da çekmece Araçlar sekmesi,
bkz. DESIGN.md).

**Why:** Kullanıcı önce bağımsız çalışan bir araç istedi; ana koda dokunmadan denensin.

**How to apply:**
- Entegrasyonda `:root`'taki Armonia değişkenleri sayfadan çıkarılıp tema.css'e bırakılabilir (aynı adlar: `--cu-t-*`, `--cu-vurgu*`).
- Tuzak: güncel Chrome `createElementNS` / `createAttributeNS`'te XML ad denetimini gevşetti (`1kötü` kabul ediliyor);
  sayfadaki `XML_AD` düzenli ifadesi bu yüzden var, kaldırma.
- Tuzak: Chrome `XMLSerializer` bildirimi kendisi de yazıyor; `metinHali()` onu atıp asıl bildirimi korur.
- UDF: panelden <content> metni değişince startOffset/length kendiliğinden kayar (udfKonumDuzelt; 10.12, kullanıcı isteği). Kural: yeni metin önceki parçaya, paragraf başındaysa sonrakine (sonraki yoksa öncekine). Enter paragrafı böler (udfParagrafDuzenle, 11.12; yeni paragraf öncekinin niteliklerini alır), satır sonu silinince sonraki paragraf katılır, boşalan paragraf silinir (hücrede son paragraf kalır). Kaynak görünümündeki elle düzenleme konumlara dokunmaz.
- Sınama: başsız Chrome + CDP betiği (bağımlılıksız Node). Bu Windows makinede Python yok, Playwright yok.
  Ayrıntı: [[arayuz-onizleme]].
