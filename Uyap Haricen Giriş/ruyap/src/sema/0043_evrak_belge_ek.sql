-- Evrak eklerinin belgesi (05.12.2026; kullanıcı bulgusu: avukatın talebi -ör. takibin kesinleştirilmesi talebi- UYAP'ta
-- tensip zaptının EKİ olarak listelenir, büro penceresinde görünmüyor ve saklanamıyordu). Ekin kendi birim evrak numarası
-- yoktur: anahtar asıl evrakın numarası + ekin listedeki sırasıdır (1'den; asıl evrak 0).
ALTER TABLE "evrak_belge" ADD COLUMN "ek_sira" smallint NOT NULL DEFAULT 0;
ALTER TABLE "evrak_belge" DROP CONSTRAINT "evrak_belge_pkey";
ALTER TABLE "evrak_belge" ADD PRIMARY KEY ("dosya_id", "birim_evrak_no", "ek_sira");
