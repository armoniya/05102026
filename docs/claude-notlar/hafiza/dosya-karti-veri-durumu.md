---
name: dosya-karti-veri-durumu
description: "Kendi dosya kartımız için büro veritabanında ne var / ne eksik (29.11.2026 yedeği sayımı); rapor docs altında, beş karar sorusu kullanıcıda"
metadata:
  node_type: memory
  type: project
  originSessionId: a52dbb5b-d852-4b62-98a7-e7741f881b39
  modified: 2026-11-29T01:23:08.830Z
---

Kullanıcı 29.11.2026 gecesi "dosya kartı için veritabanındaki tabloları incele" dedi (üçüncü iş: kendi dosya penceremiz). Rapor: `docs/29.11.2026 dosya kartı için veritabanı incelemesi.md`; sorgular `C:\dev\dk_sql\s1…s7.sql` (kişisel veri yok).

Sayımlar (29.11.2026 00:46 yedeği; canlı şema 22):
- 45.694 dosya; açık icra 7.032 (6.755 icra, 157 talimat, 120 MTS). Kapalı dosyalarda künye dışında neredeyse veri yok.
- Açık icrada dolu: künye 7.032, taraf + vekil 6.912, takip türü 6.753 (alacak toplamı, vekâlet, harç da), tebligat 6.673 dosya (69.609 kayıt), olay geçmişi 4.442, iş 147 dosya. Bu bölümlerin hepsi 6.525 dosyada (%93) dolu → kart UYAP'a gitmeden çizilebilir.
- Evrak listesi yalnız 1.166 açık dosyada (%17); tebligat işi çalıştıkça dolar (aynı istek).
- HİÇ ALINMAMIŞ (tablo var, 0 satır): `dosya_safahat`, `dosya_tahsilat_harc`, `dosya_reddiyat`, `icra_dosya_hesabi`. UYAP uçları: `dosya_safahat_bilgileri_brd`, `dosya_tahsilat_reddiyat_bilgileri_brd`, `dosya_hesap_bilgileri` (dosya başına 1'er istek).
- Hiç dolmamış alanlar: taraf adresi / e-tebligat / KEP / IBAN, tüzel kişi vergi-MERSİS (kod yazıyor ama UYAP yanıtında gelmemiş), vekil baro sicili, takipte faiz / masraf / yapılan tahsilat.
- Canlıya 29.11.2026 exe değişimiyle geldi (şema 23–34; ilk PIN girişinde uygulanır): sorgular, haciz zinciri, dosya bağları (yerel hesapla 303 bağ; 230'u onay bekleyecek).
- `resmi_tatil` BOŞTU: süre hesapları bayram bilmiyordu (arayüze tek tıkla sabit tatil ekleme kondu).

**Kullanıcı onayı (29.11 sabah, "Uygun"):** kart kayıtlı veriyi gösterir, açılınca UYAP'a kendiliğinden istek gitmez; safahat / tahsilat / dosya hesabı toplu alınmaz (≈ 21.000 istek), yalnız karttaki "Güncelle" ile (kart başına 3 istek) alınıp saklanır. Raporun öteki dört sorusu (kapalı dosyada ne görünsün, serbest not, adres kaynağı …) yanıtlanmadı.

**How to apply:** kart tasarlarken raporu oku; bölüm → tablo eşlemesi orada. Eski ders geçerli: karta bağlı eklentiler ve hız korunmalı ([[uyap-karti-korunur]]). İlgili: [[buro-db-inceleme]], [[oncelik-sirasi]], [[sorgu-haciz-satis-sekmeleri]].
