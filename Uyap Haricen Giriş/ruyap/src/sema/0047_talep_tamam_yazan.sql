-- Taleplerim personel raporu (08.12.2026, kullanıcı: "bir personelin bugün yaptığı işi raporlayabilmesi için taleplerim
-- kısmında tamamlanan talepleri de görebilmesini istiyorum"): elle "Tamamlandı" işaretini kimin koyduğu. Eski
-- işaretlerde boş kalır (işaretleyen bilinmiyor).
ALTER TABLE talep_tamam ADD COLUMN yazan varchar(200) NOT NULL DEFAULT '';
