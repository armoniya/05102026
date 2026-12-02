-- Dosya hesabı ve tahsilat / reddiyat (30.11.2026; dosya penceresi 2. aşama).
-- `icra_dosya_hesabi`, `dosya_tahsilat_harc`, `dosya_reddiyat` tabloları 0002'den beri var ama hiç doldurulmadı. Dosya
-- penceresindeki "UYAP'tan al" düğmesi (tek dosya işi, `"mali": true`; dosya başına 3 istek) bunları doldurur.
-- Burada: ne zaman alındığı (boş liste ile "hiç alınmadı" ayrılsın) ve UYAP'ın verdiği toplamlar; satırların UYAP'tan gelen
-- ham hâli (icra dosyasında alan kümesi ceza / hukuktakinden farklı: tahsilatTutari, kalanMiktar, tahsilHarci …).
CREATE TABLE "dosya_mali_alim" (
    "dosya_id" bigint NOT NULL PRIMARY KEY REFERENCES "dosya" ("id") ON DELETE CASCADE,
    "hesap_zamani" timestamp with time zone NULL,
    "tahsilat_zamani" timestamp with time zone NULL,
    "toplamlar" jsonb NULL
);

ALTER TABLE "dosya_tahsilat_harc" ADD COLUMN "ham" jsonb NULL;
ALTER TABLE "dosya_reddiyat" ADD COLUMN "ham" jsonb NULL;
