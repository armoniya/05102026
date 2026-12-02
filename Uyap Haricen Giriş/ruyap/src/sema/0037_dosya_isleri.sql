-- Dosya penceresi 4. aşama (30.11.2026): iş listesi dosya penceresinde.
-- `gorev.konu`: işin dosyadaki konusu; pencere aynı adım için ikinci iş açtırmaz ve işi doğru satırda gösterir.
--   'kesinlesme'          : borçlunun ödeme emri tebligatı → kesinleşme adımları (taraf_id = borçlu)
--   'haciz:<kalem>'       : haciz talebi adımları (banka, arac, tasinmaz, maas, posta_ceki, alacak, sgk; taraf_id = borçlu)
--   'odeme_sozu'          : iletişim notundan açılan ödeme sözü takibi
--   'iletisim'            : iletişim notundan açılan iş
-- Boş: konusuz (elle açılan iş). Sonraki iş önerisinden açılan iş konuyu devralır.
ALTER TABLE gorev ADD COLUMN konu varchar(60) NOT NULL DEFAULT '';
CREATE INDEX gorev_dosya_konu ON gorev (dosya_id, konu) WHERE konu <> '';

-- İletişim notundan açılan iş ve ödeme sözü (not yine silinemez / düzeltilemez; bu alanlar yalnız eklenirken yazılır).
ALTER TABLE iletisim_notu
    ADD COLUMN odeme_tarihi   date          NULL,
    ADD COLUMN odeme_tutari   numeric(14,2) NULL CHECK (odeme_tutari IS NULL OR odeme_tutari > 0),
    ADD COLUMN odeme_gorev_id bigint        NULL REFERENCES gorev (id) ON DELETE SET NULL,
    ADD COLUMN gorev_id       bigint        NULL REFERENCES gorev (id) ON DELETE SET NULL;

-- İş türü etiketleri (kullanıcı isteği 30.11.2026): "Takip Kesinleştirme" ve ayrı kalem "Ödeme Sözü".
INSERT INTO etiket (anahtar, ad, renk)
SELECT v.anahtar, v.ad, v.renk
FROM (VALUES
    ('is-kesinlestirme', 'Takip Kesinleştirme', '#4338ca'),
    ('is-odeme-sozu',    'Ödeme Sözü',          '#0f766e')
) AS v (anahtar, ad, renk)
WHERE NOT EXISTS (SELECT 1 FROM etiket e WHERE e.anahtar = v.anahtar OR (e.sahip_id IS NULL AND lower(e.ad) = lower(v.ad)));

-- Kesinleşme sürecinin hazır şablonları "Takip Kesinleştirme" etiketini alır (yalnız hiç etiketi olmayanlar:
-- kullanıcının etiketlediği şablona dokunulmaz). Yeni kurulumda etiket şablonla birlikte yüklenir (zs_store).
INSERT INTO sablon_etiket (sablon_id, etiket_id)
SELECT s.id, e.id FROM sablon s, etiket e
WHERE e.anahtar = 'is-kesinlestirme' AND s.hazir
  AND s.anahtar IN ('h-odeme-emri', 'h-ptt-teslim', 'h-yolda', 'h-teblig-durum', 'h-mazbata', 'h-mernis', 'h-21-2',
                    'h-talep-kabul', 'h-itiraz', 'h-kes-tarih', 'h-kes-gonder', 'h-kes-talep', 'h-kesinlesme')
  AND NOT EXISTS (SELECT 1 FROM sablon_etiket x WHERE x.sablon_id = s.id)
ON CONFLICT DO NOTHING;

-- Hazır veri sürümleri: yeni hazır şablonlar var olan büroya bir kez eklenir (kullanıcı sonra pasife alırsa geri gelmez).
CREATE TABLE hazir_surum (
    anahtar varchar(60) PRIMARY KEY,
    zaman   timestamptz NOT NULL DEFAULT now()
);
