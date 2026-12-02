-- Dosya safahatı (01.12.2026; dosya penceresi → Ne oldu → Safahat).
-- `dosya_safahat` 0002'den beri var ama hiç doldurulmadı. Dosya penceresindeki "Safahatı UYAP'tan al" düğmesi (tek dosya
-- işi, `"safahat": true`; dosya başına 2 istek: arama + safahat) doldurur. Burada: ne zaman alındığı (boş liste ile
-- "hiç alınmadı" ayrılsın) ve satırın UYAP'tan gelen ham hâli (alan kümesi canlıda doğrulanırken bakılır).
ALTER TABLE "dosya_mali_alim" ADD COLUMN "safahat_zamani" timestamp with time zone NULL;
ALTER TABLE "dosya_safahat" ADD COLUMN "ham" jsonb NULL;
