-- Çok avukatlı oturum, aşama 4 (14.12.2026; plan: docs/claude-notlar/planlar/coklu-avukat-oturumu.md): gönderim
-- kayıtlarına talebi imzalayan avukat. Programın gönderdiği talepler dosyanın imzalayan avukatıyla gider
-- (`avukat_veri::yonlendir`: seçilen → tek bağlı avukat; belirsizse gönderilmez). Kayıtta sütun boş gelirse aynı kural
-- veritabanında uygulanır (tetikleyici); portaldan (tarayıcıdan) yakalanan talepte avukat açıkça yazılır
-- (`portal_talep::yakala`, tarayıcının o anki avukat oturumu).

-- Aynı kural SQL'de: kullanıcının seçtiği etkin imzalayan; yoksa dosyada tek etkin avukatımız; o da yoksa bürodaki tek
-- etkin avukat (tek avukatlı büro). Belirsizse NULL.
CREATE FUNCTION "gonderim_avukati"(p_dosya bigint) RETURNS bigint LANGUAGE sql STABLE AS $$
    SELECT COALESCE(
        (SELECT d.imzalayan_avukat_id FROM dosya d JOIN avukat a ON a.id = d.imzalayan_avukat_id AND a.aktif
          WHERE d.id = p_dosya),
        (SELECT min(da.avukat_id) FROM dosya_avukat da JOIN avukat a ON a.id = da.avukat_id AND a.aktif
          WHERE da.dosya_id = p_dosya HAVING count(*) = 1),
        (SELECT min(a.id) FROM avukat a WHERE a.aktif HAVING count(*) = 1))
$$;

ALTER TABLE "haciz_talebi_gonderim" ADD COLUMN "avukat_id" bigint NULL REFERENCES "avukat" ("id") ON DELETE SET NULL;
ALTER TABLE "kesinlestirme_talebi" ADD COLUMN "avukat_id" bigint NULL REFERENCES "avukat" ("id") ON DELETE SET NULL;
ALTER TABLE "yeniden_teblig_talebi" ADD COLUMN "avukat_id" bigint NULL REFERENCES "avukat" ("id") ON DELETE SET NULL;

CREATE FUNCTION "gonderim_avukati_doldur"() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.avukat_id IS NULL THEN
        IF TG_TABLE_NAME = 'haciz_talebi_gonderim' THEN
            NEW.avukat_id := gonderim_avukati(NEW.dosya_id);
        ELSE
            NEW.avukat_id := gonderim_avukati((SELECT x.dosya_id FROM dosya_taraf x WHERE x.id = NEW.dosyataraf_id));
        END IF;
    END IF;
    RETURN NEW;
END
$$;

CREATE TRIGGER "haciz_talebi_gonderim_avukat" BEFORE INSERT ON "haciz_talebi_gonderim"
    FOR EACH ROW EXECUTE FUNCTION gonderim_avukati_doldur();
CREATE TRIGGER "kesinlestirme_talebi_avukat" BEFORE INSERT ON "kesinlestirme_talebi"
    FOR EACH ROW EXECUTE FUNCTION gonderim_avukati_doldur();
CREATE TRIGGER "yeniden_teblig_talebi_avukat" BEFORE INSERT ON "yeniden_teblig_talebi"
    FOR EACH ROW EXECUTE FUNCTION gonderim_avukati_doldur();
