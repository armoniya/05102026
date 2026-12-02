-- Evrak listesinin öteki alanları (28.11.2026; haciz talebi takibi 1. aşama, plan `Desktop\süreçler\haciz talebi takibi.md`).
--
-- UYAP bu alanları evrak listesiyle aynı yanıtta veriyor; program yalnız tür, açıklama ve tarihi kaydediyordu. Ek istek
-- yok. Haciz zinciri (talep → tensip → işlem → cevap) bu alanlardan okunur:
--   evrak_tip (0002'den beri var, doldurulmuyordu): GLN gelen | GDN giden | DOSYA
--   gonderen: gönderen yer / kişi ("Av. …", "Tebligat Yapılacak 3. Taraf <BANKA>")
--   ekler: [{"sira": 1, "ad": "…"}]. Ek adı tensip zaptında ilişkili talebi ("Kararla İlişkili Tensip - Genel Haciz
--          Talebi-Araç Haczi Talebi"), banka cevabında belgenin biçimini ("….eyp", "gelen_kep_gönderisi.eml") söyler.
--   alanlar_zamani: bu alanların yazıldığı an (eski kayıtlarda boş; liste yeniden okununca dolar).
ALTER TABLE "evrak" ADD COLUMN "gonderen" varchar(300) NOT NULL DEFAULT '';
ALTER TABLE "evrak" ADD COLUMN "gonderen_dosya_no" varchar(60) NOT NULL DEFAULT '';
ALTER TABLE "evrak" ADD COLUMN "sisteme_tarihi" timestamp with time zone NULL;
ALTER TABLE "evrak" ADD COLUMN "ekler" jsonb NULL;
ALTER TABLE "evrak" ADD COLUMN "alanlar_zamani" timestamp with time zone NULL;
