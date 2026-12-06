-- Belge içeriği tekilleştirme (06.12.2026, kullanıcı isteği: "bir sıkıştırma uygulamamız mümkün mü … otomatikleştirme ve
-- indirirken uygulamanın yolu var mı"). PDF / UDF / paket zaten sıkıştırılmış biçimler (veritabanının kendi sıkıştırması
-- %3 kazandırıyordu); asıl kazanç aynı belgenin kopyalarında: UYAP aynı belgeyi birden çok evrak numarasıyla verir
-- (ölçüm: 784 kaydın 491'i farklı içerik, 49 MB → 34 MB). İçerik SHA-256 özetiyle bir kez saklanır; evrak kaydı özete bağlanır.
-- Belgenin aslı değişmez (bayt bayt aynı). Bu adım tek işlemde uygulanır: doğrulama tutmazsa hiçbir şey değişmez.
CREATE TABLE "belge_icerik" (
    "ozet" bytea PRIMARY KEY,                     -- sha256(veri)
    "veri" bytea NOT NULL,
    "boyut" integer NOT NULL
);

INSERT INTO "belge_icerik" ("ozet", "veri", "boyut")
SELECT DISTINCT ON (sha256("veri")) sha256("veri"), "veri", octet_length("veri") FROM "evrak_belge";

ALTER TABLE "evrak_belge" ADD COLUMN "ozet" bytea REFERENCES "belge_icerik" ("ozet");
UPDATE "evrak_belge" SET "ozet" = sha256("veri");

-- Doğrulama: her kaydın bağlandığı içerik eski verisiyle bayt bayt aynı olmalı.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM "evrak_belge" e LEFT JOIN "belge_icerik" b ON b."ozet" = e."ozet"
                WHERE b."veri" IS DISTINCT FROM e."veri") THEN
        RAISE EXCEPTION 'belge_icerik doğrulaması tutmadı; taşıma geri alındı';
    END IF;
END $$;

ALTER TABLE "evrak_belge" ALTER COLUMN "ozet" SET NOT NULL;
ALTER TABLE "evrak_belge" DROP COLUMN "veri";
CREATE INDEX "evrak_belge_ozet" ON "evrak_belge" ("ozet");

-- Hiçbir kaydın bağlı olmadığı içerik kalmaz: kayıt silinince (dosya silinince de) ya da belge yenilenip başka içeriğe
-- bağlanınca eski içerik, başka kayıt kullanmıyorsa silinir.
CREATE FUNCTION "belge_icerik_temizle"() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' OR NEW."ozet" IS DISTINCT FROM OLD."ozet" THEN
        DELETE FROM "belge_icerik" b WHERE b."ozet" = OLD."ozet"
           AND NOT EXISTS (SELECT 1 FROM "evrak_belge" e WHERE e."ozet" = OLD."ozet");
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER "evrak_belge_icerik_temizle" AFTER UPDATE OF "ozet" OR DELETE ON "evrak_belge"
    FOR EACH ROW EXECUTE FUNCTION "belge_icerik_temizle"();
