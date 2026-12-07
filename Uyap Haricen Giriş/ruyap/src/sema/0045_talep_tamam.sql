-- Taleplerim'de elle "Tamamlandı" işareti (07.12.2026, kullanıcı isteği: "kabule ilişkin tensip bulunmayan ama iş yapılmış
-- bazı talepler var … sürekli olarak orada görünecek"). İşaretli talep listeden silinmez, "Elle tamamlandı" grubuna geçer
-- (açılışta gizli) ve oradan geri alınabilir. Anahtar talebin kalıcı kimliğidir (zincir yeniden hesaplansa da değişmez):
--   z:<dosya>:<talep_no>:<kalem>   portal haciz talebi zinciri
--   e:<dosya>:<birim_evrak_no>     evrak listesindeki genel / tebligat portal talebi
--   g:<haciz_talebi_gonderim.id>   programdan gönderilen, UYAP'ta görülmeyen talep
CREATE TABLE talep_tamam (
    anahtar  varchar(120) PRIMARY KEY,
    dosya_id bigint       NOT NULL REFERENCES dosya (id) ON DELETE CASCADE,
    zaman    timestamptz  NOT NULL DEFAULT now()
);
CREATE INDEX talep_tamam_dosya ON talep_tamam (dosya_id);
