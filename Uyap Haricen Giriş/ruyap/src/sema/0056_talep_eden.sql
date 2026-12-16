-- İşi isteyen (15.12.2026). Kullanıcı (patronunun günlük rapor isteği): "Benim taleplerim kısmında patronun verdiği
-- işlere manuel olarak iş girebiliyor olmam gerekiyor." Sade raporun "Patronun talepleri" bölümü, işi isteyen kişi
-- işin sorumlusundan başka biri olan işleri gösterir. Boşsa işi isteyen, işi açan sayılır (`olusturan_id`).
ALTER TABLE gorev ADD COLUMN talep_eden_id bigint NULL REFERENCES kullanici(id) ON DELETE SET NULL;
CREATE INDEX gorev_talep_eden ON gorev (talep_eden_id) WHERE talep_eden_id IS NOT NULL;

-- Bir dosyadaki bir roldeki tarafların adları (virgülle; UYAP'ta artık görünmeyen taraf hariç). Raporda ve İş
-- Listesi'nde alacaklı / borçlu yazmak için. Ad kuralı `icra_api::ad_sql` ile aynı.
CREATE OR REPLACE FUNCTION dosya_taraf_adlari(p_dosya bigint, p_rol text) RETURNS text
LANGUAGE sql STABLE AS $$
    SELECT coalesce(string_agg(
             CASE WHEN t.tur = 'tuzel'
                  THEN coalesce(nullif(btrim(t.unvan), ''), t.mersis_no, nullif(t.vergi_no, ''), 'Taraf #' || t.id)
                  ELSE coalesce(nullif(btrim(t.ad || ' ' || t.soyad), ''), t.tckn, 'Taraf #' || t.id) END,
             ', ' ORDER BY dt.sira, dt.id), '')
      FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id
     WHERE dt.dosya_id = p_dosya AND dt.rol = p_rol AND dt.uyapta_gorulmedi IS NULL
$$;
